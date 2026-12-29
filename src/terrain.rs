//! The landscape: one heightfield, baked once on every core. Every noise
//! in it wraps, so the world repeats seamlessly in every direction and
//! there is always land ahead.
//!
//! The home valley, after New Zealand's high country: a main range to the
//! west with snow on its peaks, a lower range to the east, between them a
//! broad tussock valley with a braided river, a turquoise lake and the
//! club's airfield.

use std::f64::consts::TAU;

use crate::math::Vec3;

/// Samples a side.
pub const N: usize = 2048;
/// Metres between samples.
pub const CELL: f64 = 12.0;
/// Metres a side before the world repeats.
pub const SIZE: f64 = N as f64 * CELL;
/// Lake level.
pub const WATER: f64 = 430.0;
/// Where snow starts on gentle slopes.
pub const SNOW: f64 = 1950.0;
/// The airfield's middle (as fractions of the tile) and its height.
pub const AIRFIELD: (f64, f64) = (0.555, 0.47);
pub const AIRFIELD_H: f64 = 490.0;
/// The clubhouse from the airfield's middle, and the clearing in the woods
/// round it, from none standing to all, in metres.
pub const CLUB: (f64, f64) = (96.0, -90.0);
const CLEARING: (f64, f64) = (110.0, 210.0);
/// Half the strip's width and length, in metres.
pub const STRIP: (f64, f64) = (45.0, 520.0);
/// The lake: middle and radius as fractions of the tile.
const LAKE: (f64, f64, f64) = (0.50, 0.37, 0.042);

/// The wingsuit gorge: a canyon down the main range's east face, from its
/// head at GORGE.0 (x, metres) on a line about GORGE.1 (z), its floor
/// falling at a little steeper than a wingsuit's glide for GORGE_LEN metres.
pub const GORGE: (f64, f64) = (8150.0, 6900.0);
pub const GORGE_H: f64 = 2450.0;
pub const GORGE_FALL: f64 = 1.0 / 3.1;
pub const GORGE_LEN: f64 = 3300.0;

/// The gorge's middle line at x: it winds.
pub fn gorge_z(x: f64) -> f64 {
    let s = x - GORGE.0;
    GORGE.1 + 260.0 * (s / 700.0).sin() + 110.0 * (s / 310.0 + 1.0).sin()
}

/// The gorge floor's height at x.
pub fn gorge_floor(x: f64) -> f64 {
    GORGE_H - (x - GORGE.0) * GORGE_FALL
}

/// The gorge at (x, z): a spur off the range with a slot canyon down its
/// spine. Gives the ground's new height from the old one: inside the rims
/// the canyon's floor and walls, outside them the spur's flanks falling
/// away to the old ground.
fn gorge(x: f64, z: f64, h: f64) -> f64 {
    let s = x - GORGE.0;
    if !(-700.0..GORGE_LEN).contains(&s) {
        return h;
    }
    let d = (z - gorge_z(x)).abs() * 0.92;
    if d > 1500.0 {
        return h;
    }
    let half = 40.0 + 18.0 * (s / 450.0).sin() + smooth(2200.0, GORGE_LEN, s) * 90.0;
    let wall = 120.0 + 40.0 * (s / 830.0 + 2.0).sin() + smooth(2000.0, GORGE_LEN, s) * 150.0;
    let rim = half + wall;
    // (the summit above the head is flat-topped, the walls rise past it)
    let top = (320.0 + 80.0 * (s / 1100.0).sin()) * smooth(-160.0, 0.0, s);
    // past the canyon the whole spur falls away to the valley
    // and above its head, a summit: the floor climbs a steep headwall
    let floor = if s < 0.0 { GORGE_H + (-s * 3.0).min(260.0) } else { gorge_floor(x) - 900.0 * smooth(GORGE_LEN - 1100.0, GORGE_LEN, s) };
    // a little rubble on the floor, ledges on the walls, and the flanks
    // as rough as the range they come off
    let rough = 6.0 * vnoise(x / 40.0, z / 40.0, 1 << 20, 97) + 30.0 * vnoise(x / 150.0, z / 90.0, 1 << 20, 98);
    let flank = 160.0 * (ridged(x / SIZE, z / SIZE, 40, 5, 99) - 0.3) + 70.0 * (vnoise(x / 260.0, z / 200.0, 1 << 20, 96) - 0.5);
    let target = if d < half {
        floor + rough * 0.3
    } else if d < rim {
        floor + top * ((d - half) / wall).powf(1.5) + rough * smooth(half, rim, d)
    } else {
        floor + top + rough + flank * smooth(rim, rim + 200.0, d) - (top + 900.0) * smooth(rim, rim + 1100.0, d).powf(1.2)
    };
    // above the head only cut; at the foot it opens out to the valley
    let open = smooth(GORGE_LEN, GORGE_LEN - 300.0, s) * smooth(-700.0, -450.0, s);
    let new = if d < rim { target } else { h.max(target) };
    h + (new - h) * open
}

/// Blocks of samples whose highest point lets a ray skip them.
const B: usize = 32;
const NB: usize = N / B;
const BS: f64 = B as f64 * CELL;

pub struct Terrain {
    h: Vec<f32>,
    bmax: Vec<f32>,
    pub max_h: f64,
}

pub fn hash(x: i64, y: i64, seed: u64) -> f64 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ seed.wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 32;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Value noise, 0 to 1, on a lattice that wraps every `period` cells.
pub fn vnoise(u: f64, v: f64, period: i64, seed: u64) -> f64 {
    let (x0, y0) = (u.floor(), v.floor());
    let (fx, fy) = (u - x0, v - y0);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let xi = (x0 as i64).rem_euclid(period);
    let yi = (y0 as i64).rem_euclid(period);
    let (xj, yj) = ((xi + 1) % period, (yi + 1) % period);
    let a = hash(xi, yi, seed);
    let b = hash(xj, yi, seed);
    let c = hash(xi, yj, seed);
    let d = hash(xj, yj, seed);
    let top = a + (b - a) * sx;
    let bot = c + (d - c) * sx;
    top + (bot - top) * sy
}

/// Value noise for what is drawn (the ground's colours, the clouds'
/// edges), 0 to 1: a hash the graphics card can do too, so `march.wgsl`
/// draws the same.
pub fn draw_noise(u: f64, v: f64, seed: u32) -> f64 {
    let hash = |x: i32, y: i32| {
        let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2c1b_3c6d);
        h ^= h >> 12;
        h = h.wrapping_mul(0x297a_2d39);
        h ^= h >> 15;
        h as f64 / 4_294_967_296.0
    };
    let (x0, y0) = (u.floor(), v.floor());
    let (fx, fy) = (u - x0, v - y0);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (x, y) = (x0 as i32, y0 as i32);
    let top = hash(x, y) + (hash(x + 1, y) - hash(x, y)) * sx;
    let bot = hash(x, y + 1) + (hash(x + 1, y + 1) - hash(x, y + 1)) * sx;
    top + (bot - top) * sy
}

/// How much forest stands at a point: beech on the lower slopes.
pub fn forest(x: f64, y: f64, z: f64, slope: f64) -> f64 {
    let n1 = draw_noise(x / 53.0, z / 53.0, 101);
    let n3 = draw_noise(x / 430.0, z / 430.0, 103);
    let from_club = (pdist(x / SIZE, AIRFIELD.0 + CLUB.0 / SIZE).powi(2) + pdist(z / SIZE, AIRFIELD.1 + CLUB.1 / SIZE).powi(2)).sqrt() * SIZE;
    smooth(0.47, 0.55, n3 * 0.7 + n1 * 0.3) * smooth(1280.0, 1120.0, y) * smooth(WATER + 20.0, WATER + 70.0, y) * smooth(0.5, 0.68, slope) * smooth(0.995, 0.96, slope) * smooth(CLEARING.0, CLEARING.1, from_club)
}

/// Fractal noise over the tile (u, v in 0..1), 0 to 1.
fn fbm(u: f64, v: f64, p0: i64, octaves: u32, seed: u64) -> f64 {
    let (mut sum, mut amp, mut norm, mut p) = (0.0, 0.5, 0.0, p0);
    for i in 0..octaves {
        sum += amp * vnoise(u * p as f64, v * p as f64, p, seed + i as u64);
        norm += amp;
        amp *= 0.5;
        p *= 2;
    }
    sum / norm
}

/// Ridged fractal noise: sharp crests, each octave weighted by the last.
fn ridged(u: f64, v: f64, p0: i64, octaves: u32, seed: u64) -> f64 {
    let (mut sum, mut amp, mut norm, mut w, mut p) = (0.0, 0.5, 0.0, 1.0, p0);
    for i in 0..octaves {
        let n = vnoise(u * p as f64, v * p as f64, p, seed + i as u64);
        let r = 1.0 - (2.0 * n - 1.0).abs();
        let r = r * r * w;
        sum += r * amp;
        norm += amp;
        w = (r * 2.2).clamp(0.0, 1.0);
        amp *= 0.5;
        p *= 2;
    }
    sum / norm
}

pub fn smooth(e0: f64, e1: f64, x: f64) -> f64 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Distance between two fractions of the tile, the short way round.
fn pdist(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(1.0);
    d.min(1.0 - d)
}

/// The main range's crest line, as a fraction of the tile across.
pub fn range_line(v: f64) -> f64 {
    0.30 + 0.05 * (TAU * v).sin() + 0.025 * (TAU * 2.0 * v + 1.0).sin()
}

/// The braided river's line down the valley.
pub fn river_line(v: f64) -> f64 {
    0.525 + 0.018 * (TAU * 3.0 * v + 0.7).sin() + 0.008 * (TAU * 7.0 * v).sin()
}

/// Is (u, v) on the airfield strip, with a margin in metres?
pub fn on_strip(x: f64, z: f64, margin: f64) -> bool {
    let dx = pdist(x / SIZE, AIRFIELD.0) * SIZE;
    let dz = pdist(z / SIZE, AIRFIELD.1) * SIZE;
    dx < STRIP.0 + margin && dz < STRIP.1 + margin
}

fn shape(u: f64, v: f64) -> f64 {
    // a little warp, so the ranges do not run on rails
    let wu = u + 0.012 * (fbm(u, v, 4, 3, 71) - 0.5);
    let wv = v + 0.012 * (fbm(u, v, 4, 3, 73) - 0.5);
    let range = (-(pdist(wu, range_line(wv)) / 0.10).powi(2)).exp();
    let line2 = 0.77 + 0.035 * (TAU * 2.0 * wv + 2.0).sin();
    let range2 = (-(pdist(wu, line2) / 0.06).powi(2)).exp();
    let r = ridged(wu, wv, 6, 8, 11);
    let r2 = ridged(wu, wv, 10, 7, 23);
    let hills = fbm(wu, wv, 6, 6, 37);
    let low = (1.0 - range) * (1.0 - range2);
    let mut h = 485.0 + 50.0 * (hills - 0.5) + range * (200.0 + 2900.0 * r * r) + range2 * (100.0 + 1500.0 * r2 * r2) + low * 900.0 * fbm(wu, wv, 5, 6, 41).powi(4);
    // the wingsuit gorge
    h = gorge(u * SIZE, v * SIZE, h);
    // and its other two jumps
    h = crate::lines::raise(u * SIZE, v * SIZE, h);
    // the valley floor between the ranges stays broad and flat
    let floor = smooth(0.06, 0.0, pdist(u, 0.53) - 0.05);
    h = h * (1.0 - 0.7 * floor) + (480.0 + 25.0 * (hills - 0.5)) * 0.7 * floor;
    // the lake
    let (lu, lv, lr) = LAKE;
    let wob = 1.0 + 0.4 * (fbm(u, v, 16, 3, 53) - 0.5);
    let d = (pdist(u, lu).powi(2) + (pdist(v, lv) * 0.55).powi(2)).sqrt() / (lr * wob);
    if d < 1.5 {
        let t = smooth(1.5, 0.55, d);
        h = h * (1.0 - t) + (WATER - 70.0) * t;
    }
    // the airfield, flattened with a gentle apron
    let dx = pdist(u, AIRFIELD.0) * SIZE / (STRIP.0 + 60.0);
    let dz = pdist(v, AIRFIELD.1) * SIZE / (STRIP.1 + 60.0);
    let e = dx.max(dz);
    if e < 2.5 {
        let t = smooth(2.5, 1.0, e);
        h = h * (1.0 - t) + AIRFIELD_H * t;
    }
    h
}

impl Terrain {
    pub fn generate() -> Terrain {
        let mut h = vec![0f32; N * N];
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        let rows = N.div_ceil(threads);
        std::thread::scope(|s| {
            for (ci, chunk) in h.chunks_mut(rows * N).enumerate() {
                s.spawn(move || {
                    for (r, row) in chunk.chunks_mut(N).enumerate() {
                        let z = ci * rows + r;
                        let v = z as f64 / N as f64;
                        for (x, cell) in row.iter_mut().enumerate() {
                            *cell = shape(x as f64 / N as f64, v) as f32;
                        }
                    }
                });
            }
        });
        let mut bmax = vec![f32::MIN; NB * NB];
        for bz in 0..NB {
            for bx in 0..NB {
                let mut m = f32::MIN;
                // one sample past each edge: bilinear reaches into it
                for z in bz * B..=(bz + 1) * B {
                    for x in bx * B..=(bx + 1) * B {
                        m = m.max(h[(z % N) * N + x % N]);
                    }
                }
                bmax[bz * NB + bx] = m;
            }
        }
        let max_h = h.iter().cloned().fold(f32::MIN, f32::max) as f64;
        Terrain { h, bmax, max_h }
    }

    /// The heights and the blocks' highest points, for the graphics card.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub fn samples(&self) -> (&[f32], &[f32]) {
        (&self.h, &self.bmax)
    }

    /// Where forest stands and where the rock is bare, two bytes a sample,
    /// for the graphics card. As `Scene::material` has them.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub fn cover(&self) -> Vec<u8> {
        let mut out = vec![0u8; N * N * 2];
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        let rows = N.div_ceil(threads);
        std::thread::scope(|s| {
            for (ci, chunk) in out.chunks_mut(rows * N * 2).enumerate() {
                s.spawn(move || {
                    for (i, c) in chunk.chunks_mut(2).enumerate() {
                        let (ix, iz) = (i % N, ci * rows + i / N);
                        let (x, z) = (ix as f64 * CELL, iz as f64 * CELL);
                        let at = |dx: usize, dz: usize| self.h[((iz + dz) % N) * N + (ix + dx) % N] as f64;
                        let y = at(0, 0);
                        let (gx, gz) = ((at(1, 0) - at(N - 1, 0)) / (2.0 * CELL), (at(0, 1) - at(0, N - 1)) / (2.0 * CELL));
                        let slope = 1.0 / (1.0 + gx * gx + gz * gz).sqrt();
                        c[0] = (forest(x, y, z, slope) * 255.0) as u8;
                        c[1] = (smooth(0.86, 0.6, slope) * 255.0) as u8;
                    }
                });
            }
        });
        out
    }

    #[inline]
    pub fn height(&self, x: f64, z: f64) -> f64 {
        let gx = x.rem_euclid(SIZE) / CELL;
        let gz = z.rem_euclid(SIZE) / CELL;
        let (ix, iz) = (gx as usize % N, gz as usize % N);
        let (fx, fz) = (gx - gx.floor(), gz - gz.floor());
        let (jx, jz) = ((ix + 1) % N, (iz + 1) % N);
        let a = self.h[iz * N + ix] as f64;
        let b = self.h[iz * N + jx] as f64;
        let c = self.h[jz * N + ix] as f64;
        let d = self.h[jz * N + jx] as f64;
        let top = a + (b - a) * fx;
        let bot = c + (d - c) * fx;
        top + (bot - top) * fz
    }

    /// Height gradient (rise per metre, east and north).
    pub fn gradient(&self, x: f64, z: f64) -> (f64, f64) {
        let e = CELL;
        ((self.height(x + e, z) - self.height(x - e, z)) / (2.0 * e), (self.height(x, z + e) - self.height(x, z - e)) / (2.0 * e))
    }

    pub fn normal(&self, x: f64, z: f64) -> Vec3 {
        let (gx, gz) = self.gradient(x, z);
        Vec3::new(-gx, 1.0, -gz).normalize()
    }

    #[inline]
    fn block_max(&self, x: f64, z: f64) -> f64 {
        let bx = (x.rem_euclid(SIZE) / BS) as usize % NB;
        let bz = (z.rem_euclid(SIZE) / BS) as usize % NB;
        self.bmax[bz * NB + bx] as f64
    }

    /// Distance along d to the edge of the block p is in.
    #[inline]
    fn block_exit(p: Vec3, d: Vec3) -> f64 {
        let ex = if d.x > 1e-9 {
            ((p.x / BS).floor() + 1.0) * BS - p.x
        } else if d.x < -1e-9 {
            p.x - (p.x / BS).floor() * BS
        } else {
            f64::INFINITY
        };
        let ez = if d.z > 1e-9 {
            ((p.z / BS).floor() + 1.0) * BS - p.z
        } else if d.z < -1e-9 {
            p.z - (p.z / BS).floor() * BS
        } else {
            f64::INFINITY
        };
        let tx = if ex.is_finite() { ex / d.x.abs() } else { f64::INFINITY };
        let tz = if ez.is_finite() { ez / d.z.abs() } else { f64::INFINITY };
        tx.min(tz) + 0.05
    }

    /// Distance along the ray to the ground, if it meets it before tmax.
    /// Steps by how high the ray is above the ground, skipping whole
    /// blocks it passes above, then narrows the hit down by halving.
    pub fn march(&self, o: Vec3, d: Vec3, tmax: f64, pix: f64) -> Option<f64> {
        let mut t = 0.3;
        let mut prev = t;
        while t < tmax {
            let p = o + d * t;
            if p.y > self.max_h && d.y >= 0.0 {
                return None;
            }
            let bh = self.block_max(p.x, p.z);
            if p.y > bh + 0.5 {
                let mut s = Self::block_exit(p, d);
                if d.y < 0.0 {
                    s = s.min((p.y - bh) / -d.y);
                }
                prev = t;
                t += s.max(0.3);
                continue;
            }
            let dh = p.y - self.height(p.x, p.z);
            if dh < 0.0 {
                let (mut a, mut b) = (prev, t);
                for _ in 0..7 {
                    let m = 0.5 * (a + b);
                    let q = o + d * m;
                    if q.y < self.height(q.x, q.z) {
                        b = m;
                    } else {
                        a = m;
                    }
                }
                return Some(0.5 * (a + b));
            }
            prev = t;
            t += (dh * 0.45).max(t * pix * 0.7).max(0.25);
        }
        None
    }

    /// How much of the sun reaches p: 0 in shadow, 1 in full sun, soft
    /// at the edges.
    pub fn sunlight(&self, p: Vec3, sun: Vec3) -> f64 {
        let mut res: f64 = 1.0;
        let mut t = 2.0;
        for _ in 0..40 {
            let q = p + sun * t;
            if q.y > self.max_h {
                break;
            }
            let dh = q.y - self.height(q.x, q.z);
            if dh < 0.0 {
                return 0.0;
            }
            res = res.min(10.0 * dh / t);
            t += (dh * 0.6).max(t * 0.08).max(2.0);
            if t > 9000.0 {
                break;
            }
        }
        smooth(0.0, 1.0, res)
    }
}
