use crate::obstacle::Obstacle;
use crate::particle::Particle;
const WIDTH: u64 = 500;
const HEIGHT: u64 = 500;

pub struct World {
    pub window_width: u64,
    pub window_height: u64,
    pub gravity: f64, // m/s^2
}

fn map_color(stress: f64, cold: [u8; 4], hot: [u8; 4]) -> [u8; 4] {
    let r1 = cold[0] as f32;
    let g1 = cold[1] as f32;
    let b1 = cold[2] as f32;
    let a1 = cold[3] as f32;

    let r2 = hot[0] as f32;
    let g2 = hot[1] as f32;
    let b2 = hot[2] as f32;
    let a2 = hot[3] as f32;

    let r = (r1 + (r2 - r1) * stress as f32).round() as u8;
    let g = (g1 + (g2 - g1) * stress as f32).round() as u8;
    let b = (b1 + (b2 - b1) * stress as f32).round() as u8;
    let a = (a1 + (a2 - a1) * stress as f32).round() as u8;

    return [r, g, b, a];
}

impl World {
    pub fn new() -> Self {
        Self {
            window_width: WIDTH,
            window_height: HEIGHT,
            // gravity: 9.807,
            gravity: 0.0,
        }
    }

    /// Draw the `World` state to the frame buffer.
    ///
    /// Assumes the default texture format: `wgpu::TextureFormat::Rgba8UnormSrgb`
    pub fn draw(
        &self,
        frame: &mut [u8],
        particles: &[Particle],
        obstacles: &[Obstacle],
        max_stress: &f64,
    ) {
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
                    frame[idx..idx + 4].copy_from_slice(&map_color(
                        (p.stress / 100.0).clamp(0.0, 1.0),
                        [0x00, 0x00, 0xff, 0xff],
                        [0xff, 0x55, 0x00, 0xff],
                    ));
                }
            }
        }
        // Draw each obstacle's box (clamped to screen bounds)
        for o in obstacles.iter() {
            // Round the f64 position to the pixel grid for drawing
            let (px, py) = (o.x as u64, o.y as u64);
            let x_start = px.max(0) as usize;
            let x_end = (px + o.width as u64).min(w).max(0) as usize;
            let y_start = py.max(0) as usize;
            let y_end = (py + o.height as u64).min(h).max(0) as usize;

            for y in y_start..y_end {
                for x in x_start..x_end {
                    let idx = (y * self.window_width as usize + x) * 4;
                    frame[idx..idx + 4].copy_from_slice(&[0x00, 0x88, 0x00, 0xff]);
                }
            }
        }
    }
}
