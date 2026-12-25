mod compile;
mod program;
mod script;
mod sprite;

use script::Script;
use sprite::Sprite;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{ CanvasRenderingContext2d, HtmlCanvasElement, HtmlImageElement };

const FPS: f64 = 60.0;

#[wasm_bindgen]
pub struct Vm {
    sprites: Vec<Sprite>,
    scripts: Vec<Script>,
    base_fps: f64,
    fps: f64,
    last: Option<f64>,
    acc: f64,
    width: f64,
    height: f64,
    ctx: CanvasRenderingContext2d,
}

#[wasm_bindgen]
impl Vm {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: HtmlCanvasElement) -> Result<Vm, JsValue> {
        let ctx = canvas
            .get_context("2d")?
            .ok_or("could not get 2d context")?
            .dyn_into::<CanvasRenderingContext2d>()?;

        Ok(Vm {
            sprites: vec![Sprite::stage()],
            scripts: Vec::new(),
            base_fps: FPS,
            fps: FPS,
            last: None,
            acc: 0.0,
            width: canvas.width() as f64,
            height: canvas.height() as f64,
            ctx,
        })
    }

    // Returns the sprite's id
    pub fn add_sprite(&mut self) -> usize {
        self.sprites.push(Sprite::new());
        self.sprites.len() - 1
    }

    pub fn set_costume(&mut self, id: usize, image: HtmlImageElement) {
        if let Some(s) = self.sprites.get_mut(id) {
            s.costume = Some(image);
        }
    }

    pub fn change_x(&mut self, id: usize, dx: f64) {
        if let Some(s) = self.sprites.get_mut(id) {
            s.change_x(dx);
        }
    }

    pub fn change_y(&mut self, id: usize, dy: f64) {
        if let Some(s) = self.sprites.get_mut(id) {
            s.change_y(dy);
        }
    }

    pub fn turn(&mut self, id: usize, degrees: f64) {
        if let Some(s) = self.sprites.get_mut(id) {
            s.turn(degrees);
        }
    }

    pub fn go_to(&mut self, id: usize, x: f64, y: f64) {
        if let Some(s) = self.sprites.get_mut(id) {
            s.go_to(x, y);
        }
    }

    pub fn direction(&self, id: usize) -> f64 {
        self.sprites.get(id).map_or(90.0, |s| s.direction)
    }

    pub fn x(&self, id: usize) -> f64 {
        self.sprites.get(id).map_or(0.0, |s| s.x)
    }

    pub fn y(&self, id: usize) -> f64 {
        self.sprites.get(id).map_or(0.0, |s| s.y)
    }

    pub fn draw(&self) -> Result<(), JsValue> {
        self.ctx.clear_rect(0.0, 0.0, self.width, self.height);
        for sprite in &self.sprites {
            sprite.draw(&self.ctx, self.width, self.height)?;
        }
        Ok(())
    }

    /// Compile the program and (re)start its scripts on the sprite
    pub fn start(&mut self, id: usize, program_json: &str) -> Result<(), JsError> {
        let program = compile::compile(program_json)?;
        self.scripts.clear();
        self.fps = self.base_fps;
        self.last = None;
        self.acc = 0.0;
        if id < self.sprites.len() {
            for ops in program.scripts {
                self.scripts.push(Script::new(id, ops));
            }
        }
        Ok(())
    }

    pub fn set_fps(&mut self, fps: f64) {
        let fps = if fps.is_finite() { fps.max(1.0) } else { FPS };
        self.base_fps = fps;
        self.fps = fps;
    }

    pub fn fps(&self) -> f64 {
        self.base_fps
    }

    pub fn stop(&mut self) {
        self.scripts.clear();
    }

    pub fn debug(&self) -> String {
        let mut out = format!("fps {}\nscripts {}\n", self.fps, self.scripts.len());
        for (i, s) in self.scripts.iter().enumerate() {
            out.push_str(
                &format!("  script {i}: sprite {} pc {}/{}\n", s.sprite(), s.pc(), s.code_len())
            );
        }
        for (i, sp) in self.sprites.iter().enumerate() {
            if sp.is_stage {
                out.push_str(&format!("  sprite {i}: stage\n"));
                continue;
            }
            out.push_str(
                &format!("  sprite {i}: x {:.1} y {:.1} dir {:.1}\n", sp.x, sp.y, sp.direction)
            );
        }
        out
    }

    pub fn frame(&mut self, now: f64) -> Result<bool, JsValue> {
        let step = 1000.0 / self.fps;
        let elapsed = match self.last.replace(now) {
            Some(last) => now - last,
            None => step,
        };
        self.acc += elapsed;

        if self.acc >= step {
            self.acc %= step;
            let sprites = &mut self.sprites;
            let fps = &mut self.fps;
            self.scripts.retain_mut(|s| s.step(sprites, fps, now));
            self.draw()?;
        }
        Ok(!self.scripts.is_empty())
    }
}
