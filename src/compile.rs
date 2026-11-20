use crate::program::{ Op, Program };
use serde::Deserialize;
use std::collections::HashMap;
use std::rc::Rc;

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
}

fn num(b: &BlockJson, name: &str) -> f64 {
    b.fields
        .get(name)
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
}

fn body(b: &BlockJson) -> Rc<Vec<Op>> {
    Rc::new(compile_chain(b.inputs.get("DO").and_then(|i| i.block.as_deref())))
}

fn compile_block(b: &BlockJson) -> Option<Op> {
    match b.kind.as_str() {
        "change_x" => Some(Op::ChangeX { dx: num(b, "DX") }),
        "change_y" => Some(Op::ChangeY { dy: num(b, "DY") }),
        "turn" => Some(Op::Turn { degrees: num(b, "DEGREES") }),
        "set_fps" => Some(Op::SetFps { fps: num(b, "FPS").max(1.0) }),
        "repeat" => Some(Op::Repeat { times: num(b, "TIMES").max(0.0) as u32, body: body(b) }),
        "forever" => Some(Op::Forever { body: body(b) }),
        _ => None,
    }
}

fn compile_chain(first: Option<&BlockJson>) -> Vec<Op> {
    let mut ops = Vec::new();
    let mut current = first;
    while let Some(b) = current {
        if let Some(op) = compile_block(b) {
            ops.push(op);
        }
        current = b.next.as_ref().and_then(|n| n.block.as_deref());
    }
    ops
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
        .map(|hat| compile_chain(hat.inputs.get("DO").and_then(|i| i.block.as_deref())))
        .collect();

    Ok(Program { scripts })
}
