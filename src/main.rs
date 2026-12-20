#![deny(clippy::all)]
#![forbid(unsafe_code)]

use error_iter::ErrorIter as _;
use log::error;
use pixels::{Error, Pixels, SurfaceTexture};
use rand::RngExt;
use std::io::{self, Write};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::dpi::LogicalSize;
use winit::event::{Event, WindowEvent};
use winit::event_loop::EventLoop;
use winit::keyboard::KeyCode;
use winit::window::Window;
use winit_input_helper::WinitInputHelper;
const WIDTH: u64 = 1000;
const HEIGHT: u64 = 800;

/// How much simulated time one physics step covers (60 steps per second).
const PHYSICS_DT: Duration = Duration::from_micros(16_667);
/// Most real time we'll try to catch up on in one frame. Stops a long stall
/// (e.g. dragging the window) from triggering hundreds of physics steps at once.
const MAX_FRAME_TIME: Duration = Duration::from_millis(250);
/// Representation of the application state. In this example, a box will bounce around the screen.

const MAX_PARTICLE_CHECK_DISTANCE: u64 = 100;
const NUM_PARTICLES: u64 = 5000;
const GRID_SIZE: u64 = MAX_PARTICLE_CHECK_DISTANCE;

struct World {
    window_width: u64,
    window_height: u64,
    gravity: f64, // m/s^2
    air_density: f64,
}

#[derive(Clone, PartialEq)]
struct Particle {
    x: f64,
    y: f64,
    vel_x: f64,
    vel_y: f64,
    size: i16,
    bounciness: f64,

    max_velocity: f64,
    mass: f64,
    color: [u8; 4],
}

// impl Particle {
//     pub fn new(
//         x: u64,
//         y: u64,
//         vel_x: f64,
//         vel_y: f64,
//         size: u64,
//         bounciness: f64,
//         max_velocity: f64,
//         mass: f64,
//         color: [u8; 4],
//     ) -> Self {
//         Self {
//             x,
//             y,
//             vel_x,
//             vel_y,
//             size,
//             bounciness,
//             max_velocity,
//             mass,
//             color,
//         }
//     }

//     fn update(&mut self) {
//         self.x += self.vel_x as u64;
//         self.y += self.vel_y as u64;

//     }
// }

fn main() -> Result<(), Error> {
    let mut rng = rand::rng();
    let mut mouse_pos = (0.0_f32, 0.0_f32);
    env_logger::init();
    let event_loop = EventLoop::new().unwrap();
    let mut input = WinitInputHelper::new();
    let window = {
        let size = LogicalSize::new(WIDTH as f64, HEIGHT as f64);
        #[allow(deprecated)]
        Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("Hello Pixels")
                        .with_inner_size(size)
                        .with_min_inner_size(size),
                )
                .unwrap(),
        )
    };

    let mut pixels = {
        let window_size = window.inner_size();
        let surface_texture = SurfaceTexture::new(window_size.width, window_size.height, &window);
        Pixels::new(WIDTH as u32, HEIGHT as u32, surface_texture)?
    };
    let mut world = World::new();

    // let mut particles: Vec<Particle> = (0..4000)
    //     .map(|i| {
    //         let size = 3;
    //         Particle {
    //             size,
    //             x: rng.random_range(0.0..=world.window_width as f64),
    //             y: rng.random_range(0.0..=world.window_height as f64),
    //             vel_x: rng.random_range(-150.0..=150.0),
    //             vel_y: rng.random_range(-150.0..=150.0),
    //             bounciness: 0.05,
    //             max_velocity: 1000.0,
    //             mass: 0.25,
    //             color: [0x44, 0x00, 0x00, 0xff],
    //         }
    //     })
    //     .collect();

    let GRID_WIDTH: u64 = world.window_width / GRID_SIZE;
    let GRID_HEIGHT: u64 = world.window_height / GRID_SIZE;

    let mut particles: Vec<Vec<Vec<Particle>>> =
        vec![vec![Vec::new(); GRID_WIDTH as usize]; GRID_HEIGHT as usize];

    let size = 3;
    let max_x = world.window_width.saturating_sub(1) as f64;
    let max_y = world.window_height.saturating_sub(1) as f64;

    for _ in 0..NUM_PARTICLES {
        let p = Particle {
            size,
            x: rng.random_range(0.0..=max_x),
            y: rng.random_range(0.0..=max_y),
            vel_x: rng.random_range(-150.0..=150.0),
            vel_y: rng.random_range(-150.0..=150.0),
            bounciness: 0.05,
            max_velocity: 1000.0,
            mass: 0.25,
            color: [0x44, 0x00, 0x00, 0xff],
        };

        let row = ((p.y / GRID_SIZE as f64) as usize).min(particles.len().saturating_sub(1));
        let col = ((p.x / GRID_SIZE as f64) as usize).min(particles[row].len().saturating_sub(1));
        particles[row][col].push(p);
    }

    // Fixed-timestep bookkeeping: real time that has passed but hasn't been simulated yet.
    let mut last_frame = Instant::now();
    let mut accumulator = Duration::ZERO;

    #[allow(deprecated)]
    let res = event_loop.run(|event, elwt| {
        match event {
            Event::Resumed => {}
            Event::NewEvents(_) => input.step(),
            Event::AboutToWait => input.end_step(),
            Event::DeviceEvent { event, .. } => {
                input.process_device_event(&event);
            }

            Event::WindowEvent { event, .. } => {
                if input.process_window_event(&event) {
                    // Save current mouse x and y
                    if let Some((x, y)) = input.cursor() {
                        mouse_pos = (x, y);
                    }

                    // Close events
                    if input.key_pressed(KeyCode::Escape) || input.close_requested() {
                        elwt.exit();
                        return;
                    }
                }

                // Draw the current frame
                if event == WindowEvent::RedrawRequested {
                    // Add the real time since the last frame to the accumulator
                    let now = Instant::now();
                    accumulator += (now - last_frame).min(MAX_FRAME_TIME);
                    last_frame = now;

                    // Run as many fixed-size physics steps as fit in the elapsed time.
                    // Fast frame rate -> 0 or 1 steps per frame; slow frame rate -> several.
                    // Either way the simulation advances at the same real-time speed.

                    let mut world_physics_time = Duration::ZERO;
                    let mut particle_physics_time = Duration::ZERO;
                    let mut physics_steps = 0u32;

                    while accumulator >= PHYSICS_DT {
                        let start = Instant::now();
                        world.particle_to_world_physics(
                            &mut particles,
                            PHYSICS_DT.as_secs_f64(),
                            &GRID_HEIGHT,
                            &GRID_WIDTH,
                        );
                        world_physics_time += start.elapsed();

                        let start = Instant::now();
                        // world.particle_to_particle_physics(
                        //     &mut particles,
                        //     &GRID_HEIGHT,
                        //     &GRID_WIDTH,
                        // );
                        particle_physics_time += start.elapsed();

                        physics_steps += 1;
                        accumulator -= PHYSICS_DT;
                    }

                    let start_draw_time = Instant::now();
                    world.draw(pixels.frame_mut(), &particles, &GRID_HEIGHT, &GRID_WIDTH);
                    let draw_duration = start_draw_time.elapsed();

                    print!(
                        "\rSteps: {} | World: {:.2}ms | P2P: {:.2}ms | \
                         Draw: {:.2}ms | Mouse: {:?}          ",
                        physics_steps,
                        world_physics_time.as_secs_f64() * 1000.0,
                        particle_physics_time.as_secs_f64() * 1000.0,
                        draw_duration.as_secs_f64() * 1000.0,
                        mouse_pos
                    );
                    io::stdout().flush().unwrap();

                    if let Err(err) = pixels.render() {
                        log_error("pixels.render", err);
                        elwt.exit();
                        return;
                    }

                    // Ask for the next frame
                    window.request_redraw();
                }
            }
            _ => {}
        }
    });
    res.map_err(|e| Error::UserDefined(Box::new(e)))
}

fn log_error<E: std::error::Error + 'static>(method_name: &str, err: E) {
    error!("{method_name}() failed: {err}");
    for source in err.sources().skip(1) {
        error!("  Caused by: {source}");
    }
}

impl World {
    fn new() -> Self {
        Self {
            window_width: WIDTH,
            window_height: HEIGHT,
            // gravity: 9.807,
            gravity: 0.0,
            air_density: 1.225,
        }
    }

    fn particle_to_world_physics(
        &mut self,
        particles: &mut Vec<Vec<Vec<Particle>>>,
        dt: f64,
        GRID_HEIGHT: &u64,
        GRID_WIDTH: &u64,
    ) {
        for r in 0..*GRID_HEIGHT as usize {
            for c in 0..*GRID_WIDTH as usize {
                for p in particles[r][c].iter_mut() {
                    // Apply gravity and velocity first
                    p.vel_y += self.gravity * dt;
                    p.x += p.vel_x * dt;
                    p.y += p.vel_y * dt;

                    // Left Wall
                    if p.x < 0.0 {
                        p.x = 0.0;
                        if p.vel_x < 0.0 {
                            p.vel_x = -(p.vel_x * p.bounciness);
                        }
                    }
                    // Right Wall
                    if p.x + p.size as f64 > self.window_width as f64 {
                        p.x = self.window_width as f64 - p.size as f64;
                        if p.vel_x > 0.0 {
                            p.vel_x = -(p.vel_x * p.bounciness);
                        }
                    }
                    // Top Wall
                    if p.y < 0.0 {
                        p.y = 0.0;
                        if p.vel_y < 0.0 {
                            p.vel_y = -(p.vel_y * p.bounciness);
                        }
                    }
                    // Bottom Wall
                    if p.y + p.size as f64 > self.window_height as f64 {
                        p.y = self.window_height as f64 - p.size as f64;
                        if p.vel_y > 0.0 {
                            p.vel_y = -(p.vel_y * p.bounciness);
                        }
                    }
                }
            }
        }
    }

    /// How far two boxes overlap on each axis, or None if they aren't touching.
    fn overlap(a: &Particle, b: &Particle) -> Option<(u64, u64)> {
        let min_x = a.x.max(b.x);
        let max_x = (a.x + a.size as f64).min(b.x + b.size as f64);
        let ox = max_x - min_x;

        let min_y = a.y.max(b.y);
        let max_y = (a.y + a.size as f64).min(b.y + b.size as f64);
        let oy = max_y - min_y;

        if ox > 0.0 && oy > 0.0 {
            Some((ox as u64, oy as u64))
        } else {
            None
        }
    }

    /// 1D collision with restitution `e`. Same math as your formula, written with one shared `e`.
    fn bounce(va: f64, vb: f64, ma: f64, mb: f64, e: f64) -> (f64, f64) {
        let total = ma + mb;
        let p = ma * va + mb * vb; // total momentum
        return (
            (p + mb * e * (vb - va)) / total,
            (p + ma * e * (va - vb)) / total,
        );
    }

    fn particle_to_particle_physics(
        &mut self,
        particles: &mut Vec<Vec<Vec<Particle>>>,
        GRID_HEIGHT: &u64,
        GRID_WIDTH: &u64,
    ) {


        const range: u64 = 1;

        for r in 0..*GRID_HEIGHT as usize {
            for c in 0..*GRID_WIDTH as usize {
                for i in 0..particles[r][c].len() {
                    let (left, right) = particles[r][c].split_at_mut(i + 1);
                    let a = &mut left[i];

                    for b in right.iter_mut() {
                        let Some((ox, oy)) = Self::overlap(a, b) else {
                            continue;
                        };

                        let e = a.bounciness.min(b.bounciness);
                        let total = a.mass + b.mass;

                        // Resolve along the axis with the smaller overlap (that's the side they hit on)
                        if ox < oy {
                            let dir: f64 = if a.x < b.x { -1.0 } else { 1.0 }; // which way `a` gets pushed
                                                                               // Push them apart so they don't overlap next step (heavier one moves less)
                            a.x += (dir * ox as f64 * (b.mass / total));
                            b.x -= (dir * ox as f64 * (a.mass / total));
                            // Only bounce if they're moving toward each other
                            if (b.vel_x - a.vel_x) * dir > 0.0 {
                                (a.vel_x, b.vel_x) =
                                    Self::bounce(a.vel_x, b.vel_x, a.mass, b.mass, e);
                            }
                        } else {
                            let dir = if a.y < b.y { -1.0 } else { 1.0 };
                            a.y += (dir * oy as f64 * (b.mass / total));
                            b.y -= (dir * oy as f64 * (a.mass / total));
                            if (b.vel_y - a.vel_y) * dir > 0.0 {
                                (a.vel_y, b.vel_y) =
                                    Self::bounce(a.vel_y, b.vel_y, a.mass, b.mass, e);
                            }
                        }
                    }
                }
            }
        }
    }

    // fn particle_to_mouse_physics(
    //     &mut self,
    //     particles: &mut [Particle],
    //     mousePos: (f32, f32),
    //     dt: f64,
    // ) {
    // }

    /// Draw the `World` state to the frame buffer.
    ///
    /// Assumes the default texture format: `wgpu::TextureFormat::Rgba8UnormSrgb`
    fn draw(
        &self,
        frame: &mut [u8],
        particles: &Vec<Vec<Vec<Particle>>>,
        GRID_HEIGHT: &u64,
        GRID_WIDTH: &u64,
    ) {
        let bg = [0x44, 0x44, 0x44, 0xff];

        let w = self.window_width as u64;
        let h = self.window_height as u64;

        // Fill background once
        for pixel in frame.as_chunks_mut::<4>().0.iter_mut() {
            pixel.copy_from_slice(&bg);
        }

        // Draw each particle's box (clamped to screen bounds)
        for r in 0..*GRID_HEIGHT as usize {
            for c in 0..*GRID_WIDTH as usize {
                for p in particles[r][c].iter() {
                    let fg = p.color;
                    // Round the f64 position to the pixel grid for drawing
                    let (px, py) = (p.x as u64, p.y as u64);
                    let x_start = px.max(0) as usize;
                    let x_end = (px + p.size as u64).min(w).max(0) as usize;
                    let y_start = py.max(0) as usize;
                    let y_end = (py + p.size as u64).min(h).max(0) as usize;

                    for y in y_start..y_end {
                        for x in x_start..x_end {
                            let idx = (y * self.window_width as usize + x) * 4;
                            frame[idx..idx + 4].copy_from_slice(&fg);
                        }
                    }
                }
            }
        }
    }
}
