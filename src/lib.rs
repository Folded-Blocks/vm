mod compile;
mod program;
mod sprite;

use sprite::Sprite;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{ CanvasRenderingContext2d, HtmlCanvasElement, HtmlImageElement };

#[wasm_bindgen]
pub struct Vm {
    sprites: Vec<Sprite>,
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
            sprites: Vec::new(),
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

    pub fn draw(&self) -> Result<(), JsValue> {
        self.ctx.clear_rect(0.0, 0.0, self.width, self.height);
        for sprite in &self.sprites {
            sprite.draw(&self.ctx, self.width, self.height)?;
        }
        Ok(())
    }

    /// Run every script in the program on it
    pub fn start(&mut self, id: usize, program_json: &str) -> Result<(), JsError> {
        let program = compile::compile(program_json)?;
        let Some(sprite) = self.sprites.get_mut(id) else {
            return Ok(());
        };
        for script in &program.scripts {
            for op in script {
                sprite.apply(op);
            }
        }
        Ok(())
    }
}
