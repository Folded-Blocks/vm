use crate::program::Instr;
use crate::sprite::Sprite;
use std::rc::Rc;

struct RepeatFrame {
    start: usize,
    remaining: u32,
}

pub struct Script {
    sprite: usize,
    code: Rc<Vec<Instr>>,
    pc: usize,
    repeats: Vec<RepeatFrame>,
    wait_until: Option<f64>,
}

impl Script {
    pub fn new(sprite: usize, code: Vec<Instr>) -> Self {
        Script {
            sprite,
            code: Rc::new(code),
            pc: 0,
            repeats: Vec::new(),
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
            let Some(instr) = self.code.get(self.pc).copied() else {
                return false;
            };
            self.pc += 1;

            match instr {
                Instr::ChangeX { dx } => {
                    if let Some(sprite) = sprites.get_mut(self.sprite) {
                        sprite.change_x(dx);
                    }
                }
                Instr::ChangeY { dy } => {
                    if let Some(sprite) = sprites.get_mut(self.sprite) {
                        sprite.change_y(dy);
                    }
                }
                Instr::Turn { degrees } => {
                    if let Some(sprite) = sprites.get_mut(self.sprite) {
                        sprite.turn(degrees);
                    }
                }
                Instr::SetFps { fps: new } => {
                    *fps = new;
                }
                Instr::RepeatStart { count, end } => {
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
                    if !cond {
                        self.pc = end + 1;
                    }
                }
                Instr::WhileEnd { start } => {
                    self.pc = start;
                    return true;
                }
                Instr::Wait { ms } => {
                    self.wait_until = Some(now + ms);
                    return true;
                }
                Instr::IfStart { cond, next } => {
                    if !cond {
                        self.pc = next;
                    }
                }
                Instr::Jump { target } => {
                    self.pc = target;
                }
            }
        }
    }
}
