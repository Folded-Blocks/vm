use crate::program::{ Axis, Instr, Op, Program, Reporter };
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
struct Save {
    blocks: Option<Blocks>,
}

#[derive(Deserialize)]
struct Blocks {
    blocks: Vec<BlockJson>,
}

#[derive(Deserialize)]
struct BlockJson {
    #[serde(rename = "type")]
    kind: String,
    id: Option<String>,
    #[serde(default)]
    fields: HashMap<String, serde_json::Value>,
    #[serde(default)]
    inputs: HashMap<String, Link>,
    #[serde(default, rename = "extraState")]
    extra: Option<serde_json::Value>,
    next: Option<Link>,
}

#[derive(Deserialize)]
struct Link {
    block: Option<Box<BlockJson>>,
    shadow: Option<Box<BlockJson>>,
}

impl Link {
    fn child(&self) -> Option<&BlockJson> {
        self.block.as_deref().or(self.shadow.as_deref())
    }
}

fn field_number(v: &serde_json::Value) -> f64 {
    v.as_f64()
        .or_else(|| v.as_bool().map(|t| if t { 1.0 } else { 0.0 }))
        .unwrap_or(0.0)
}

fn axis(b: &BlockJson) -> Axis {
    match b.fields.get("AXIS").and_then(|v| v.as_str()) {
        Some("Y") => Axis::Y,
        _ => Axis::X,
    }
}

fn op(b: &BlockJson, name: &str) -> Op {
    match b.fields.get(name).and_then(|v| v.as_str()) {
        Some("SUB") => Op::Sub,
        Some("MUL") => Op::Mul,
        Some("DIV") => Op::Div,
        _ => Op::Add,
    }
}

fn extra<'a>(b: &'a BlockJson, key: &str) -> Option<&'a serde_json::Value> {
    b.extra.as_ref()?.get(key)
}

#[derive(Default)]
struct Code {
    out: Vec<Instr>,
    calls: Vec<(usize, String)>,
    temps: usize,
}

impl Code {
    fn slot(&mut self) -> usize {
        self.temps += 1;
        self.temps - 1
    }

    /// Save a value now, so a call that runs after it can't change it
    fn pin(&mut self, value: Reporter) -> Reporter {
        match value {
            Reporter::Number(_) | Reporter::Text(_) | Reporter::Arg(_) | Reporter::Temp(_) => value,
            _ => {
                let slot = self.slot();
                self.out.push(Instr::Store { slot, value });
                Reporter::Temp(slot)
            }
        }
    }
}

fn has_call(b: &BlockJson) -> bool {
    b.kind == "call" || b.inputs.values().any(|i| i.child().is_some_and(has_call))
}

fn input_has_call(b: &BlockJson, input: &str) -> bool {
    b.inputs.get(input).and_then(|i| i.child()).is_some_and(has_call)
}

fn compile_call(c: &mut Code, b: &BlockJson, slot: Option<usize>) {
    let id = extra(b, "id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let args = call_args(c, b);
    c.calls.push((c.out.len(), id));
    c.out.push(Instr::Call { entry: 0, args, slot });
}

fn reporter_of(c: &mut Code, b: &BlockJson) -> Reporter {
    match b.kind.as_str() {
        "shadow_str" => {
            let text = b.fields.get("TEXT").and_then(|v| v.as_str());
            Reporter::Text(text.unwrap_or("").into())
        }
        "position" => Reporter::Position(axis(b)),
        "position_xy" =>
            Reporter::Array(vec![Reporter::Position(Axis::X), Reporter::Position(Axis::Y)]),
        "new_array" => Reporter::Array(rows(c, b, "ITEM", 1, "itemCount")),
        "join" => Reporter::Join(rows(c, b, "TEXT", 0, "textCount")),
        "logic" => {
            let (left, right) = pair(c, b, "A", "B");
            match b.fields.get("OP").and_then(|v| v.as_str()) {
                Some("OR") => Reporter::Or(left, right),
                Some("XOR") => Reporter::Xor(left, right),
                Some("NAND") => Reporter::Not(Box::new(Reporter::And(left, right))),
                Some("NOR") => Reporter::Not(Box::new(Reporter::Or(left, right))),
                Some("XNOR") => Reporter::Not(Box::new(Reporter::Xor(left, right))),
                _ => Reporter::And(left, right),
            }
        }
        "not" => Reporter::Not(Box::new(reporter(c, b, "VALUE", "VALUE"))),
        "item_of" => {
            let (index, list) = pair(c, b, "INDEX", "LIST");
            Reporter::Item { index, list }
        }
        "arithmetic" => arithmetic(c, b),
        "procedure_arg" => arg_reporter(b),
        "call" => {
            let slot = c.slot();
            compile_call(c, b, Some(slot));
            Reporter::Temp(slot)
        }
        _ => Reporter::Number(b.fields.values().map(field_number).next().unwrap_or(0.0)),
    }
}

fn rows(c: &mut Code, b: &BlockJson, name: &str, first: u64, key: &str) -> Vec<Reporter> {
    let count = extra(b, key)
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let mut out = Vec::new();
    for i in first..=count {
        push_value(c, b, &format!("{name}{i}"), &mut out);
    }
    out
}

fn pair(c: &mut Code, b: &BlockJson, a: &str, z: &str) -> (Box<Reporter>, Box<Reporter>) {
    let mut left = reporter(c, b, a, a);
    if input_has_call(b, z) {
        left = c.pin(left);
    }
    (Box::new(left), Box::new(reporter(c, b, z, z)))
}

fn arg_reporter(b: &BlockJson) -> Reporter {
    let options = extra(b, "options").and_then(|v| v.as_array());
    let picked = b.fields.get("OPT").and_then(|v| v.as_str());

    match (options, picked) {
        (Some(options), Some(picked)) => {
            let index = options
                .iter()
                .filter_map(|o| o.as_str())
                .position(|o| o == picked)
                .unwrap_or(0);
            Reporter::Number(index as f64)
        }
        _ =>
            Reporter::Arg(
                extra(b, "index")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as usize
            ),
    }
}

fn arithmetic(c: &mut Code, b: &BlockJson) -> Reporter {
    let mut acc = reporter(c, b, "NUM0", "NUM0");
    let mut i = 1;
    while b.inputs.contains_key(&format!("NUM{i}")) {
        if input_has_call(b, &format!("NUM{i}")) {
            acc = c.pin(acc);
        }
        let right = reporter(c, b, &format!("NUM{i}"), &format!("NUM{i}"));
        acc = Reporter::Arithmetic {
            op: op(b, &format!("OP{i}")),
            left: Box::new(acc),
            right: Box::new(right),
        };
        i += 1;
    }
    acc
}

fn reporter(c: &mut Code, b: &BlockJson, input: &str, field: &str) -> Reporter {
    match b.inputs.get(input).and_then(|i| i.child()) {
        Some(child) => reporter_of(c, child),
        None => Reporter::Number(b.fields.get(field).map(field_number).unwrap_or(0.0)),
    }
}

fn push_value(c: &mut Code, b: &BlockJson, input: &str, out: &mut Vec<Reporter>) {
    if input_has_call(b, input) {
        for value in out.iter_mut() {
            *value = c.pin(value.clone());
        }
    }
    out.push(reporter(c, b, input, input));
}

fn call_args(c: &mut Code, b: &BlockJson) -> Vec<Reporter> {
    let parts = extra(b, "parts")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let values = extra(b, "values")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();

    for (k, part) in parts.iter().enumerate() {
        let i = k + 1;
        let kind = part
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        match kind {
            "label" | "statement" => {}
            "dropdown" => {
                let options = part
                    .get("value")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let picked = values
                    .get(&i.to_string())
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let index = options
                    .split(',')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .position(|o| o == picked)
                    .unwrap_or(0);
                out.push(Reporter::Number(index as f64));
            }
            "array" if b.inputs.get(&format!("PART{i}")).and_then(|i| i.child()).is_none() => {
                out.push(Reporter::Array(Vec::new()));
            }
            _ => {
                push_value(c, b, &format!("PART{i}"), &mut out);
            }
        }
    }
    out
}

fn compile_block(b: &BlockJson, c: &mut Code) {
    c.temps = 0;
    match b.kind.as_str() {
        "change_x" => {
            let dx = reporter(c, b, "DX", "DX");
            c.out.push(Instr::ChangeX { dx });
        }
        "change_y" => {
            let dy = reporter(c, b, "DY", "DY");
            c.out.push(Instr::ChangeY { dy });
        }
        "set_position" => {
            let value = reporter(c, b, "VALUE", "VALUE");
            c.out.push(Instr::SetPosition { axis: axis(b), value });
        }
        "turn" => {
            let ccw = b.fields.get("DIR").and_then(|v| v.as_str()) == Some("CCW");
            let degrees = reporter(c, b, "DEGREES", "ANGLE");
            c.out.push(Instr::Turn { degrees, ccw });
        }
        "set_fps" => {
            let fps = reporter(c, b, "FPS", "FPS");
            c.out.push(Instr::SetFps { fps });
        }
        "call" => compile_call(c, b, None),
        "procedure_return" => {
            let value = reporter(c, b, "VALUE", "VALUE");
            c.out.push(Instr::Return { value: Some(value) });
        }
        "repeat" => {
            let count = reporter(c, b, "TIMES", "TIMES");
            let start = c.out.len();
            c.out.push(Instr::RepeatStart { count: count.clone(), end: 0 });
            compile_chain(b.inputs.get("DO").and_then(|i| i.child()), c);
            let end = c.out.len();
            c.out.push(Instr::RepeatEnd { start });
            c.out[start] = Instr::RepeatStart { count, end };
        }
        "forever" => {
            let start = c.out.len();
            compile_chain(b.inputs.get("DO").and_then(|i| i.child()), c);
            c.out.push(Instr::ForeverEnd { start });
        }
        "while" => {
            // Loop back to here, so calls in the condition run again
            let start = c.out.len();
            let cond = reporter(c, b, "COND", "COND");
            let check = c.out.len();
            c.out.push(Instr::WhileStart { cond: cond.clone(), end: 0 });
            compile_chain(b.inputs.get("DO").and_then(|i| i.child()), c);
            let end = c.out.len();
            c.out.push(Instr::WhileEnd { start });
            c.out[check] = Instr::WhileStart { cond, end };
        }
        "wait" => {
            let factor = match b.fields.get("UNIT").and_then(|v| v.as_str()) {
                Some("MS") => 1.0,
                _ => 1000.0,
            };
            let ms = reporter(c, b, "TIME", "TIME");
            c.out.push(Instr::Wait { ms, factor });
        }
        "controls_if" | "if" => {
            let mut jumps = Vec::new();
            let mut branch = 0;
            loop {
                let input = format!("IF{branch}");
                let body = format!("DO{branch}");
                if !b.inputs.contains_key(&input) {
                    break;
                }
                let cond = reporter(c, b, &input, &input);
                let start = c.out.len();
                c.out.push(Instr::IfStart { cond: cond.clone(), next: 0 });
                compile_chain(b.inputs.get(&body).and_then(|i| i.child()), c);
                jumps.push(c.out.len());
                c.out.push(Instr::Jump { target: 0 });
                let next = c.out.len();
                c.out[start] = Instr::IfStart { cond, next };
                branch += 1;
            }
            compile_chain(b.inputs.get("ELSE").and_then(|i| i.child()), c);
            let end = c.out.len();
            for j in jumps {
                c.out[j] = Instr::Jump { target: end };
            }
        }
        _ => {}
    }
}

fn compile_chain(first: Option<&BlockJson>, c: &mut Code) {
    let mut current = first;
    while let Some(b) = current {
        compile_block(b, c);
        current = b.next.as_ref().and_then(|n| n.child());
    }
}

pub fn compile(json: &str) -> Result<Program, serde_json::Error> {
    let save: Save = serde_json::from_str(json)?;
    let top = save.blocks.map(|b| b.blocks).unwrap_or_default();

    let defs: Vec<&BlockJson> = top
        .iter()
        .filter(|b| b.kind == "procedure_define")
        .collect();

    let scripts = top
        .iter()
        .filter(|b| {
            b.kind == "when_project" &&
                b.fields.get("EVENT").and_then(|v| v.as_str()) == Some("RUN")
        })
        .map(|hat| {
            let mut c = Code::default();
            compile_chain(hat.inputs.get("DO").and_then(|i| i.child()), &mut c);
            c.out.push(Instr::Return { value: None });

            // Procedure bodies live after the script, so a call can jump to them
            let mut entries = HashMap::new();
            for def in &defs {
                if let Some(id) = &def.id {
                    entries.insert(id.clone(), c.out.len());
                }
                compile_chain(def.inputs.get("BODY").and_then(|i| i.child()), &mut c);
                c.out.push(Instr::Return { value: None });
            }

            let Code { out: mut code, calls, .. } = c;
            for (at, id) in calls {
                let Instr::Call { entry, slot, .. } = &mut code[at] else {
                    continue;
                };
                match (entries.get(&id), *slot) {
                    (Some(&found), _) => {
                        *entry = found;
                    }
                    (None, Some(slot)) => {
                        code[at] = Instr::Store { slot, value: Reporter::Number(0.0) };
                    }
                    (None, None) => {
                        code[at] = Instr::Jump { target: at + 1 };
                    }
                }
            }
            code
        })
        .collect();

    Ok(Program { scripts })
}
