use crate::program::{ Instr, Program };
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

fn num(b: &BlockJson, name: &str) -> f64 {
    b.fields
        .get(name)
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
}

fn num_input(b: &BlockJson, input: &str) -> Option<f64> {
    let child = b.inputs.get(input)?.child()?;
    child.fields.values().find_map(|v| v.as_f64())
}

fn number(b: &BlockJson, input: &str, field: &str) -> f64 {
    num_input(b, input).unwrap_or_else(|| num(b, field))
}

fn compile_block(b: &BlockJson, out: &mut Vec<Instr>) {
    match b.kind.as_str() {
        "change_x" =>
            out.push(Instr::ChangeX {
                dx: number(b, "DX", "DX"),
            }),
        "change_y" =>
            out.push(Instr::ChangeY {
                dy: number(b, "DY", "DY"),
            }),
        "turn" => {
            let angle = number(b, "DEGREES", "ANGLE");
            let ccw = b.fields.get("DIR").and_then(|v| v.as_str()) == Some("CCW");
            out.push(Instr::Turn {
                degrees: if ccw {
                    -angle
                } else {
                    angle
                },
            });
        }
        "set_fps" =>
            out.push(Instr::SetFps {
                fps: number(b, "FPS", "FPS").max(1.0),
            }),
        "repeat" => {
            let start = out.len();
            out.push(Instr::RepeatStart {
                count: number(b, "TIMES", "TIMES").max(0.0) as u32,
                end: 0,
            });
            compile_chain(
                b.inputs.get("DO").and_then(|i| i.child()),
                out
            );
            let end = out.len();
            out.push(Instr::RepeatEnd { start });
            out[start] = Instr::RepeatStart {
                count: number(b, "TIMES", "TIMES").max(0.0) as u32,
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
