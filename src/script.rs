use crate::program::Instr;
use crate::sprite::Sprite;
use std::rc::Rc;

struct RepeatFrame {
    start: usize,
    remaining: u32,
}

struct CallFrame {
    ret: usize,
    args: Vec<f64>,
}

pub struct Script {
    sprite: usize,
    code: Rc<Vec<Instr>>,
    pc: usize,
    repeats: Vec<RepeatFrame>,
    calls: Vec<CallFrame>,
    wait_until: Option<f64>,
}

impl Script {
    pub fn sprite(&self) -> usize {
        self.sprite
    }

    pub fn pc(&self) -> usize {
        self.pc
    }

    pub fn code_len(&self) -> usize {
        self.code.len()
    }

    pub fn new(sprite: usize, code: Vec<Instr>) -> Self {
        Script {
            sprite,
            code: Rc::new(code),
            pc: 0,
            repeats: Vec::new(),
            calls: Vec::new(),
            wait_until: None,
        }
    }

    /// Runs until the script yields or finishes
    pub fn step(&mut self, sprites: &mut [Sprite], fps: &mut f64, now: f64) -> bool {
        if let Some(until) = self.wait_until {
            if now < until {
                return true;
            }
            self.wait_until = None;
        }

        loop {
            let Some(instr) = self.code.get(self.pc).cloned() else {
                return false;
            };
            self.pc += 1;

            match instr {
                Instr::ChangeX { dx } => {
                    let args = self.calls.last().map_or(&[][..], |f| f.args.as_slice());
                    if let Some(sprite) = sprites.get_mut(self.sprite) {
                        let dx = dx.eval(Some(sprite), args);
                        sprite.change_x(dx);
                    }
                }
                Instr::ChangeY { dy } => {
                    let args = self.calls.last().map_or(&[][..], |f| f.args.as_slice());
                    if let Some(sprite) = sprites.get_mut(self.sprite) {
                        let dy = dy.eval(Some(sprite), args);
                        sprite.change_y(dy);
                    }
                }
                Instr::Turn { degrees, ccw } => {
                    let args = self.calls.last().map_or(&[][..], |f| f.args.as_slice());
                    if let Some(sprite) = sprites.get_mut(self.sprite) {
                        let degrees = degrees.eval(Some(sprite), args);
                        sprite.turn(if ccw { -degrees } else { degrees });
                    }
                }
                Instr::SetFps { fps: new } => {
                    let args = self.calls.last().map_or(&[][..], |f| f.args.as_slice());
                    *fps = new.eval(sprites.get(self.sprite), args).max(1.0);
                }
                Instr::RepeatStart { count, end } => {
                    let args = self.calls.last().map_or(&[][..], |f| f.args.as_slice());
                    let count = count.eval(sprites.get(self.sprite), args).max(0.0) as u32;
                    if count == 0 {
                        self.pc = end + 1;
                    } else {
                        self.repeats.push(RepeatFrame {
                            start: self.pc - 1,
                            remaining: count,
                        });
                    }
                }
                Instr::RepeatEnd { start } => {
                    let Some(frame) = self.repeats.last_mut() else {
                        return false;
                    };
                    if frame.start != start {
                        return false;
                    }
                    if frame.remaining > 1 {
                        frame.remaining -= 1;
                        self.pc = start + 1;
                    } else {
                        self.repeats.pop();
                    }
                    return true;
                }
                Instr::ForeverEnd { start } => {
                    self.pc = start;
                    return true;
                }
                Instr::WhileStart { cond, end } => {
                    let args = self.calls.last().map_or(&[][..], |f| f.args.as_slice());
                    if !cond.truthy(sprites.get(self.sprite), args) {
                        self.pc = end + 1;
                    }
                }
                Instr::WhileEnd { start } => {
                    self.pc = start;
                    return true;
                }
                Instr::Wait { ms, factor } => {
                    let args = self.calls.last().map_or(&[][..], |f| f.args.as_slice());
                    let ms = ms.eval(sprites.get(self.sprite), args) * factor;
                    self.wait_until = Some(now + ms.max(0.0));
                    return true;
                }
                Instr::IfStart { cond, next } => {
                    let args = self.calls.last().map_or(&[][..], |f| f.args.as_slice());
                    if !cond.truthy(sprites.get(self.sprite), args) {
                        self.pc = next;
                    }
                }
                Instr::Jump { target } => {
                    self.pc = target;
                }
                Instr::Call { entry, args } => {
                    let sprite = sprites.get(self.sprite);
                    let bound = args
                        .iter()
                        .map(|a| a.eval(sprite, &[]))
                        .collect::<Vec<f64>>();
                    self.calls.push(CallFrame {
                        ret: self.pc,
                        args: bound,
                    });
                    self.pc = entry;
                }
                Instr::Return { value } => {
                    let Some(frame) = self.calls.pop() else {
                        return false;
                    };
                    if let Some(value) = value {
                        value.eval(sprites.get(self.sprite), &frame.args);
                    }
                    self.pc = frame.ret;
                }
            }
        }
    }
}
