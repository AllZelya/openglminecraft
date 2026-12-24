//! Seeded Perlin noise that gives exactly the same values as the C# version.

/// .NET's `new Random(seed)` (Knuth's subtractive generator). Reimplemented so that
/// one seed produces the same world in C# and in Rust.
struct DotNetRandom {
    state: [i32; 56],
    next: usize,
    next_p: usize,
}

impl DotNetRandom {
    fn new(seed: i32) -> Self {
        let mut state = [0i32; 56];
        let mut mj = 161803398 - seed.checked_abs().unwrap_or(i32::MAX);
        state[55] = mj;
        let mut mk = 1i32;
        for i in 1..55 {
            let ii = 21 * i % 55;
            state[ii] = mk;
            mk = mj.wrapping_sub(mk);
            if mk < 0 {
                mk = mk.wrapping_add(i32::MAX);
            }
            mj = state[ii];
        }
        for _ in 0..4 {
            for i in 1..56 {
                state[i] = state[i].wrapping_sub(state[1 + (i + 30) % 55]);
                if state[i] < 0 {
                    state[i] = state[i].wrapping_add(i32::MAX);
                }
            }
        }
        Self { state, next: 0, next_p: 21 }
    }

    /// 0..max
    fn next(&mut self, max: i32) -> i32 {
        let step = |i: usize| if i + 1 >= 56 { 1 } else { i + 1 };
        self.next = step(self.next);
        self.next_p = step(self.next_p);
        let mut value = self.state[self.next].wrapping_sub(self.state[self.next_p]);
        if value == i32::MAX {
            value -= 1;
        }
        if value < 0 {
            value = value.wrapping_add(i32::MAX);
        }
        self.state[self.next] = value;
        (value as f64 * (1.0 / i32::MAX as f64) * max as f64) as i32
    }
}

/// Ken Perlin's improved noise.
pub struct Perlin {
    p: [usize; 512],
}

fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(t: f64, a: f64, b: f64) -> f64 {
    a + t * (b - a)
}

fn grad(hash: usize, x: f64, y: f64, z: f64) -> f64 {
    let h = hash & 15;
    let u = if h < 8 { x } else { y };
    let v = if h < 4 {
        y
    } else if h == 12 || h == 14 {
        x
    } else {
        z
    };
    (if h & 1 == 0 { u } else { -u }) + (if h & 2 == 0 { v } else { -v })
}

impl Perlin {
    pub fn new(seed: i32) -> Self {
        let mut random = DotNetRandom::new(seed);
        let mut perm: [usize; 256] = std::array::from_fn(|i| i);
        for i in (1..256).rev() {
            perm.swap(i, random.next(i as i32 + 1) as usize);
        }
        Self { p: std::array::from_fn(|i| perm[i & 255]) }
    }

    /// roughly -1..1
    pub fn noise(&self, x: f64, y: f64, z: f64) -> f64 {
        let p = &self.p;
        let (fx, fy, fz) = (x.floor(), y.floor(), z.floor());
        let (x, y, z) = (x - fx, y - fy, z - fz);
        let cell = |f: f64| (f as i32 & 255) as usize;
        let (xi, yi, zi) = (cell(fx), cell(fy), cell(fz));
        let (u, v, w) = (fade(x), fade(y), fade(z));

        let a = p[xi] + yi;
        let (aa, ab) = (p[a] + zi, p[a + 1] + zi);
        let b = p[xi + 1] + yi;
        let (ba, bb) = (p[b] + zi, p[b + 1] + zi);

        lerp(
            w,
            lerp(
                v,
                lerp(u, grad(p[aa], x, y, z), grad(p[ba], x - 1.0, y, z)),
                lerp(u, grad(p[ab], x, y - 1.0, z), grad(p[bb], x - 1.0, y - 1.0, z)),
            ),
            lerp(
                v,
                lerp(u, grad(p[aa + 1], x, y, z - 1.0), grad(p[ba + 1], x - 1.0, y, z - 1.0)),
                lerp(u, grad(p[ab + 1], x, y - 1.0, z - 1.0), grad(p[bb + 1], x - 1.0, y - 1.0, z - 1.0)),
            ),
        )
    }

    /// fractal brownian motion in 2D, normalised to about -1..1
    pub fn fbm(&self, x: f64, z: f64, octaves: u32) -> f64 {
        let (mut sum, mut amplitude, mut frequency, mut norm) = (0.0, 1.0, 1.0, 0.0);
        for _ in 0..octaves {
            sum += self.noise(x * frequency, 0.37, z * frequency) * amplitude;
            norm += amplitude;
            amplitude *= 0.5;
            frequency *= 2.0;
        }
        sum / norm
    }
}
