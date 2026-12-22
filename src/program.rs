use crate::sprite::Sprite;

#[derive(Clone, Copy)]
pub enum Axis {
    X,
    Y,
}

#[derive(Clone, Copy)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

impl Op {
    fn apply(self, a: f64, b: f64) -> f64 {
        match self {
            Op::Add => a + b,
            Op::Sub => a - b,
            Op::Mul => a * b,
            Op::Div => if b == 0.0 { 0.0 } else { a / b }
        }
    }
}

#[derive(Default)]
pub struct Locals {
    pub args: Vec<f64>,
    temps: Vec<f64>,
}

impl Locals {
    pub fn new(args: Vec<f64>) -> Self {
        Locals { args, temps: Vec::new() }
    }

    pub fn store(&mut self, slot: usize, value: f64) {
        if self.temps.len() <= slot {
            self.temps.resize(slot + 1, 0.0);
        }
        self.temps[slot] = value;
    }
}

/// A value read when the instruction runs, not when it is compiled
#[derive(Clone)]
pub enum Reporter {
    Number(f64),
    Position(Axis),
    /// The value a procedure was called with, by argument position
    Arg(usize),
    Temp(usize),
    Arithmetic {
        op: Op,
        left: Box<Reporter>,
        right: Box<Reporter>,
    },
}

impl Reporter {
    pub fn eval(&self, sprite: Option<&Sprite>, locals: &Locals) -> f64 {
        match self {
            Reporter::Number(n) => *n,
            Reporter::Position(axis) =>
                sprite.map_or(0.0, |s| {
                    match axis {
                        Axis::X => s.x,
                        Axis::Y => s.y,
                    }
                }),
            Reporter::Arg(i) => locals.args.get(*i).copied().unwrap_or(0.0),
            Reporter::Temp(slot) => locals.temps.get(*slot).copied().unwrap_or(0.0),
            Reporter::Arithmetic { op, left, right } =>
                op.apply(left.eval(sprite, locals), right.eval(sprite, locals)),
        }
    }

    pub fn truthy(&self, sprite: Option<&Sprite>, locals: &Locals) -> bool {
        self.eval(sprite, locals) != 0.0
    }
}

#[derive(Clone)]
pub enum Instr {
    ChangeX {
        dx: Reporter,
    },
    ChangeY {
        dy: Reporter,
    },
    Turn {
        degrees: Reporter,
        ccw: bool,
    },
    SetFps {
        fps: Reporter,
    },
    RepeatStart {
        count: Reporter,
        end: usize,
    },
    RepeatEnd {
        start: usize,
    },
    ForeverEnd {
        start: usize,
    },
    WhileStart {
        cond: Reporter,
        end: usize,
    },
    WhileEnd {
        start: usize,
    },
    Wait {
        ms: Reporter,
        factor: f64,
    },
    IfStart {
        cond: Reporter,
        next: usize,
    },
    Jump {
        target: usize,
    },
    Call {
        entry: usize,
        args: Vec<Reporter>,
        slot: Option<usize>,
    },
    Store {
        slot: usize,
        value: Reporter,
    },
    Return {
        value: Option<Reporter>,
    },
}

pub struct Program {
    pub scripts: Vec<Vec<Instr>>,
}
