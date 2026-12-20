#[derive(Clone, PartialEq)]
pub struct Particle {
    pub x: f64,
    pub y: f64,
    pub vel_x: f64,
    pub vel_y: f64,
    pub size: i16,
    pub bounciness: f64,

    pub max_velocity: f64,
    pub mass: f64,
    pub color: [u8; 4],
}

impl Particle {
    /// Move the particle one step and bounce it off the walls.
    pub fn update(&mut self, dt: f64, gravity: f64, window_width: u64, window_height: u64) {
        self.vel_y += gravity * dt;
        self.x += self.vel_x * dt;
        self.y += self.vel_y * dt;

        //*****************
        //* WALL COLLISIONS
        //******************
        // Left Wall
        if self.x < 0.0 {
            self.x = 0.0;
            if self.vel_x < 0.0 {
                self.vel_x = -(self.vel_x * self.bounciness);
            }
        }
        // Right Wall
        if self.x + self.size as f64 > window_width as f64 {
            self.x = window_width as f64 - self.size as f64;
            if self.vel_x > 0.0 {
                self.vel_x = -(self.vel_x * self.bounciness);
            }
        }
        // Top Wall
        if self.y < 0.0 {
            self.y = 0.0;
            if self.vel_y < 0.0 {
                self.vel_y = -(self.vel_y * self.bounciness);
            }
        }
        // Bottom Wall
        if self.y + self.size as f64 > window_height as f64 {
            self.y = window_height as f64 - self.size as f64;
            if self.vel_y > 0.0 {
                self.vel_y = -(self.vel_y * self.bounciness);
            }
        }
    }
}

/// How far two boxes overlap on each axis, or None if they aren't touching.
fn overlap(a: &Particle, b: &Particle) -> Option<(f64, f64)> {
    let ox = (a.x + a.size as f64).min(b.x + b.size as f64) - a.x.max(b.x);
    let oy = (a.y + a.size as f64).min(b.y + b.size as f64) - a.y.max(b.y);
    if ox > 0.0 && oy > 0.0 {
        Some((ox, oy))
    } else {
        None
    }
}

/// 1D collision with restitution `e`.
fn bounce(va: f64, vb: f64, ma: f64, mb: f64, e: f64) -> (f64, f64) {
    let total = ma + mb;
    let p = ma * va + mb * vb; // total momentum
    (
        (p + mb * e * (vb - va)) / total,
        (p + ma * e * (va - vb)) / total,
    )
}

/// Resolve a collision between two particles, if they overlap.
pub fn collide(a: &mut Particle, b: &mut Particle) {
    let Some((ox, oy)) = overlap(a, b) else {
        return;
    };

    let e = a.bounciness.min(b.bounciness);
    let total = a.mass + b.mass;

    // Resolve along the axis with the smaller overlap (that's the side they hit on)
    if ox < oy {
        let dir = if a.x < b.x { -1.0 } else { 1.0 }; // which way `a` gets pushed
                                                      // Push them apart so they don't overlap next step (heavier one moves less)
        a.x += dir * ox * (b.mass / total);
        b.x -= dir * ox * (a.mass / total);
        // Only bounce if they're moving toward each other
        if (b.vel_x - a.vel_x) * dir > 0.0 {
            (a.vel_x, b.vel_x) = bounce(a.vel_x, b.vel_x, a.mass, b.mass, e);
        }
    } else {
        let dir = if a.y < b.y { -1.0 } else { 1.0 };
        a.y += dir * oy * (b.mass / total);
        b.y -= dir * oy * (a.mass / total);
        if (b.vel_y - a.vel_y) * dir > 0.0 {
            (a.vel_y, b.vel_y) = bounce(a.vel_y, b.vel_y, a.mass, b.mass, e);
        }
    }
}

/// Mutable references to two different particles at once (`i != j`, either order).
pub fn pair_mut(particles: &mut [Particle], i: usize, j: usize) -> (&mut Particle, &mut Particle) {
    if i < j {
        let (left, right) = particles.split_at_mut(j);
        (&mut left[i], &mut right[0])
    } else {
        let (left, right) = particles.split_at_mut(i);
        (&mut right[0], &mut left[j])
    }
}

// fn particle_to_mouse_physics(
//     &mut self,
//     particles: &mut [Particle],
//     mousePos: (f32, f32),
//     dt: f64,
// ) {
// }
