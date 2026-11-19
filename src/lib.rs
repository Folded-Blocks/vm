use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

const SIZE: f64 = 40.0;

#[wasm_bindgen]
pub struct Vm {
    x: f64,
    y: f64,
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
            x: 0.0,
            y: 0.0,
            width: canvas.width() as f64,
            height: canvas.height() as f64,
            ctx,
        })
    }

    pub fn step(&mut self) {
        self.x += 1.0;
    }

    pub fn draw(&self) {
        // [0,0] is the center
        self.ctx.clear_rect(0.0, 0.0, self.width, self.height);
        self.ctx.set_fill_style_str("#da8d11");
        self.ctx.fill_rect(
            self.width / 2.0 + self.x - SIZE / 2.0,
            self.height / 2.0 - self.y - SIZE / 2.0,
            SIZE,
            SIZE,
        );
    }
}