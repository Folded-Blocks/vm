use wasm_bindgen::JsValue;
use web_sys::{ CanvasRenderingContext2d, HtmlImageElement };

pub struct Sprite {
    pub is_stage: bool,
    pub x: f64,
    pub y: f64,
    pub direction: f64,
    pub size: f64,
    pub visible: bool,
    pub costume: Option<HtmlImageElement>,
}

impl Sprite {
    pub fn new() -> Self {
        Sprite {
            is_stage: false,
            x: 0.0,
            y: 0.0,
            direction: 90.0,
            size: 100.0,
            visible: true,
            costume: None,
        }
    }

    pub fn stage() -> Self {
        Sprite { is_stage: true, ..Sprite::new() }
    }

    pub fn change_x(&mut self, dx: f64) {
        if self.is_stage {
            return;
        }
        self.x += dx;
    }

    pub fn change_y(&mut self, dy: f64) {
        if self.is_stage {
            return;
        }
        self.y += dy;
    }

    pub fn turn(&mut self, degrees: f64) {
        if self.is_stage {
            return;
        }
        self.direction = (self.direction + degrees).rem_euclid(360.0);
    }

    pub fn go_to(&mut self, x: f64, y: f64) {
        if self.is_stage {
            return;
        }
        self.x = x;
        self.y = y;
    }

    pub fn draw(
        &self,
        ctx: &CanvasRenderingContext2d,
        stage_w: f64,
        stage_h: f64
    ) -> Result<(), JsValue> {
        let Some(img) = &self.costume else {
            return Ok(());
        };
        if !self.visible {
            return Ok(());
        }

        let scale = self.size / 100.0;
        let w = (img.natural_width() as f64) * scale;
        let h = (img.natural_height() as f64) * scale;

        ctx.save();
        ctx.translate(stage_w / 2.0 + self.x, stage_h / 2.0 - self.y)?;
        ctx.rotate((self.direction - 90.0).to_radians())?;
        ctx.draw_image_with_html_image_element_and_dw_and_dh(img, -w / 2.0, -h / 2.0, w, h)?;
        ctx.restore();
        Ok(())
    }

    #[allow(dead_code)]
    pub fn reset(&mut self) {
        self.x = 0.0;
        self.y = 0.0;
        self.direction = 90.0;
    }

}
