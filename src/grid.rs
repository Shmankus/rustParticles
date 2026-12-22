use crate::particle::Particle;
use crate::obstacle::Obstacle;

/// Particle indices bucketed by cell, built with a counting sort into buffers
/// that are reused every step. The particles in cell `k` are
/// `indices[start[k]..start[k + 1]]`; `keys[i]` is the cell particle `i` is in.
struct CellIndex {
    cols: usize,
    rows: usize,
    start: Vec<u32>,
    fill: Vec<u32>,
    indices: Vec<u32>,
    keys: Vec<u32>,
}

impl CellIndex {
    fn new(cols: usize, rows: usize) -> Self {
        Self {
            cols,
            rows,
            start: vec![0; cols * rows + 1],
            fill: vec![0; cols * rows],
            indices: Vec::new(),
            keys: Vec::new(),
        }
    }

    fn build(&mut self, keys: impl Iterator<Item = usize>) {
        // Count particles per cell (shifted by one so the prefix sum gives start offsets)
        self.start.fill(0);
        self.keys.clear();
        for k in keys {
            self.keys.push(k as u32);
            self.start[k + 1] += 1;
        }
        for i in 1..self.start.len() {
            self.start[i] += self.start[i - 1];
        }
        // Scatter indices into their cell's slot range
        self.fill.copy_from_slice(&self.start[..self.start.len() - 1]);
        self.indices.resize(self.keys.len(), 0);
        for (i, &k) in self.keys.iter().enumerate() {
            let k = k as usize;
            self.indices[self.fill[k] as usize] = i as u32;
            self.fill[k] += 1;
        }
    }

    fn cell(&self, k: usize) -> &[u32] {
        &self.indices[self.start[k] as usize..self.start[k + 1] as usize]
    }

    /// Calls `f(i, j)` once for every pair of particles in the same or adjacent
    /// cells (`i != j`, in no particular order). Never pairs a particle with itself.
    ///
    /// Each cell is paired with itself and with only the 4 neighbors "ahead" of it
    /// (right, and the 3 below), so every pair of cells is visited exactly once
    /// and no `j > i` check is needed.
    fn for_each_pair(&self, mut f: impl FnMut(usize, usize)) {
        const AHEAD: [(isize, usize); 4] = [(1, 0), (-1, 1), (0, 1), (1, 1)];
        for r in 0..self.rows {
            for c in 0..self.cols {
                let here = self.cell(r * self.cols + c);
                if here.is_empty() {
                    continue;
                }
                // Pairs inside this cell
                for (n, &i) in here.iter().enumerate() {
                    for &j in &here[n + 1..] {
                        f(i as usize, j as usize);
                    }
                }
                // Pairs with the neighbors ahead
                for (dc, dr) in AHEAD {
                    let nc = c as isize + dc;
                    let nr = r + dr;
                    if nc < 0 || nc as usize >= self.cols || nr >= self.rows {
                        continue;
                    }
                    let there = self.cell(nr * self.cols + nc as usize);
                    for &i in here {
                        for &j in there {
                            f(i as usize, j as usize);
                        }
                    }
                }
            }
        }
    }
}

/// Uniform spatial grid over the world, storing particle *indices* (not copies),
/// used to find collision pairs.
pub struct Grid {
    cell_size: f64,
    cols: usize,
    rows: usize,
    base: CellIndex,
}

impl Grid {
    /// `cell_size` must be at least the largest collision distance (the largest
    /// particle size).
    pub fn new(cell_size: f64, width: u64, height: u64) -> Self {
        let cols = ((width as f64 / cell_size).ceil() as usize).max(1);
        let rows = ((height as f64 / cell_size).ceil() as usize).max(1);
        Self {
            cell_size,
            cols,
            rows,
            base: CellIndex::new(cols, rows),
        }
    }

    pub fn rebuild(&mut self, particles: &[Particle]) {
        let (size, cols, rows) = (self.cell_size, self.cols, self.rows);
        self.base.build(particles.iter().map(|p| {
            // Cell containing `p`, clamped to the grid
            let c = ((p.x / size).max(0.0) as usize).min(cols - 1);
            let r = ((p.y / size).max(0.0) as usize).min(rows - 1);
            r * cols + c
        }));
    }

    /// Calls `f(i, j)` once for every pair of particles in the same or adjacent
    /// cells (as of the last rebuild), `i != j`. Use it for collisions.
    pub fn for_each_pair(&self, f: impl FnMut(usize, usize)) {
        self.base.for_each_pair(f);
    }
}
