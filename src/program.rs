#[derive(Clone, Copy)]
pub enum Instr {
    ChangeX { dx: f64 },
    ChangeY { dy: f64 },
    Turn { degrees: f64 },
    SetFps { fps: f64 },
    RepeatStart { count: u32, end: usize },
    RepeatEnd { start: usize },
    ForeverEnd { start: usize }
}

pub struct Program {
    pub scripts: Vec<Vec<Instr>>,
}
