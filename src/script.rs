use crate::program::Op;
use crate::sprite::Sprite;
use std::rc::Rc;

enum Kind {
    Once,
    Repeat(u32),
    Forever,
}

struct Frame {
    ops: Rc<Vec<Op>>,
    pc: usize,
    kind: Kind,
}

pub struct Script {
    sprite: usize,
    stack: Vec<Frame>,
}

impl Script {
    pub fn new(sprite: usize, ops: Vec<Op>) -> Self {
        Script {
            sprite,
            stack: vec![Frame { ops: Rc::new(ops), pc: 0, kind: Kind::Once }],
        }
    }

    /// Runs until the script yields or finishes
    pub fn step(&mut self, sprites: &mut [Sprite], fps: &mut f64) -> bool {
        loop {
            let Some(frame) = self.stack.last_mut() else {
                return false;
            };

            if frame.pc < frame.ops.len() {
                let op = frame.ops[frame.pc].clone();
                frame.pc += 1;
                match op {
                    Op::Repeat { times, body } => {
                        if times > 0 {
                            self.stack.push(Frame { ops: body, pc: 0, kind: Kind::Repeat(times) });
                        }
                    }
                    Op::Forever { body } => {
                        self.stack.push(Frame { ops: body, pc: 0, kind: Kind::Forever });
                    }
                    Op::SetFps { fps: new } => {
                        *fps = new;
                    }
                    leaf => {
                        if let Some(s) = sprites.get_mut(self.sprite) {
                            s.apply(&leaf);
                        }
                    }
                }
                continue;
            }

            match &mut frame.kind {
                Kind::Once => {
                    self.stack.pop();
                }
                Kind::Repeat(left) => {
                    *left -= 1;
                    if *left == 0 {
                        self.stack.pop();
                    } else {
                        frame.pc = 0;
                    }
                    return true;
                }
                Kind::Forever => {
                    frame.pc = 0;
                    return true;
                }
            }
        }
    }
}
