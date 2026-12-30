//! The view. Every pixel marches a ray over the heightfield on every core;
//! the ground is lit by the sun with soft shadows and the clouds' shadows,
//! the lake reflects the mountains, haze thickens with distance, and the
//! cumulus sit at the cloud base. Rings and the glider are drawn into the
//! picture against its depth, then it is tone mapped and turned into
//! characters (`blit`). As in Calm and ASCII City: one sample a pixel at a
//! resolution that keeps up while moving, and when paused the full
//! resolution with jittered samples added in.

use std::sync::Mutex;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::air::{wrap_delta, Air, CloudMap, CLOUD_BASE};
use crate::blit::{self, Blitter};
use crate::camera::Camera;
use crate::course::Course;
use crate::club::Room;
use crate::field::{self, Field};
use crate::glider::{Craft, Glider, Kind};
use crate::gpu::Gpu;
use crate::math::Vec3;
use crate::mesh::{self, Canvas, Mat, Mesh, Shadow, Spot};
use crate::terrain::{self, draw_noise, smooth, Terrain, SIZE, SNOW, WATER};

pub type Rgb = [f32; 3];

/// How much taller a terminal cell is than wide.
pub const CELL_ASPECT: f64 = 2.0;
const MAX_SAMPLES: u32 = 8;
const TARGET_MS: f64 = 28.0;
/// The same on the graphics card: a frame at 60 a second, with room for
/// the terminal.
const TARGET_GPU_MS: f64 = 12.0;
const FAR: f64 = 34000.0;

const SUN: Vec3 = Vec3::new(2.05, 1.95, 1.75);
const ZENITH: Vec3 = Vec3::new(0.07, 0.19, 0.58);
const HORIZON: Vec3 = Vec3::new(0.52, 0.66, 0.88);

fn mix(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    a + (b - a) * t
}
fn mul(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x * b.x, a.y * b.y, a.z * b.z)
}
fn rgb(c: Vec3) -> Rgb {
    [c.x as f32, c.y as f32, c.z as f32]
}

pub struct Scene<'a> {
    pub terrain: &'a Terrain,
    pub clouds: CloudMap,
    pub sun: Vec3,
    pub time: f64,
    /// How far the wind has carried the clouds.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub drift: (f64, f64),
}

impl<'a> Scene<'a> {
    pub fn new(terrain: &'a Terrain, air: &Air, sun: Vec3, time: f64) -> Scene<'a> {
        Scene { terrain, clouds: CloudMap::new(air, time), sun, time, drift: (air.wind.x * time * 0.3, air.wind.z * time * 0.3) }
    }

    fn sky(&self, d: Vec3) -> Vec3 {
        let k = (1.0 - d.y.max(0.0)).powi(5);
        let mut c = mix(ZENITH, HORIZON, k);
        let s = d.dot(self.sun).max(0.0);
        c = c + Vec3::new(1.0, 0.85, 0.6) * (0.5 * s.powi(24) + 0.25 * s.powi(4) * k);
        if s > 0.99955 {
            c = c + Vec3::new(30.0, 27.0, 20.0);
        }
        c
    }

    fn haze(&self, d: Vec3) -> Vec3 {
        let s = d.dot(self.sun).max(0.0);
        HORIZON * 1.05 + Vec3::new(0.9, 0.7, 0.45) * (0.35 * s.powi(6))
    }

    fn fog(&self, c: Vec3, o: Vec3, d: Vec3, t: f64, py: f64) -> Vec3 {
        let avg = 0.5 * (o.y + py);
        let dens = 0.000052 * (-(avg - 400.0) / 2400.0).exp();
        let f = 1.0 - (-t * dens).exp();
        mix(c, self.haze(d), f)
    }

    fn material(&self, p: Vec3, n: Vec3) -> Vec3 {
        let (x, z) = (p.x, p.z);
        let n1 = draw_noise(x / 53.0, z / 53.0, 101);
        let n2 = draw_noise(x / 11.0, z / 11.0, 102);
        let n3 = draw_noise(x / 430.0, z / 430.0, 103);
        let slope = n.y;
        // tussock, gold to brown
        let mut c = mix(Vec3::new(0.34, 0.25, 0.11), Vec3::new(0.52, 0.41, 0.19), n1) * (0.85 + 0.3 * n2);
        // greener pasture low down, round the lake and river
        let g = smooth(600.0, 505.0, p.y) * smooth(0.42, 0.62, n3);
        c = mix(c, Vec3::new(0.13, 0.24, 0.06) * (0.85 + 0.3 * n2), g);
        // beech forest on the lower slopes
        let forest = terrain::forest(x, p.y, z, slope);
        c = mix(c, Vec3::new(0.035, 0.085, 0.03) * (0.7 + 0.6 * n2), forest);
        // rock where it is steep or high
        let rock = (smooth(0.8, 0.6, slope + 0.12 * (n1 - 0.5)) + smooth(1800.0, 2400.0, p.y) * smooth(0.92, 0.75, slope)).min(1.0);
        c = mix(c, Vec3::new(0.22, 0.21, 0.205) * (0.7 + 0.6 * n2), rock);
        // snow on the gentler slopes up high
        let line = SNOW + 280.0 * (n1 - 0.5) - 200.0 * (n3 - 0.5);
        let snow = smooth(line, line + 90.0, p.y) * smooth(0.5, 0.66, slope);
        c = mix(c, Vec3::new(0.86, 0.88, 0.93), snow);
        // the braided river: a gravel bed with channels
        if p.y < 540.0 {
            let rx = terrain::river_line(z / SIZE) * SIZE;
            let dx = wrap_delta(rx, x).abs();
            if dx < 230.0 {
                let bed = smooth(230.0, 150.0, dx) * smooth(540.0, 500.0, p.y);
                c = mix(c, Vec3::new(0.27, 0.27, 0.255) * (0.85 + 0.3 * n2), bed);
                let wob = draw_noise(x / 120.0, z / 380.0, 104) * 9.0;
                let ch = ((dx / 22.0 + wob).sin() * (z / 260.0 + wob * 0.5).cos()).abs();
                if ch > 0.86 && dx < 170.0 {
                    c = mix(c, Vec3::new(0.06, 0.30, 0.32), bed);
                }
            }
        }
        if terrain::on_strip(x, z, 0.0) {
            let stripe = if ((z / 30.0).floor() as i64).rem_euclid(2) == 0 { 1.0 } else { 1.18 };
            c = Vec3::new(0.15, 0.29, 0.07) * stripe;
        }
        c
    }

    fn cloud_shadow(&self, p: Vec3) -> f64 {
        if self.sun.y <= 0.05 {
            return 1.0;
        }
        let q = p + self.sun * ((CLOUD_BASE - p.y) / self.sun.y);
        1.0 - 0.55 * self.clouds.cover(q.x, q.z)
    }

    fn ground(&self, p: Vec3, d: Vec3) -> Vec3 {
        let n = self.terrain.normal(p.x, p.z);
        let alb = self.material(p, n);
        let lit = n.dot(self.sun).max(0.0);
        let sun = if lit > 0.0 { lit * self.terrain.sunlight(p + n * 0.6, self.sun) * self.cloud_shadow(p) } else { 0.0 };
        let sky = 0.55 + 0.45 * n.y;
        let _ = d;
        mul(alb, SUN * sun + mix(HORIZON, ZENITH, 0.5) * (sky * 0.62))
    }

    fn water(&self, p: Vec3, d: Vec3, pix: f64, depth: u32) -> Vec3 {
        // ripples
        let e = 0.04 * smooth(0.02, 0.0, pix * 10.0);
        let nx = (draw_noise(p.x / 7.0, p.z / 9.0, 201) - 0.5) * e;
        let nz = (draw_noise(p.x / 9.0 + 50.0, p.z / 7.0, 202) - 0.5) * e;
        let n = Vec3::new(nx, 1.0, nz).normalize();
        let r = d - n * (2.0 * d.dot(n));
        let cos = (-d.dot(n)).clamp(0.0, 1.0);
        let fres = 0.02 + 0.98 * (1.0 - cos).powi(5);
        let refl = if depth == 0 {
            match self.terrain.march(p + Vec3::new(0.0, 0.5, 0.0), r, 9000.0, pix * 2.0) {
                Some(t) => {
                    let q = p + r * t;
                    self.fog(self.ground(q, r), p, r, t, q.y)
                }
                None => self.sky(r),
            }
        } else {
            self.sky(r)
        };
        let shade = self.terrain.sunlight(p, self.sun) * self.cloud_shadow(p);
        let body = Vec3::new(0.02, 0.17, 0.19) * (0.4 + 0.9 * shade);
        mix(body, refl, fres.max(0.12))
    }

    /// Colour and distance of what a ray sees.
    pub fn shade(&self, o: Vec3, d: Vec3, pix: f64) -> (Vec3, f64) {
        let tw = if d.y < 0.0 && o.y > WATER { (o.y - WATER) / -d.y } else { f64::INFINITY };
        let hit = self.terrain.march(o, d, tw.min(FAR), pix);
        let (mut c, t, py) = match hit {
            Some(t) => {
                let p = o + d * t;
                (self.ground(p, d), t, p.y)
            }
            None if tw < FAR => {
                let p = o + d * tw;
                (self.water(p, d, pix, 0), tw, WATER)
            }
            None => (self.sky(d), f64::INFINITY, 0.0),
        };
        if t.is_finite() {
            c = self.fog(c, o, d, t, py);
        }
        // cumulus at the cloud base, in front of whatever is behind
        if o.y < CLOUD_BASE && d.y > 0.0 {
            let tc = (CLOUD_BASE - o.y) / d.y;
            if tc < t && tc < 60000.0 {
                let q = o + d * tc;
                let a = self.clouds.cover(q.x, q.z);
                if a > 0.0 {
                    let edge = 1.0 - a;
                    let cc = mix(Vec3::new(0.78, 0.8, 0.86), Vec3::new(1.5, 1.48, 1.42), edge * 0.8 + 0.15);
                    let cc = self.fog(cc, o, d, tc * 0.8, CLOUD_BASE);
                    let fade = (-tc / 45000.0).exp();
                    c = mix(c, cc, a * fade);
                    if t.is_infinite() && a > 0.5 {
                        return (c, tc);
                    }
                }
            }
        }
        (c, t)
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Key {
    cam: [u64; 9],
    pw: usize,
    ph: usize,
    blitter: Blitter,
    tick: i64,
}

pub struct Renderer {
    pub blitter: Blitter,
    accum: Vec<Rgb>,
    depth: Vec<f32>,
    samples: u32,
    key: Option<Key>,
    div: usize,
    acc_div: usize,
    pub last_ms: f64,
    threads: usize,
    /// The graphics card, when it does the marching.
    gpu: Option<Gpu>,
    /// Samples a pixel while moving, on the card: more when it has time.
    spp: u32,
}

pub struct Overlay<'a> {
    pub course: Option<&'a Course>,
    pub glider: Option<&'a Glider>,
    /// The best run's craft, seen through.
    pub ghost: Option<&'a Glider>,
    /// The airfield, with the windsock in this wind.
    pub field: Option<(&'a Field, Vec3)>,
    pub room: Option<Inside<'a>>,
}

/// The clubhouse round the camera.
pub struct Inside<'a> {
    pub room: &'a Room,
    pub mesh: &'a Mesh,
    pub shadow: &'a Shadow,
    /// The camera in the club's space.
    pub cam: Camera,
}

impl Renderer {
    pub fn new(blitter: Blitter) -> Self {
        Renderer { blitter, accum: Vec::new(), depth: Vec::new(), samples: 0, key: None, div: 2, acc_div: 1, last_ms: 0.0, threads: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4), gpu: None, spp: 1 }
    }

    /// March on the graphics card from now on, if there is one.
    pub fn use_gpu(&mut self, terrain: &Terrain) {
        let t0 = std::time::Instant::now();
        match Gpu::new(terrain) {
            Ok(g) => {
                log::info!("drawing on {}, ready in {:.0} ms", g.name(), t0.elapsed().as_secs_f64() * 1000.0);
                self.gpu = Some(g);
                self.div = 1;
                self.key = None;
            }
            Err(e) => log::info!("drawing on the processor: {e}"),
        }
    }

    pub fn device(&self) -> &str {
        self.gpu.as_ref().map_or("the processor", |g| g.name())
    }

    /// Samples a pixel, and pixels a side to a drawn one, while moving.
    pub fn detail(&self) -> (u32, usize) {
        (self.spp, self.div)
    }

    /// Forget the picture (a new flight), but not the graphics card.
    pub fn reset(&mut self) {
        self.key = None;
        self.samples = 0;
    }

    /// `count` samples a pixel from the `first`, averaged, with the depth of
    /// the first: on the card, or on the processor if there is none or it
    /// fails.
    fn trace(&mut self, scene: &Scene, cam: &Camera, w: usize, h: usize, first: u32, count: u32) -> (Vec<Rgb>, Vec<f32>) {
        if let Some(g) = &mut self.gpu {
            match g.pass(scene, cam, (w, h), first, count) {
                Ok(r) => return r,
                Err(e) => {
                    log::warn!("the graphics card failed, the processor takes over: {e}");
                    self.gpu = None;
                    self.spp = 1;
                    self.div = 2;
                }
            }
        }
        let k = first as f64;
        let jitter = ((0.5 + 0.754_877_666_2 * k).fract() - 0.5, (0.5 + 0.569_840_291_0 * k).fract() - 0.5);
        self.pass(scene, cam, w, h, Some(jitter))
    }

    pub fn settling(&self) -> bool {
        self.samples < MAX_SAMPLES || self.acc_div != 1
    }

    pub fn draw(&mut self, buf: &mut Buffer, area: Rect, scene: &Scene, camera: &Camera, ov: &Overlay) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let start = std::time::Instant::now();
        let (bw, bh) = self.blitter.geometry();
        let pw = area.width as usize * bw;
        let ph = area.height as usize * bh;
        let mut cam = *camera;
        cam.aspect = area.width as f64 / (area.height as f64 * CELL_ASPECT);
        let b = |v: Vec3| [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()];
        let (p, f, u) = (b(cam.pos), b(cam.fwd), b(cam.up));
        let key = Key { cam: [p[0], p[1], p[2], f[0], f[1], f[2], u[0], u[1], u[2]], pw, ph, blitter: self.blitter, tick: (scene.time / 3.0).floor() as i64 };
        let moved = self.key != Some(key);
        let same_size = self.key.is_some_and(|k| k.pw == pw && k.ph == ph && k.blitter == key.blitter);
        self.key = Some(key);

        let mut land_ms = 0.0;
        if moved {
            if !same_size {
                self.div = if self.gpu.is_some() { 1 } else { 2 };
                self.spp = 1;
            }
            let div = self.div;
            let (rw, rh) = (pw.div_ceil(div), ph.div_ceil(div));
            let (img, depth) = self.trace(scene, &cam, rw, rh, 0, self.spp);
            land_ms = start.elapsed().as_secs_f64() * 1000.0;
            self.accum = vec![[0.0; 3]; pw * ph];
            self.depth = vec![f32::INFINITY; pw * ph];
            for y in 0..ph {
                for x in 0..pw {
                    let s = (y / div) * rw + x / div;
                    self.accum[y * pw + x] = img[s];
                    self.depth[y * pw + x] = depth[s];
                }
            }
            // (its samples count as one: a still view builds up its own)
            self.samples = 1;
            self.acc_div = div;
        } else if self.acc_div != 1 {
            let (img, depth) = self.trace(scene, &cam, pw, ph, 0, 1);
            self.accum = img;
            self.depth = depth;
            self.samples = 1;
            self.acc_div = 1;
        } else if self.samples < MAX_SAMPLES {
            let (img, _) = self.trace(scene, &cam, pw, ph, self.samples, 1);
            for (a, c) in self.accum.iter_mut().zip(img.iter()) {
                a[0] += c[0];
                a[1] += c[1];
                a[2] += c[2];
            }
            self.samples += 1;
        }

        let inv = 1.0 / self.samples.max(1) as f32;
        let mut lin: Vec<Rgb> = self.accum.iter().map(|c| [c[0] * inv, c[1] * inv, c[2] * inv]).collect();
        let mut depth = self.depth.clone();
        overlay(&mut Canvas { img: &mut lin, depth: &mut depth, w: pw, h: ph, threads: self.threads }, scene, &cam, ov);
        let mut img = vec![[0u8; 3]; lin.len()];
        let part = lin.len().div_ceil(self.threads);
        std::thread::scope(|s| {
            for (out, c) in img.chunks_mut(part).zip(lin.chunks(part)) {
                s.spawn(move || out.iter_mut().zip(c).for_each(|(o, &c)| *o = tonemap(c, 1.0)));
            }
        });
        let sky: Option<Vec<bool>> = (self.blitter == Blitter::Ascii).then(|| depth.iter().map(|d| d.is_infinite()).collect());
        blit::blit(&img, pw, ph, self.blitter, sky.as_deref(), buf, area);

        let ms = start.elapsed().as_secs_f64() * 1000.0;
        // the land gives way when it is slow, not when what stands on it is
        if moved {
            if self.gpu.is_some() {
                // the whole resolution first, then samples to smooth it
                if land_ms > TARGET_GPU_MS && self.spp > 1 {
                    self.spp /= 2;
                } else if land_ms > TARGET_MS && self.div < 4 {
                    self.div += 1;
                } else if land_ms < TARGET_GPU_MS * 0.4 {
                    if self.div > 1 {
                        self.div -= 1;
                    } else if self.spp < 8 {
                        self.spp *= 2;
                    }
                }
            } else if ms > TARGET_MS && self.div < 4 {
                self.div += 1;
            } else if ms < TARGET_MS * 0.4 && self.div > 1 {
                self.div -= 1;
            }
        }
        self.last_ms = ms;
    }

    /// A full picture at w x h pixels with the overlays, for screenshots.
    pub fn picture(&mut self, scene: &Scene, camera: &Camera, ov: &Overlay, w: usize, h: usize) -> Vec<[u8; 3]> {
        let mut cam = *camera;
        cam.aspect = w as f64 / h as f64;
        let (mut lin, mut depth) = self.trace(scene, &cam, w, h, 0, MAX_SAMPLES);
        overlay(&mut Canvas { img: &mut lin, depth: &mut depth, w, h, threads: self.threads }, scene, &cam, ov);
        lin.iter().map(|&c| tonemap(c, 1.0)).collect()
    }

    fn pass(&self, scene: &Scene, cam: &Camera, w: usize, h: usize, jitter: Option<(f64, f64)>) -> (Vec<Rgb>, Vec<f32>) {
        let mut img = vec![[0f32; 3]; w * h];
        let mut depth = vec![f32::INFINITY; w * h];
        let rows = 2;
        let jobs: Vec<(usize, &mut [Rgb], &mut [f32])> = img.chunks_mut(w * rows).zip(depth.chunks_mut(w * rows)).enumerate().map(|(i, (a, b))| (i * rows, a, b)).collect();
        let queue = Mutex::new(jobs);
        let (jx, jy) = jitter.unwrap_or((0.0, 0.0));
        let pix = 2.0 * cam.tan_y / h as f64;
        std::thread::scope(|s| {
            for _ in 0..self.threads {
                s.spawn(|| loop {
                    let job = queue.lock().unwrap().pop();
                    let Some((y0, cols, deps)) = job else { break };
                    let n = cols.len() / w;
                    for r in 0..n {
                        let y = y0 + r;
                        let ny = 1.0 - ((y as f64 + 0.5 + jy) / h as f64) * 2.0;
                        for x in 0..w {
                            let nx = ((x as f64 + 0.5 + jx) / w as f64) * 2.0 - 1.0;
                            let d = cam.ray_dir(nx, ny);
                            let (c, t) = scene.shade(cam.pos, d, pix);
                            cols[r * w + x] = rgb(c);
                            deps[r * w + x] = (t * d.dot(cam.fwd)) as f32;
                        }
                    }
                });
            }
        });
        (img, depth)
    }
}

/// Narkowicz's ACES curve and the sRGB transfer, to 8 bits.
pub fn tonemap(c: Rgb, exposure: f32) -> [u8; 3] {
    let f = |x: f32| {
        let x = x * exposure;
        let y = ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0);
        let s = if y <= 0.003_130_8 { y * 12.92 } else { 1.055 * y.powf(1.0 / 2.4) - 0.055 };
        (s * 255.0 + 0.5) as u8
    };
    [f(c[0]), f(c[1]), f(c[2])]
}

fn to_px(nx: f64, ny: f64, pw: usize, ph: usize) -> (f64, f64) {
    ((nx + 1.0) * 0.5 * pw as f64, (1.0 - ny) * 0.5 * ph as f64)
}

/// The camera-relative position of a world point, the short way round.
fn rel(cam: &Camera, p: Vec3) -> Vec3 {
    Vec3::new(wrap_delta(cam.pos.x, p.x), p.y - cam.pos.y, wrap_delta(cam.pos.z, p.z))
}

fn disc(img: &mut [Rgb], depth: &[f32], pw: usize, ph: usize, cx: f64, cy: f64, r: f64, z: f64, col: Rgb) {
    let r = r.max(0.6);
    let (x0, x1) = ((cx - r).floor().max(0.0) as i64, (cx + r).ceil().min(pw as f64 - 1.0) as i64);
    let (y0, y1) = ((cy - r).floor().max(0.0) as i64, (cy + r).ceil().min(ph as f64 - 1.0) as i64);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
            if dx * dx + dy * dy <= r * r {
                let i = y as usize * pw + x as usize;
                if (z as f32) < depth[i] {
                    img[i] = col;
                }
            }
        }
    }
}

fn draw_rings(img: &mut [Rgb], depth: &[f32], pw: usize, ph: usize, cam: &Camera, course: &Course) {
    let focal = ph as f64 * 0.5 / cam.tan_y;
    // the next rings (gold, then white), the bonus rings not yet got
    // (blue), and once the rings are done the landing mark on the strip
    let mut list: Vec<(crate::course::Ring, Rgb, f64, f64)> = Vec::new();
    for (k, ring) in course.rings.iter().enumerate().skip(course.next).take(7) {
        let ask = course.gate(k);
        let dim = if k == course.next { 1.0 } else { 0.45 };
        let col: Rgb = match k - course.next {
            // the trick gates: violet to roll, green to flip
            _ if ask == Some(Kind::Roll) => [1.0 * dim, 0.08 * dim, 2.4 * dim],
            _ if ask == Some(Kind::Flip) => [0.03 * dim, 1.5 * dim, 0.16 * dim],
            0 => [4.0, 2.6, 0.45],
            1 => [1.3, 1.4, 1.6],
            _ => [0.75, 0.8, 0.9],
        };
        list.push((*ring, col, if k == course.next { 1.8 } else { 1.1 }, 9000.0));
        if ask.is_some() {
            // and a second ring inside, for telling them by shape
            list.push((crate::course::Ring { r: ring.r * 0.72, ..*ring }, col, 0.7, 2500.0));
        }
    }
    for (j, ring) in course.bonus.iter().enumerate() {
        if !course.bonus_got[j] {
            list.push((*ring, [0.35, 1.6, 3.6], 1.2, 2500.0));
        }
    }
    if let (true, Some(m)) = (course.done(), course.mark) {
        let n = Vec3::new(0.0, 1.0, 0.0);
        list.push((crate::course::Ring { c: m + Vec3::new(0.0, 0.6, 0.0), n, r: 12.0, leg: 0 }, [3.0, 3.0, 3.2], 1.0, 6000.0));
        list.push((crate::course::Ring { c: m + Vec3::new(0.0, 0.6, 0.0), n, r: 4.0, leg: 0 }, [3.6, 0.5, 0.3], 1.4, 6000.0));
    }
    for (ring, col, tube, far) in list {
        let c = rel(cam, ring.c);
        let dist = c.mag();
        if dist > far {
            continue;
        }
        let n = ring.n;
        let a = if n.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        let u = a.cross(n).normalize();
        let w = n.cross(u);
        let px_size = ring.r * focal / dist.max(1.0);
        let segs = (px_size * 1.6).clamp(16.0, 400.0) as usize;
        let mut prev: Option<(f64, f64, f64)> = None;
        for s in 0..=segs {
            let th = s as f64 / segs as f64 * std::f64::consts::TAU;
            let p = c + (u * th.cos() + w * th.sin()) * ring.r;
            let Some((nx, ny, z)) = cam.project_rel(p) else {
                prev = None;
                continue;
            };
            let (x, y) = to_px(nx, ny, pw, ph);
            let r = tube * focal / z;
            if let Some((px, py, pz)) = prev {
                let steps = ((x - px).abs().max((y - py).abs()) / r.max(0.7)).ceil().min(64.0) as usize;
                for i in 0..=steps {
                    let f = i as f64 / steps.max(1) as f64;
                    let zz = pz + (z - pz) * f;
                    disc(img, depth, pw, ph, px + (x - px) * f, py + (y - py) * f, tube * focal / zz, zz, col);
                }
            }
            prev = Some((x, y, z));
        }
    }
}

/// The ghost: the craft in clear blue, a little seen through, fading out close
/// by so it never hides the player's own.
fn draw_ghost(cv: &mut Canvas, scene: &Scene, cam: &Camera, g: &Glider, own: Option<&Glider>) {
    let away = own.map_or(100.0, |o| (rel(cam, o.pos) - rel(cam, g.pos)).mag());
    let k = (0.85 * ((away - 8.0) / 25.0).clamp(0.0, 1.0)) as f32;
    if k <= 0.0 {
        return;
    }
    let mut over = cv.img.to_vec();
    let mut d = cv.depth.to_vec();
    draw_craft(&mut Canvas { img: &mut over, depth: &mut d, w: cv.w, h: cv.h, threads: cv.threads }, scene, cam, g);
    let img = &mut *cv.img;
    for i in 0..img.len() {
        if d[i] < cv.depth[i] {
            let l = (over[i][0] + over[i][1] + over[i][2]) / 3.0;
            let tint = [0.05 + 0.1 * l, 0.25 + 0.25 * l, 0.9 + 0.6 * l];
            for c in 0..3 {
                img[i][c] += (tint[c] - img[i][c]) * k;
            }
        }
    }
}

/// All that is drawn over the land: shadows on it, the airfield, the rings,
/// the craft, or the clubhouse the camera stands in.
fn overlay(cv: &mut Canvas, scene: &Scene, cam: &Camera, ov: &Overlay) {
    // the room first: what its walls hide need not be lit
    if let Some(i) = &ov.room {
        let c = Camera { aspect: cam.aspect, ..i.cam };
        mesh::draw(cv, &c, c.pos, i.mesh, Some(0.28), &|s| i.room.light(s, i.shadow, c.pos));
    }
    if let Some((f, wind)) = ov.field {
        let from = field::place(cam.pos);
        if from.mag() < 7000.0 {
            if from.mag() < 1200.0 {
                // (from inside, only what lies beyond the deck: the room has its own light)
                let inside = ov.room.is_some();
                shade_ground(cv, cam, 0.72, 1300.0, &|p| {
                    let p = field::place(p);
                    if inside && p.z < 5.5 { 1.0 } else { f.shadow.sun(p, Vec3::new(0.0, 0.0, 0.0)) }
                });
            }
            let c = Camera { fwd: field::to_club(cam.fwd), right: field::to_club(cam.right), up: field::to_club(cam.up), ..*cam };
            let light = |s: &Spot| daylight(scene, s, f.sun, f.shadow.sun(s.p, s.n), field::to_world(s.p - from), cam.pos.y);
            mesh::draw(cv, &c, from, &f.yard, None, &light);
            if ov.room.is_none() {
                mesh::draw(cv, &c, from, &f.house, None, &light);
            }
            if from.mag() < 1500.0 {
                mesh::draw(cv, &c, from, &f.sock(wind, scene.time), None, &light);
            }
        }
    }
    if let Some(course) = ov.course {
        if !course.stone.t.is_empty() {
            // the stone arches, measured from the line's start
            let from = rel(cam, course.start.0) * -1.0;
            mesh::draw(cv, cam, from, &course.stone, None, &|s| daylight(scene, s, scene.sun, 1.0, s.p - from, cam.pos.y));
        }
        draw_rings(cv.img, cv.depth, cv.w, cv.h, cam, course);
    }
    if let Some(g) = ov.ghost {
        draw_ghost(cv, scene, cam, g, ov.glider);
    }
    if let Some(g) = ov.glider {
        // its shadow on the ground, to judge the height by
        if g.agl(scene.terrain) < 400.0 {
            let zero = Vec3::new(0.0, 0.0, 0.0);
            let mut sh = Shadow::new(zero, 9.0, scene.sun, 160);
            sh.cast(&craft_mesh(g, zero));
            let far = (rel(cam, g.pos)).mag() + 1200.0;
            shade_ground(cv, cam, 0.6, far, &|p| sh.sun(Vec3::new(wrap_delta(g.pos.x, p.x), p.y - g.pos.y, wrap_delta(g.pos.z, p.z)), zero));
        }
        draw_craft(cv, scene, cam, g);
    }
}

/// Darken the land where `sun` (of a place in the world) says the light does
/// not reach, up to `far` metres off.
fn shade_ground(cv: &mut Canvas, cam: &Camera, k: f64, far: f64, sun: &(dyn Fn(Vec3) -> f64 + Sync)) {
    let (w, h) = (cv.w, cv.h);
    let rows = h.div_ceil(cv.threads).max(1);
    std::thread::scope(|s| {
        for (j, (img, depth)) in cv.img.chunks_mut(rows * w).zip(cv.depth.chunks(rows * w)).enumerate() {
            s.spawn(move || {
                for (i, (c, &z)) in img.iter_mut().zip(depth).enumerate() {
                    if z as f64 > far {
                        continue;
                    }
                    let (x, y) = ((i % w) as f64 + 0.5, (j * rows + i / w) as f64 + 0.5);
                    let d = cam.fwd + cam.right * ((x / w as f64 * 2.0 - 1.0) * cam.tan_y * cam.aspect) + cam.up * ((1.0 - y / h as f64 * 2.0) * cam.tan_y);
                    let f = (1.0 - k * (1.0 - sun(cam.pos + d * z as f64))) as f32;
                    if f < 1.0 {
                        *c = c.map(|v| v * f);
                    }
                }
            });
        }
    });
}

/// The light out of doors on a point of a thing: as the land's, with the
/// same haze. `d` is from the eye to it, in the world.
fn daylight(scene: &Scene, s: &Spot, sun: Vec3, reach: f64, d: Vec3, eye_y: f64) -> Rgb {
    let c = crate::club::pattern(s);
    let l = SUN * (s.n.dot(sun).max(0.0) * reach) + mix(HORIZON, ZENITH, 0.5) * ((0.55 + 0.45 * s.n.y) * 0.62 * s.open);
    let mut c = mul(Vec3::new(c[0] as f64, c[1] as f64, c[2] as f64), l);
    let far = d.mag();
    let d = d / far.max(1e-6);
    if s.m == Mat::Gloss {
        // the sky in it
        c = c + mix(HORIZON, ZENITH, 0.4) * (0.12 + 0.3 * s.n.y.max(0.0));
    }
    rgb(scene.fog(c, Vec3::new(0.0, eye_y, 0.0), d, far, eye_y + d.y * far))
}

/// The craft's own axes: its right, its up and its nose.
fn axes(g: &Glider) -> (Vec3, Vec3, Vec3) {
    let (bank, pitch) = (g.bank + g.spin, g.pitch + g.flip);
    let fwd = Vec3::new(g.yaw.sin() * pitch.cos(), pitch.sin(), g.yaw.cos() * pitch.cos());
    let r0 = Vec3::new(g.yaw.cos(), 0.0, -g.yaw.sin());
    let u0 = fwd.cross(r0);
    let (s, c) = bank.sin_cos();
    (r0 * c - u0 * s, u0 * c + r0 * s, fwd)
}

/// Is the craft a mesh, rather than a few flat triangles?
fn solid(c: Craft) -> bool {
    matches!(c, Craft::Sailplane | Craft::Wingsuit)
}

/// The craft as it flies now, with its middle at `at`.
fn craft_mesh(g: &Glider, at: Vec3) -> Mesh {
    let mut m = Mesh::default();
    if solid(g.craft) {
        let (r, u, f) = axes(g);
        let turn = |p: Vec3| r * p.x + u * p.y + f * p.z;
        let craft = if g.craft == Craft::Sailplane { field::sailplane([0.7, 0.06, 0.04]) } else { crate::people::wingsuit(g.trick) };
        m.put_by(&craft, |p| turn(p) + at, turn);
    } else {
        for (v, c) in craft_tris(g, at) {
            m.flat(v, rgb(c), Mat::Plain);
        }
    }
    m
}

fn draw_craft(cv: &mut Canvas, scene: &Scene, cam: &Camera, g: &Glider) {
    if !solid(g.craft) {
        draw_glider(cv.img, cv.depth, cv.w, cv.h, cam, g, scene.sun);
        return;
    }
    let zero = Vec3::new(0.0, 0.0, 0.0);
    mesh::draw(cv, cam, zero, &craft_mesh(g, rel(cam, g.pos)), None, &|s| daylight(scene, s, scene.sun, 1.0, s.p, cam.pos.y));
}

/// A craft that is all cloth and lines: a few flat triangles.
fn draw_glider(img: &mut [Rgb], depth: &mut [f32], pw: usize, ph: usize, cam: &Camera, g: &Glider, sun: Vec3) {
    for (v, alb) in craft_tris(g, rel(cam, g.pos)) {
        let n = (v[1] - v[0]).cross(v[2] - v[0]).normalize();
        let lit = 0.35 + 1.6 * n.dot(sun).abs();
        let col = rgb(alb * lit);
        fill_tri(img, depth, pw, ph, cam, v, col);
        // the edges too, so a thin wing seen edge-on stays whole
        for (a, b) in [(v[0], v[1]), (v[1], v[2]), (v[2], v[0])] {
            line3(img, depth, pw, ph, cam, a, b, col);
        }
    }
}

fn craft_tris(g: &Glider, base: Vec3) -> Vec<([Vec3; 3], Vec3)> {
    let (right, up, fwd) = axes(g);
    let at = |x: f64, y: f64, z: f64| base + right * x + up * y + fwd * z;
    let white = Vec3::new(0.82, 0.82, 0.8);
    let red = Vec3::new(0.7, 0.06, 0.04);
    let dark = Vec3::new(0.08, 0.08, 0.1);
    match g.craft {
        // (meshes instead: `field::sailplane`, `people::wingsuit`)
        Craft::Sailplane | Craft::Wingsuit => Vec::new(),
        Craft::HangGlider => vec![
            // the delta: nose forward, swept to the tips, a keel down the middle
            ([at(0.0, 1.6, 1.6), at(-5.0, 1.75, -1.2), at(0.0, 1.5, -1.0)], red),
            ([at(0.0, 1.6, 1.6), at(5.0, 1.75, -1.2), at(0.0, 1.5, -1.0)], Vec3::new(0.95, 0.75, 0.1)),
            ([at(-5.0, 1.75, -1.2), at(-4.6, 1.75, -1.6), at(0.0, 1.5, -1.0)], white),
            ([at(5.0, 1.75, -1.2), at(4.6, 1.75, -1.6), at(0.0, 1.5, -1.0)], white),
            // the pilot, prone under the wing, and the base bar
            ([at(-0.25, 0.3, 0.6), at(0.25, 0.3, 0.6), at(0.0, 0.35, -1.3)], dark),
            ([at(-0.7, 0.4, 0.5), at(0.7, 0.4, 0.5), at(0.0, 1.5, 0.3)], dark),
        ],
        Craft::Paraglider | Craft::Canopy => {
            // the canopy: an arch of cells above, the pilot hanging below
            let (span, above, chord) = if g.craft == Craft::Paraglider { (5.6, 7.0, 2.4) } else { (3.6, 5.0, 2.0) };
            let colour = if g.craft == Craft::Paraglider { Vec3::new(0.1, 0.45, 0.85) } else { Vec3::new(0.85, 0.15, 0.1) };
            let mut v = Vec::new();
            let cells = 8;
            for i in 0..cells {
                let a0 = -1.1 + 2.2 * i as f64 / cells as f64;
                let a1 = -1.1 + 2.2 * (i + 1) as f64 / cells as f64;
                let p = |a: f64, z: f64| at(span * a.sin(), above - span * 0.45 * (1.0 - a.cos()), z);
                let c = if i % 2 == 0 { colour } else { colour * 0.8 + white * 0.2 };
                v.push(([p(a0, chord * 0.6), p(a1, chord * 0.6), p(a1, -chord * 0.4)], c));
                v.push(([p(a0, chord * 0.6), p(a1, -chord * 0.4), p(a0, -chord * 0.4)], c));
            }
            v.push(([at(-0.3, 0.0, 0.3), at(0.3, 0.0, 0.3), at(0.0, -0.9, 0.0)], dark));
            v
        }
    }
}

fn line3(img: &mut [Rgb], depth: &mut [f32], pw: usize, ph: usize, cam: &Camera, a: Vec3, b: Vec3, col: Rgb) {
    let (Some(pa), Some(pb)) = (cam.project_rel(a), cam.project_rel(b)) else { return };
    let (xa, ya) = to_px(pa.0, pa.1, pw, ph);
    let (xb, yb) = to_px(pb.0, pb.1, pw, ph);
    let n = (xb - xa).abs().max((yb - ya).abs()).ceil().min(2000.0) as usize;
    for i in 0..=n {
        let f = i as f64 / n.max(1) as f64;
        let (x, y) = (xa + (xb - xa) * f, ya + (yb - ya) * f);
        if x < 0.0 || y < 0.0 || x >= pw as f64 || y >= ph as f64 {
            continue;
        }
        let z = (pa.2 + (pb.2 - pa.2) * f) as f32 - 0.05;
        let k = y as usize * pw + x as usize;
        if z < depth[k] {
            depth[k] = z;
            img[k] = col;
        }
    }
}

fn fill_tri(img: &mut [Rgb], depth: &mut [f32], pw: usize, ph: usize, cam: &Camera, v: [Vec3; 3], col: Rgb) {
    let mut p = [(0.0, 0.0, 0.0); 3];
    for i in 0..3 {
        let Some((nx, ny, z)) = cam.project_rel(v[i]) else { return };
        let (x, y) = to_px(nx, ny, pw, ph);
        p[i] = (x, y, z);
    }
    let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
    if area.abs() < 1e-9 {
        return;
    }
    let x0 = p.iter().map(|q| q.0).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
    let x1 = (p.iter().map(|q| q.0).fold(f64::MIN, f64::max).ceil() as i64).min(pw as i64 - 1);
    let y0 = p.iter().map(|q| q.1).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
    let y1 = (p.iter().map(|q| q.1).fold(f64::MIN, f64::max).ceil() as i64).min(ph as i64 - 1);
    if x1 < 0 || y1 < 0 {
        return;
    }
    for y in y0..=y1 as usize {
        for x in x0..=x1 as usize {
            let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
            let w0 = ((p[1].0 - px) * (p[2].1 - py) - (p[2].0 - px) * (p[1].1 - py)) / area;
            let w1 = ((p[2].0 - px) * (p[0].1 - py) - (p[0].0 - px) * (p[2].1 - py)) / area;
            let w2 = 1.0 - w0 - w1;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                continue;
            }
            let z = (w0 * p[0].2 + w1 * p[1].2 + w2 * p[2].2) as f32;
            let i = y * pw + x;
            if z < depth[i] {
                depth[i] = z;
                img[i] = col;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The card and the processor draw the same picture. (Passes with a note
    /// where there is no card.)
    #[test]
    fn the_card_draws_what_the_processor_does() {
        let terrain = Terrain::generate();
        let mut gpu = match Gpu::new(&terrain) {
            Ok(g) => g,
            Err(e) => {
                println!("not compared: {e}");
                return;
            }
        };
        gpu.rich = false;
        let sun = Vec3::new(-0.42, 0.62, 0.66).normalize();
        let air = Air::new(&terrain, sun, 6.7);
        let scene = Scene::new(&terrain, &air, sun, 40.0);
        let r = Renderer::new(Blitter::Half);
        let (lake, club) = ((0.50 * SIZE, 0.35 * SIZE), (terrain::AIRFIELD.0 * SIZE, terrain::AIRFIELD.1 * SIZE));
        let woods = {
            let (x, z) = (0..4000).map(|i| (9000.0 + (i % 50) as f64 * 40.0, 9000.0 + (i / 50) as f64 * 60.0)).find(|&(x, z)| (0..6).all(|k| { let (x, z) = (x - 15.0 * k as f64, z + 50.0 * k as f64); terrain::forest(x, terrain.height(x, z), z, terrain.normal(x, z).y) > 0.8 })).unwrap();
            Vec3::new(x, terrain.height(x, z), z)
        };
        // over the club, low over the lake, up at the range, down the
        // gorge, and off the edge of the land where it wraps
        let views = [
            (Vec3::new(club.0, 1300.0, club.1), Vec3::new(0.1, -0.15, 1.0), 0.0),
            (Vec3::new(lake.0, 470.0, lake.1), Vec3::new(-0.6, -0.05, 1.0), 0.3),
            (Vec3::new(9500.0, 1500.0, 9000.0), Vec3::new(-1.0, 0.25, 0.1), -0.6),
            (Vec3::new(8200.0, 2700.0, 6900.0), Vec3::new(1.0, -0.4, 0.0), 0.0),
            (Vec3::new(20.0, 2200.0, SIZE - 20.0), Vec3::new(-0.5, -0.2, 0.8), 0.0),
            // along the wooded slopes, and from the ground at the club
            (woods + Vec3::new(0.0, 60.0, 0.0), Vec3::new(-0.3, -0.12, 1.0), 0.0),
            (Vec3::new(club.0 + 90.0, terrain::AIRFIELD_H + 2.0, club.1), Vec3::new(-0.94, 0.08, -0.34), 0.0),
        ];
        let (w, h) = (200, 112);
        for (i, (pos, fwd, roll)) in views.into_iter().enumerate() {
            let mut cam = Camera::new(pos, fwd, roll, 62.0);
            cam.aspect = w as f64 / h as f64;
            let mut rich = Vec::new();
            let (a, da) = r.pass(&scene, &cam, w, h, None);
            let (b, db) = gpu.pass(&scene, &cam, (w, h), 0, 1).unwrap();
            if std::env::var("COMPARE").is_ok() {
                gpu.rich = true;
                let t = std::time::Instant::now();
                rich = gpu.pass(&scene, &cam, (w, h), 0, 8).unwrap().0;
                println!("rich: {:.1} ms a sample", t.elapsed().as_secs_f64() * 125.0);
                gpu.rich = false;
            }
            if let Ok(dir) = std::env::var("COMPARE") {
                for (name, img) in [("cpu", &a), ("gpu", &b), ("rich", &rich)] {
                    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
                    out.extend(img.iter().flat_map(|&c| tonemap(c, 1.0)));
                    std::fs::write(format!("{dir}/view{i}-{name}.ppm"), out).unwrap();
                }
            }
            // single precision moves an edge here and there by a pixel, so
            // count the pixels that differ rather than ask for none
            let off = a.iter().zip(&b).filter(|(a, b)| tonemap(**a, 1.0).iter().zip(tonemap(**b, 1.0)).any(|(x, y)| x.abs_diff(y) > 12)).count();
            let deep = da.iter().zip(&db).filter(|(a, b)| a.is_finite() != b.is_finite() || a.is_finite() && (*a - *b).abs() > 0.02 * a.abs() + 1.0).count();
            let all = (w * h) as f64;
            println!("view {i}: {:.2}% of colours off, {:.2}% of depths", off as f64 / all * 100.0, deep as f64 / all * 100.0);
            assert!((off as f64) < 0.03 * all, "view {i}: {off} colours differ");
            assert!((deep as f64) < 0.03 * all, "view {i}: {deep} depths differ");
        }
    }
}
