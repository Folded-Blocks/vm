use crate::program::{ Axis, Instr, Locals, Value };
use crate::sprite::Sprite;
use std::rc::Rc;

const MAX_STEPS: usize = 100_000; // per frame
const MAX_CALLS: usize = 100_000;

struct RepeatFrame {
    start: usize,
    remaining: u32,
}

struct CallFrame {
    ret: usize,
    locals: Locals,
    slot: Option<usize>,
    repeats: usize,
}

pub struct Script {
    sprite: usize,
    code: Rc<Vec<Instr>>,
    pc: usize,
    repeats: Vec<RepeatFrame>,
    calls: Vec<CallFrame>,
    base: Locals,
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
            base: Locals::default(),
            wait_until: None,
        }
    }

    fn locals(&self) -> &Locals {
        self.calls.last().map_or(&self.base, |f| &f.locals)
    }

    fn locals_mut(&mut self) -> &mut Locals {
        self.calls.last_mut().map_or(&mut self.base, |f| &mut f.locals)
    }

    /// Runs until the script yields or finishes
    pub fn step(&mut self, sprites: &mut [Sprite], fps: &mut f64, now: f64) -> bool {
        if let Some(until) = self.wait_until {
            if now < until {
                return true;
            }
            self.wait_until = None;
        }

        for _ in 0..MAX_STEPS {
            let Some(instr) = self.code.get(self.pc).cloned() else {
                return false;
            };
            self.pc += 1;

            match instr {
                Instr::ChangeX { dx } => {
                    let locals = self.locals();
                    if let Some(sprite) = sprites.get_mut(self.sprite) {
                        let dx = dx.number(Some(sprite), locals);
                        sprite.change_x(dx);
                    }
                }
                Instr::ChangeY { dy } => {
                    let locals = self.locals();
                    if let Some(sprite) = sprites.get_mut(self.sprite) {
                        let dy = dy.number(Some(sprite), locals);
                        sprite.change_y(dy);
                    }
                }
                Instr::SetPosition { axis, value } => {
                    let locals = self.locals();
                    if let Some(sprite) = sprites.get_mut(self.sprite) {
                        let value = value.number(Some(sprite), locals);
                        match axis {
                            Axis::X => sprite.go_to(value, sprite.y),
                            Axis::Y => sprite.go_to(sprite.x, value),
                        }
                    }
                }
                Instr::Turn { degrees, ccw } => {
                    let locals = self.locals();
                    if let Some(sprite) = sprites.get_mut(self.sprite) {
                        let degrees = degrees.number(Some(sprite), locals);
                        sprite.turn(if ccw { -degrees } else { degrees });
                    }
                }
                Instr::SetFps { fps: new } => {
                    let locals = self.locals();
                    *fps = new.number(sprites.get(self.sprite), locals).max(1.0);
                }
                Instr::RepeatStart { count, end } => {
                    let locals = self.locals();
                    let count = count.number(sprites.get(self.sprite), locals).max(0.0) as u32;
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
                    let locals = self.locals();
                    if !cond.truthy(sprites.get(self.sprite), locals) {
                        self.pc = end + 1;
                    }
                }
                Instr::WhileEnd { start } => {
                    self.pc = start;
                    return true;
                }
                Instr::Wait { ms, factor } => {
                    let locals = self.locals();
                    let ms = ms.number(sprites.get(self.sprite), locals) * factor;
                    self.wait_until = Some(now + ms.max(0.0));
                    return true;
                }
                Instr::IfStart { cond, next } => {
                    let locals = self.locals();
                    if !cond.truthy(sprites.get(self.sprite), locals) {
                        self.pc = next;
                    }
                }
                Instr::Jump { target } => {
                    self.pc = target;
                }
                Instr::Call { entry, args, slot } => {
                    if self.calls.len() >= MAX_CALLS {
                        return false;
                    }
                    let sprite = sprites.get(self.sprite);
                    let caller = self.locals();
                    let bound = args
                        .iter()
                        .map(|a| a.eval(sprite, caller))
                        .collect::<Vec<Value>>();
                    self.calls.push(CallFrame {
                        ret: self.pc,
                        locals: Locals::new(bound),
                        slot,
                        repeats: self.repeats.len(),
                    });
                    self.pc = entry;
                }
                Instr::Store { slot, value } => {
                    let value = value.eval(sprites.get(self.sprite), self.locals());
                    self.locals_mut().store(slot, value);
                }
                Instr::Return { value } => {
                    let Some(frame) = self.calls.pop() else {
                        return false;
                    };
                    if let Some(slot) = frame.slot {
                        let value = value.map_or(Value::default(), |v| {
                            v.eval(sprites.get(self.sprite), &frame.locals)
                        });
                        self.locals_mut().store(slot, value);
                    }
                    self.repeats.truncate(frame.repeats);
                    self.pc = frame.ret;
                }
            }
        }
        // Out of steps, carry on from here next frame
        true
    }
}
