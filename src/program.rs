pub enum Op {
    ChangeX { dx: f64 },
    ChangeY { dy: f64 },
    Turn { degrees: f64 },
}

pub struct Program {
    pub scripts: Vec<Vec<Op>>,
}
