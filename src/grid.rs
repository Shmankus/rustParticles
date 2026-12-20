use crate::particle::Particle;

/// Uniform spatial grid over the world, storing particle *indices* (not copies).
///
/// Rebuilt every physics step with a counting sort, reusing its buffers, so it
/// never allocates after the first step. The particles in cell `k` are
/// `indices[start[k]..start[k + 1]]`.
pub struct Grid {
    cell_size: f64,
    cols: usize,
    rows: usize,
    start: Vec<u32>,
    fill: Vec<u32>,
    indices: Vec<u32>,
    /// Cell key of each particle at the last rebuild.
    keys: Vec<u32>,
}

impl Grid {
    /// `cell_size` must be at least the largest interaction distance
    /// (for box collisions: the largest particle size).
    pub fn new(cell_size: f64, width: u64, height: u64) -> Self {
        let cols = ((width as f64 / cell_size).ceil() as usize).max(1);
        let rows = ((height as f64 / cell_size).ceil() as usize).max(1);
        Self {
            cell_size,
            cols,
            rows,
            start: vec![0; cols * rows + 1],
            fill: vec![0; cols * rows],
            indices: Vec::new(),
            keys: Vec::new(),
        }
    }

    /// (col, row) of the cell containing `p`, clamped to the grid.
    fn cell_of(&self, p: &Particle) -> (usize, usize) {
        let c = ((p.x / self.cell_size).max(0.0) as usize).min(self.cols - 1);
        let r = ((p.y / self.cell_size).max(0.0) as usize).min(self.rows - 1);
        (c, r)
    }

    fn key(&self, p: &Particle) -> usize {
        let (c, r) = self.cell_of(p);
        r * self.cols + c
    }

    pub fn rebuild(&mut self, particles: &[Particle]) {
        // Count particles per cell (shifted by one so the prefix sum gives start offsets)
        self.start.fill(0);
        self.keys.clear();
        for p in particles {
            let k = self.key(p);
            self.keys.push(k as u32);
            self.start[k + 1] += 1;
        }
        for i in 1..self.start.len() {
            self.start[i] += self.start[i - 1];
        }
        // Scatter indices into their cell's slot range
        self.fill.copy_from_slice(&self.start[..self.start.len() - 1]);
        self.indices.resize(particles.len(), 0);
        for (i, &k) in self.keys.iter().enumerate() {
            let k = k as usize;
            self.indices[self.fill[k] as usize] = i as u32;
            self.fill[k] += 1;
        }
    }

    /// Calls `f(i, j)` once for every pair of particles in the same or adjacent
    /// cells (as of the last rebuild), with `i < j`. Never pairs a particle with itself.
    pub fn for_each_pair(&self, mut f: impl FnMut(usize, usize)) {
        for (i, &k) in self.keys.iter().enumerate() {
            let (c, r) = (k as usize % self.cols, k as usize / self.cols);
            for nr in r.saturating_sub(1)..=(r + 1).min(self.rows - 1) {
                for nc in c.saturating_sub(1)..=(c + 1).min(self.cols - 1) {
                    let k = nr * self.cols + nc;
                    for &j in &self.indices[self.start[k] as usize..self.start[k + 1] as usize] {
                        let j = j as usize;
                        if j > i {
                            f(i, j);
                        }
                    }
                }
            }
        }
    }
}
