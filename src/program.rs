use crate::sprite::Sprite;

#[derive(Clone, Copy)]
pub enum Axis {
    X,
    Y
}

#[derive(Clone, Copy)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div
}

impl Op {
    fn apply(self, a: f64, b: f64) -> f64 {
        match self {
            Op::Add => a + b,
            Op::Sub => a - b,
            Op::Mul => a * b,
            Op::Div => if b == 0.0 { 0.0 } else { a / b },
        }
    }
}

/// A value read when the instruction runs, not when it is compiled
#[derive(Clone)]
pub enum Reporter {
    Number(f64),
    Position(Axis),
    Arithmetic {
        op: Op,
        left: Box<Reporter>,
        right: Box<Reporter>
    }
}

impl Reporter {
    pub fn eval(&self, sprite: Option<&Sprite>) -> f64 {
        match self {
            Reporter::Number(n) => *n,
            Reporter::Position(axis) =>
                sprite.map_or(0.0, |s| match axis {
                    Axis::X => s.x,
                    Axis::Y => s.y,
                }),
            Reporter::Arithmetic { op, left, right } => op.apply(left.eval(sprite), right.eval(sprite)),
        }
    }

    pub fn truthy(&self, sprite: Option<&Sprite>) -> bool {
        self.eval(sprite) != 0.0
    }
}

#[derive(Clone)]
pub enum Instr {
    ChangeX { dx: Reporter },
    ChangeY { dy: Reporter },
    Turn { degrees: Reporter, ccw: bool },
    SetFps { fps: Reporter },
    RepeatStart { count: Reporter, end: usize },
    RepeatEnd { start: usize },
    ForeverEnd { start: usize },
    WhileStart { cond: Reporter, end: usize },
    WhileEnd { start: usize },
    Wait { ms: Reporter, factor: f64 },
    IfStart { cond: Reporter, next: usize },
    Jump { target: usize }
}

pub struct Program {
    pub scripts: Vec<Vec<Instr>>,
}
