use crate::sprite::Sprite;
use std::rc::Rc;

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

#[derive(Clone)]
pub enum Value {
    Number(f64),
    Text(Rc<str>),
    Array(Rc<[Value]>),
}

impl Default for Value {
    fn default() -> Self {
        Value::Number(0.0)
    }
}

impl Value {
    fn number(&self) -> f64 {
        match self {
            Value::Number(n) => *n,
            Value::Text(t) =>
                t
                    .trim()
                    .parse()
                    .ok()
                    .filter(|n: &f64| n.is_finite())
                    .unwrap_or(0.0),
            Value::Array(_) => 0.0,
        }
    }

    fn text(&self) -> String {
        match self {
            Value::Number(n) => (n + 0.0).to_string(),
            Value::Text(t) => t.to_string(),
            Value::Array(items) =>
                items
                    .iter()
                    .map(|i| i.text())
                    .collect::<Vec<_>>()
                    .join(", "),
        }
    }

    fn truthy(&self) -> bool {
        match self {
            Value::Number(n) => *n != 0.0,
            Value::Text(t) => !t.is_empty(),
            Value::Array(items) => !items.is_empty(),
        }
    }
}

#[derive(Default)]
pub struct Locals {
    pub args: Vec<Value>,
    temps: Vec<Value>,
}

impl Locals {
    pub fn new(args: Vec<Value>) -> Self {
        Locals { args, temps: Vec::new() }
    }

    pub fn store(&mut self, slot: usize, value: Value) {
        if self.temps.len() <= slot {
            self.temps.resize(slot + 1, Value::default());
        }
        self.temps[slot] = value;
    }
}

/// A value read when the instruction runs, not when it is compiled
#[derive(Clone)]
pub enum Reporter {
    Number(f64),
    Text(Rc<str>),
    Position(Axis),
    /// The value a procedure was called with, by argument position
    Arg(usize),
    Temp(usize),
    Arithmetic {
        op: Op,
        left: Box<Reporter>,
        right: Box<Reporter>,
    },
    And(Box<Reporter>, Box<Reporter>),
    Or(Box<Reporter>, Box<Reporter>),
    Xor(Box<Reporter>, Box<Reporter>),
    Not(Box<Reporter>),
    Join(Vec<Reporter>),
    Array(Vec<Reporter>),
    Item {
        index: Box<Reporter>,
        list: Box<Reporter>,
    },
}

impl Reporter {
    pub fn eval(&self, sprite: Option<&Sprite>, locals: &Locals) -> Value {
        match self {
            Reporter::Number(n) => Value::Number(*n),
            Reporter::Text(t) => Value::Text(t.clone()),
            Reporter::Position(axis) =>
                Value::Number(
                    sprite.map_or(0.0, |s| {
                        match axis {
                            Axis::X => s.x,
                            Axis::Y => s.y,
                        }
                    })
                ),
            Reporter::Arg(i) => locals.args.get(*i).cloned().unwrap_or_default(),
            Reporter::Temp(slot) => locals.temps.get(*slot).cloned().unwrap_or_default(),
            Reporter::Arithmetic { op, left, right } =>
                Value::Number(op.apply(left.number(sprite, locals), right.number(sprite, locals))),
            Reporter::And(a, b) =>
                Value::Number((a.truthy(sprite, locals) && b.truthy(sprite, locals)).into()),
            Reporter::Or(a, b) =>
                Value::Number((a.truthy(sprite, locals) || b.truthy(sprite, locals)).into()),
            Reporter::Xor(a, b) =>
                Value::Number((a.truthy(sprite, locals) != b.truthy(sprite, locals)).into()),
            Reporter::Not(a) => Value::Number((!a.truthy(sprite, locals)).into()),
            Reporter::Join(items) =>
                Value::Text(
                    items
                        .iter()
                        .map(|i| i.eval(sprite, locals).text())
                        .collect::<String>()
                        .into()
                ),
            Reporter::Array(items) =>
                Value::Array(
                    items
                        .iter()
                        .map(|i| i.eval(sprite, locals))
                        .collect()
                ),
            Reporter::Item { index, list } => {
                let index = index.number(sprite, locals) as usize;
                match list.eval(sprite, locals) {
                    Value::Array(items) if index > 0 =>
                        items
                            .get(index - 1)
                            .cloned()
                            .unwrap_or_default(),
                    _ => Value::default(),
                }
            }
        }
    }

    pub fn number(&self, sprite: Option<&Sprite>, locals: &Locals) -> f64 {
        self.eval(sprite, locals).number()
    }

    pub fn truthy(&self, sprite: Option<&Sprite>, locals: &Locals) -> bool {
        self.eval(sprite, locals).truthy()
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
    SetPosition {
        axis: Axis,
        value: Reporter,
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
