#[derive(Clone, PartialEq, Copy)]
pub struct Obstacle {
    pub x: f64,
    pub y: f64,
    pub width: i16,
    pub height: i16,
    pub bounciness: f64,
    pub mass: f64,
}

impl Obstacle {
    /// Center point of the particle's box (`x`/`y` are the top-left corner).
    pub fn center(&self) -> (f64, f64) {
        let width_half = self.width as f64 / 2.0;
        let height_half = self.height as f64 / 2.0;
        (self.x + width_half, self.y + height_half)
    }
}
