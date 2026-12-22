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
use winit::event::MouseButton;
use winit::event::{Event, WindowEvent};
use winit::event_loop::EventLoop;
use winit::keyboard::KeyCode;
use winit::window::Window;
use winit_input_helper::WinitInputHelper;

mod grid;
use grid::Grid;
mod particle;
use particle::{collide, pair_mut, Particle};
mod obstacle;
use obstacle::Obstacle;

mod world;
use world::World;

/// How much simulated time one physics step covers (60 steps per second).
const PHYSICS_DT: Duration = Duration::from_micros(16_667);
/// Most real time we'll try to catch up on in one frame. Stops a long stall
/// (e.g. dragging the window) from triggering hundreds of physics steps at once.
const MAX_FRAME_TIME: Duration = Duration::from_millis(250);
/// Representation of the application state. In this example, a box will bounce around the screen.
const NUM_PARTICLES: u64 = 20000;
const PARTICLE_SIZE: i16 = 3;
/// Grid cell size. Must be at least the largest interaction distance, which
/// for box collisions is the largest particle size. Bigger = more checks.
const COLLISION_GRID_SIZE: f64 = PARTICLE_SIZE as f64;

struct Mouse {
    x: f64,
    y: f64,
    x_vel: f64,
    y_vel: f64,
    left_mouse_down: bool,
    left_mouse_pressed: bool,
}

fn main() -> Result<(), Error> {
    let mut rng = rand::rng();

    let world = World::new();
    let mut p2p_grid = Grid::new(COLLISION_GRID_SIZE, world.window_width, world.window_height);

    // spawning random particles
    let mut particles: Vec<Particle> = Vec::with_capacity(NUM_PARTICLES as usize);
    let size = PARTICLE_SIZE;
    let max_x = world.window_width.saturating_sub(1) as f64;
    let max_y = world.window_height.saturating_sub(1) as f64;
    //left side
    for _ in 0..NUM_PARTICLES / 2 {
        let p = Particle {
            size,
            x: rng.random_range(0.0..=max_x),
            y: rng.random_range(0.0..=max_y),
            vel_x: rng.random_range(-150.0..=150.0),
            vel_y: rng.random_range(-150.0..=150.0),
            // vel_x: 0.0,
            // vel_y: 0.0,
            bounciness: 1.0,
            max_velocity: 10000.0,
            mass: 10000.0,
            stress: 0.0,
        };
        particles.push(p);
    }
    println!("Particles Spawned: {}", particles.len());

    let mut obstacles: Vec<Obstacle> = Vec::new();
    obstacles.push(Obstacle {
        x: world.window_width as f64 / 2.0,
        y: world.window_height as f64 / 2.0,
        width: 100,
        height: 100,
        bounciness: 1.0,
        mass: 10000.0,
    });

    println!("Obstacles Spawned: {}", obstacles.len());

    let mut mouse = Mouse {
        x: 0.0,
        y: 0.0,
        x_vel: 0.0,
        y_vel: 0.0,
        left_mouse_down: false,
        left_mouse_pressed: false,
    };

    env_logger::init();
    let event_loop = EventLoop::new().unwrap();
    let mut input = WinitInputHelper::new();
    let window = {
        let size = LogicalSize::new(world.window_width as f64, world.window_height as f64);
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
        Pixels::new(
            world.window_width as u32,
            world.window_height as u32,
            surface_texture,
        )?
    };

    // Fixed-timestep bookkeeping: real time that has passed but hasn't been simulated yet.
    let mut last_frame = Instant::now();
    let mut accumulator = Duration::ZERO;
    let mut prev_mouse_x = 0.0;
    let mut prev_mouse_y = 0.0;
    let mut max_stress: f64 = 0.0;

    let mut drag_offset: Option<(f64, f64)> = None;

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
                        mouse.x = x as f64;
                        mouse.y = y as f64;
                    }
                    // left mouse button down
                    mouse.left_mouse_down = input.mouse_held(MouseButton::Left);
                    // left mouse button pressed
                    mouse.left_mouse_pressed = input.mouse_pressed(MouseButton::Left);
                    // closes app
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

                    let mut world_physics_time = Duration::ZERO;
                    let mut particle_physics_time = Duration::ZERO;
                    let mut obstacle_physics_time = Duration::ZERO;
                    let mut draw_duration = Duration::ZERO;
                    // let mut physics_steps = 0u32;

                    for o in &mut obstacles {
                        let mouse_x_in = mouse.x >= o.x && mouse.x <= o.x + o.width as f64;
                        let mouse_y_in = mouse.y >= o.y && mouse.y <= o.y + o.height as f64;

                        if mouse.left_mouse_pressed && mouse_x_in && mouse_y_in {
                            drag_offset = Some((mouse.x - o.x, mouse.y - o.y));
                        }

                        if !mouse.left_mouse_down {
                            drag_offset = None;
                        }

                        if let Some((offset_x, offset_y)) = drag_offset {
                            o.x = mouse.x - offset_x;
                            o.y = mouse.y - offset_y;
                        }
                    }

                    while accumulator >= PHYSICS_DT {
                        let dt = PHYSICS_DT.as_secs_f64();

                        mouse.x_vel = (mouse.x - prev_mouse_x) / dt * 0.5;
                        mouse.y_vel = (mouse.y - prev_mouse_y) / dt * 0.5;
                        prev_mouse_x = mouse.x;
                        prev_mouse_y = mouse.y;

                        let start = Instant::now();
                        for p in &mut particles {
                            if p.stress > max_stress {
                                max_stress = p.stress
                            }
                            p.stress *= 0.9;
                        }
                        p2p_grid.rebuild(&mut particles);
                        p2p_grid.for_each_pair(|i, j| {
                            let (a, b) = pair_mut(&mut particles, i, j);
                            collide(a, b);
                        });
                        particle_physics_time += start.elapsed();

                        let start = Instant::now();
                        for p in &mut particles {
                            p.update(dt, world.gravity, world.window_width, world.window_height);
                        }
                        world_physics_time += start.elapsed();

                        accumulator -= PHYSICS_DT;
                    }

                    let start = Instant::now();
                    world.draw(pixels.frame_mut(), &particles, &obstacles, &max_stress);
                    draw_duration += start.elapsed();

                    let mut out = io::stdout().lock();
                    write!(
                        out,
                        "\r\x1b[Object: {:.2} Mouse_Held: {:.5} | World: {:.2}ms | P2P: {:.2}ms | \
                        Draw: {:.2}ms | Stress: {}",
                        // physics_steps,
                        obstacle_physics_time.as_secs_f64() * 1000.0,
                        mouse.left_mouse_down,
                        world_physics_time.as_secs_f64() * 1000.0,
                        particle_physics_time.as_secs_f64() * 1000.0,
                        draw_duration.as_secs_f64() * 1000.0,
                        max_stress
                    )
                    .ok();
                    let _ = out.flush();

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
