use crate::particle::Particle;
const WIDTH: u64 = 35;
const HEIGHT: u64 = 1000;

pub struct World {
    pub window_width: u64,
    pub window_height: u64,
    pub gravity: f64, // m/s^2
}
fn colorizer(stress: f64, size:i16) -> [u8; 4] {
    if stress > size as f64 {
        return [0x44, 0x22, 0x00, 0xff];
    }
    return [0x00, 0x00, 0x44, 0xff];
}

impl World {
    pub fn new() -> Self {
        Self {
            window_width: WIDTH,
            window_height: HEIGHT,
            // gravity: 9.807,
            gravity: 9.0,
        }
    }

    /// Draw the `World` state to the frame buffer.
    ///
    /// Assumes the default texture format: `wgpu::TextureFormat::Rgba8UnormSrgb`
    pub fn draw(&self, frame: &mut [u8], particles: &[Particle]) {
        let bg: [u8; 4] = [0x44, 0x44, 0x44, 0xff];

        let w = self.window_width as u64;
        let h = self.window_height as u64;

        // Fill background once
        for pixel in frame.as_chunks_mut::<4>().0.iter_mut() {
            pixel.copy_from_slice(&bg);
        }

        // Draw each particle's box (clamped to screen bounds)
        for p in particles.iter() {
            // Round the f64 position to the pixel grid for drawing
            let (px, py) = (p.x as u64, p.y as u64);
            let x_start = px.max(0) as usize;
            let x_end = (px + p.size as u64).min(w).max(0) as usize;
            let y_start = py.max(0) as usize;
            let y_end = (py + p.size as u64).min(h).max(0) as usize;

            for y in y_start..y_end {
                for x in x_start..x_end {
                    let idx = (y * self.window_width as usize + x) * 4;
                    frame[idx..idx + 4].copy_from_slice(&colorizer(p.stress, p.size));
                }
            }
        }
    }
}
