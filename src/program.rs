use std::rc::Rc;

#[derive(Clone)]
pub enum Op {
    ChangeX { dx: f64 },
    ChangeY { dy: f64 },
    Turn { degrees: f64 },
    SetFps { fps: f64 },
    Repeat { times: u32, body: Rc<Vec<Op>> },
    Forever { body: Rc<Vec<Op>> },
}

pub struct Program {
    pub scripts: Vec<Vec<Op>>,
}
