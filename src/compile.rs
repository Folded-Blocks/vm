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
    #[serde(default)]
    fields: HashMap<String, serde_json::Value>,
    #[serde(default)]
    inputs: HashMap<String, Link>,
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

fn reporter_of(b: &BlockJson) -> Reporter {
    match b.kind.as_str() {
        "position" => Reporter::Position(axis(b)),
        "arithmetic" => arithmetic(b),
        _ => Reporter::Number(b.fields.values().map(field_number).next().unwrap_or(0.0)),
    }
}

fn arithmetic(b: &BlockJson) -> Reporter {
    let mut acc = reporter(b, "NUM0", "NUM0");
    let mut i = 1;
    while b.inputs.contains_key(&format!("NUM{i}")) {
        let right = reporter(b, &format!("NUM{i}"), &format!("NUM{i}"));
        acc = Reporter::Arithmetic {
            op: op(b, &format!("OP{i}")),
            left: Box::new(acc),
            right: Box::new(right),
        };
        i += 1;
    }
    acc
}

fn reporter(b: &BlockJson, input: &str, field: &str) -> Reporter {
    match b.inputs.get(input).and_then(|i| i.child()) {
        Some(child) => reporter_of(child),
        None => Reporter::Number(b.fields.get(field).map(field_number).unwrap_or(0.0)),
    }
}

fn compile_block(b: &BlockJson, out: &mut Vec<Instr>) {
    match b.kind.as_str() {
        "change_x" =>
            out.push(Instr::ChangeX {
                dx: reporter(b, "DX", "DX"),
            }),
        "change_y" =>
            out.push(Instr::ChangeY {
                dy: reporter(b, "DY", "DY"),
            }),
        "turn" => {
            let ccw = b.fields.get("DIR").and_then(|v| v.as_str()) == Some("CCW");
            out.push(Instr::Turn {
                degrees: reporter(b, "DEGREES", "ANGLE"),
                ccw,
            });
        }
        "set_fps" =>
            out.push(Instr::SetFps {
                fps: reporter(b, "FPS", "FPS"),
            }),
        "repeat" => {
            let start = out.len();
            out.push(Instr::RepeatStart {
                count: reporter(b, "TIMES", "TIMES"),
                end: 0,
            });
            compile_chain(
                b.inputs.get("DO").and_then(|i| i.child()),
                out
            );
            let end = out.len();
            out.push(Instr::RepeatEnd { start });
            out[start] = Instr::RepeatStart {
                count: reporter(b, "TIMES", "TIMES"),
                end,
            };
        }
        "forever" => {
            let start = out.len();
            compile_chain(
                b.inputs.get("DO").and_then(|i| i.child()),
                out
            );
            out.push(Instr::ForeverEnd { start });
        }
        "while" => {
            let start = out.len();
            out.push(Instr::WhileStart {
                cond: reporter(b, "COND", "COND"),
                end: 0,
            });
            compile_chain(
                b.inputs.get("DO").and_then(|i| i.child()),
                out
            );
            let end = out.len();
            out.push(Instr::WhileEnd { start });
            out[start] = Instr::WhileStart {
                cond: reporter(b, "COND", "COND"),
                end,
            };
        }
        "wait" => {
            let factor = match b.fields.get("UNIT").and_then(|v| v.as_str()) {
                Some("MS") => 1.0,
                _ => 1000.0,
            };
            out.push(Instr::Wait {
                ms: reporter(b, "TIME", "TIME"),
                factor,
            });
        }
        "controls_if" | "if" => {
            let mut jumps = Vec::new();
            let mut branch = 0;
            loop {
                let cond = format!("IF{branch}");
                let body = format!("DO{branch}");
                if !b.inputs.contains_key(&cond) {
                    break;
                }
                let start = out.len();
                out.push(Instr::IfStart {
                    cond: reporter(b, &cond, &cond),
                    next: 0,
                });
                compile_chain(
                    b.inputs.get(&body).and_then(|i| i.child()),
                    out
                );
                jumps.push(out.len());
                out.push(Instr::Jump { target: 0 });
                let next = out.len();
                out[start] = Instr::IfStart {
                    cond: reporter(b, &cond, &cond),
                    next,
                };
                branch += 1;
            }
            compile_chain(
                b.inputs.get("ELSE").and_then(|i| i.child()),
                out
            );
            let end = out.len();
            for j in jumps {
                out[j] = Instr::Jump { target: end };
            }
        }
        _ => {}
    }
}

fn compile_chain(first: Option<&BlockJson>, out: &mut Vec<Instr>) {
    let mut current = first;
    while let Some(b) = current {
        compile_block(b, out);
        current = b.next.as_ref().and_then(|n| n.child());
    }
}

pub fn compile(json: &str) -> Result<Program, serde_json::Error> {
    let save: Save = serde_json::from_str(json)?;
    let top = save.blocks.map(|b| b.blocks).unwrap_or_default();
    let scripts = top
        .iter()
        .filter(|b| {
            b.kind == "when_project" &&
                b.fields.get("EVENT").and_then(|v| v.as_str()) == Some("RUN")
        })
        .map(|hat| {
            let mut code = Vec::new();
            compile_chain(
                hat.inputs.get("DO").and_then(|i| i.child()),
                &mut code
            );
            code
        })
        .collect();

    Ok(Program { scripts })
}
