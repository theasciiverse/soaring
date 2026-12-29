//! Things built of triangles: people, rooms, buildings, aircraft. Shapes are
//! lofted from rings, so they come out rounded; drawing is the processor's,
//! smooth-shaded against the landscape's depth, with a shadow map for the
//! sun. It is the same with or without a graphics card.

use crate::camera::Camera;
use crate::math::Vec3;
use crate::render::Rgb;

pub const fn v3(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// What a surface is made of, for the patterns drawn on it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mat {
    Plain,
    /// Bare rock, grained and cracked.
    Rock,
    /// Floorboards, running away from the door.
    Boards,
    /// Lining boards on walls, upright.
    Lining,
    /// Weatherboards or corrugated iron, lying across.
    Lap,
    /// Iron with its ribs down the slope.
    Iron,
    Rug,
    /// Gives its own light.
    Glow,
    /// Shows a highlight.
    Gloss,
}

#[derive(Clone, Copy)]
pub struct Vert {
    pub p: Vec3,
    pub n: Vec3,
    pub c: Rgb,
    pub m: Mat,
}

#[derive(Clone, Default)]
pub struct Mesh {
    pub v: Vec<Vert>,
    pub t: Vec<[u32; 3]>,
}

/// One ring of a loft: its middle and two half axes.
#[derive(Clone, Copy)]
pub struct Ring {
    pub c: Vec3,
    pub u: Vec3,
    pub v: Vec3,
}

impl Mesh {
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.t.push([a, b, c]);
    }

    /// Skin over a row of rings, `sides` round, each ring its own colour.
    pub fn loft(&mut self, rings: &[Ring], sides: usize, cols: &[Rgb], m: Mat) {
        let base = self.v.len() as u32;
        let at = |i: usize, k: usize| {
            let a = k as f64 / sides as f64 * std::f64::consts::TAU;
            rings[i].c + rings[i].u * a.cos() + rings[i].v * a.sin()
        };
        let last = rings.len() - 1;
        for (i, r) in rings.iter().enumerate() {
            for k in 0..sides {
                let a = k as f64 / sides as f64 * std::f64::consts::TAU;
                let out = r.u * a.cos() + r.v * a.sin();
                let along = at((i + 1).min(last), k) - at(i.max(1) - 1, k);
                let round = r.v * a.cos() - r.u * a.sin();
                let mut n = round.cross(along).normalize();
                if n.mag2() < 0.5 {
                    n = (rings[i].c - rings[if i == 0 { 1.min(last) } else { i - 1 }].c).normalize();
                } else if n.dot(out) < 0.0 && out.mag2() > 1e-12 {
                    n = n * -1.0;
                }
                self.v.push(Vert { p: at(i, k), n, c: cols[i.min(cols.len() - 1)], m });
            }
        }
        let s = sides as u32;
        for i in 0..last as u32 {
            for k in 0..s {
                let (a, b) = (base + i * s + k, base + i * s + (k + 1) % s);
                self.tri(a, b, a + s);
                self.tri(b, b + s, a + s);
            }
        }
        for (i, away) in [(0usize, 1usize.min(last)), (last, last.max(1) - 1)] {
            if rings[i].u.mag2().max(rings[i].v.mag2()) > 1e-8 {
                let n = (rings[i].c - rings[away].c).normalize();
                let mid = self.v.len() as u32;
                let c = cols[i.min(cols.len() - 1)];
                self.v.push(Vert { p: rings[i].c, n, c, m });
                for k in 0..sides {
                    self.v.push(Vert { p: at(i, k), n, c, m });
                }
                for k in 0..s {
                    self.tri(mid, mid + 1 + k, mid + 1 + (k + 1) % s);
                }
            }
        }
    }

    /// A round tube along a path, rounded at the ends.
    pub fn tube(&mut self, path: &[(Vec3, f64)], sides: usize, c: Rgb, m: Mat) {
        let last = path.len() - 1;
        let mut rings = Vec::with_capacity(path.len() + 4);
        let dir = |i: usize| (path[(i + 1).min(last)].0 - path[i.max(1) - 1].0).normalize();
        let d0 = dir(0);
        let any = if d0.y.abs() < 0.8 { v3(0.0, 1.0, 0.0) } else { v3(1.0, 0.0, 0.0) };
        let mut u = any.cross(d0).normalize();
        let mut ring = |d: Vec3, c: Vec3, r: f64| {
            // carry the ring's side along, so the tube never twists
            u = (u - d * u.dot(d)).normalize();
            rings.push(Ring { c, u: u * r, v: d.cross(u) * r });
        };
        for (i, &(p, r)) in path.iter().enumerate() {
            let d = dir(i);
            if i == 0 {
                ring(d, p - d * (r * 0.95), r * 0.3);
                ring(d, p - d * (r * 0.6), r * 0.8);
            }
            ring(d, p, r);
            if i == last {
                ring(d, p + d * (r * 0.6), r * 0.8);
                ring(d, p + d * (r * 0.95), r * 0.3);
            }
        }
        self.loft(&rings, sides, &[c], m);
    }

    /// An ellipsoid with half axes a, b (the pole) and c, its radius scaled
    /// by `f` of the direction (to dive under another surface, say).
    pub fn blob(&mut self, mid: Vec3, a: Vec3, b: Vec3, c: Vec3, (sides, rows): (usize, usize), col: Rgb, m: Mat, f: &dyn Fn(Vec3) -> f64) {
        let base = self.v.len() as u32;
        let (la, lb, lc) = (a.mag2(), b.mag2(), c.mag2());
        for i in 0..=rows {
            let th = i as f64 / rows as f64 * std::f64::consts::PI;
            for k in 0..sides {
                let ph = k as f64 / sides as f64 * std::f64::consts::TAU;
                let d = v3(th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin());
                let p = mid + (a * d.x + b * d.y + c * d.z) * f(d);
                let n = (a * (d.x / la) + b * (d.y / lb) + c * (d.z / lc)).normalize();
                self.v.push(Vert { p, n, c: col, m });
            }
        }
        let s = sides as u32;
        for i in 0..rows as u32 {
            for k in 0..s {
                let (a, b) = (base + i * s + k, base + i * s + (k + 1) % s);
                self.tri(a, b, a + s);
                self.tri(b, b + s, a + s);
            }
        }
    }

    pub fn ball(&mut self, mid: Vec3, r: Vec3, col: Rgb, m: Mat) {
        self.blob(mid, v3(r.x, 0.0, 0.0), v3(0.0, r.y, 0.0), v3(0.0, 0.0, r.z), (12, 8), col, m, &|_| 1.0);
    }

    /// A flat four-cornered face, corners in order round it. It has no back:
    /// both sides are lit by the side seen.
    pub fn quad(&mut self, p: [Vec3; 4], c: Rgb, m: Mat) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
        let b = self.v.len() as u32;
        self.v.extend(p.iter().map(|&p| Vert { p, n, c, m }));
        self.tri(b, b + 1, b + 2);
        self.tri(b, b + 2, b + 3);
    }

    /// A triangle, flat.
    pub fn flat(&mut self, p: [Vec3; 3], c: Rgb, m: Mat) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
        let b = self.v.len() as u32;
        self.v.extend(p.iter().map(|&p| Vert { p, n, c, m }));
        self.tri(b, b + 1, b + 2);
    }

    /// A box between two corners.
    pub fn block(&mut self, a: Vec3, b: Vec3, c: Rgb, m: Mat) {
        let p = |i: usize| v3(if i & 1 == 0 { a.x } else { b.x }, if i & 2 == 0 { a.y } else { b.y }, if i & 4 == 0 { a.z } else { b.z });
        for f in [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] {
            self.quad([p(f[0]), p(f[1]), p(f[2]), p(f[3])], c, m);
        }
    }

    /// Add another mesh, turned `yaw` (0 faces +z) and moved to `at`.
    pub fn put(&mut self, o: &Mesh, at: Vec3, yaw: f64) {
        let (s, c) = yaw.sin_cos();
        let turn = |p: Vec3| v3(p.x * c + p.z * s, p.y, p.z * c - p.x * s);
        self.put_by(o, |p| turn(p) + at, turn);
    }

    /// Add another mesh through any move of its points and its normals.
    pub fn put_by(&mut self, o: &Mesh, p: impl Fn(Vec3) -> Vec3, n: impl Fn(Vec3) -> Vec3) {
        let base = self.v.len() as u32;
        self.v.extend(o.v.iter().map(|v| Vert { p: p(v.p), n: n(v.n), ..*v }));
        self.t.extend(o.t.iter().map(|t| t.map(|i| i + base)));
    }
}

/// A point of a surface, as the light sees it.
pub struct Spot {
    pub p: Vec3,
    /// Toward the eye's side of the surface.
    pub n: Vec3,
    pub c: Rgb,
    pub m: Mat,
    /// Metres from the eye.
    pub far: f64,
    /// 1 in the open, less in corners and where things touch.
    pub open: f64,
}

#[derive(Clone, Copy)]
struct Hit {
    z: f32,
    t: u32,
    a: f32,
    b: f32,
}

const NONE: u32 = u32::MAX;
const NEAR: f64 = 0.05;

/// Where a mesh is drawn: a picture and its depth, w x h.
pub struct Canvas<'a> {
    pub img: &'a mut [Rgb],
    pub depth: &'a mut [f32],
    pub w: usize,
    pub h: usize,
    pub threads: usize,
}

/// Draw a mesh into a picture against its depth. `from` is the camera's
/// place in the mesh's own space; the camera's axes are in that space too.
/// `soft`, if any, darkens what is within that many metres of other things.
pub fn draw(cv: &mut Canvas, cam: &Camera, from: Vec3, mesh: &Mesh, soft: Option<f64>, shade: &(dyn Fn(&Spot) -> Rgb + Sync)) {
    let (w, h) = (cv.w, cv.h);
    if w == 0 || h == 0 || mesh.t.is_empty() {
        return;
    }
    // more samples a pixel the smaller the picture
    let ss = if w * h <= 30_000 { 3 } else if w * h <= 120_000 { 2 } else { 1 };
    let (sw, sh) = (w * ss, h * ss);
    let focal = sh as f64 * 0.5 / cam.tan_y;
    let eye: Vec<Vec3> = mesh
        .v
        .iter()
        .map(|v| {
            let r = v.p - from;
            v3(r.dot(cam.right), r.dot(cam.up), r.dot(cam.fwd))
        })
        .collect();
    let wide = cam.tan_y * cam.aspect;
    let px = |e: Vec3| ((e.x / (e.z * wide) + 1.0) * 0.5 * sw as f64, (1.0 - e.y / (e.z * cam.tan_y)) * 0.5 * sh as f64);
    // the triangles in view, cut at the near plane, with where the corners
    // of each piece lie in the whole triangle
    struct Piece {
        t: u32,
        p: [(f64, f64); 3],
        iz: [f64; 3],
        at: [(f64, f64); 3],
        y0: f64,
        y1: f64,
    }
    let part = mesh.t.len().div_ceil(cv.threads);
    let mut pieces: Vec<Piece> = Vec::new();
    std::thread::scope(|s| {
        let jobs: Vec<_> = mesh
            .t
            .chunks(part)
            .enumerate()
            .map(|(j, ts)| {
                let (eye, px) = (&eye, &px);
                s.spawn(move || {
                    let mut out = Vec::new();
                    for (i, t) in ts.iter().enumerate() {
                        let e = t.map(|k| eye[k as usize]);
                        if e.iter().all(|e| e.z < NEAR) {
                            continue;
                        }
                        let corner = [(1.0, 0.0), (0.0, 1.0), (0.0, 0.0)];
                        let mut poly: [(Vec3, (f64, f64)); 4] = [(e[0], corner[0]); 4];
                        let mut n = 0;
                        for k in 0..3 {
                            let (a, b) = (e[k], e[(k + 1) % 3]);
                            let (ca, cb) = (corner[k], corner[(k + 1) % 3]);
                            if a.z >= NEAR {
                                poly[n] = (a, ca);
                                n += 1;
                            }
                            if (a.z >= NEAR) != (b.z >= NEAR) {
                                let f = (NEAR - a.z) / (b.z - a.z);
                                poly[n] = (a + (b - a) * f, (ca.0 + (cb.0 - ca.0) * f, ca.1 + (cb.1 - ca.1) * f));
                                n += 1;
                            }
                        }
                        for k in 1..n.max(2) - 1 {
                            let q = [poly[0], poly[k], poly[k + 1]];
                            let p = q.map(|c| px(c.0));
                            let min = |f: fn(&(f64, f64)) -> f64| p.iter().map(f).fold(f64::MAX, f64::min);
                            let max = |f: fn(&(f64, f64)) -> f64| p.iter().map(f).fold(f64::MIN, f64::max);
                            let (x0, x1, y0, y1) = (min(|p| p.0), max(|p| p.0), min(|p| p.1), max(|p| p.1));
                            if x1 < 0.0 || y1 < 0.0 || x0 >= sw as f64 || y0 >= sh as f64 {
                                continue;
                            }
                            out.push(Piece { t: (j * part + i) as u32, p, iz: q.map(|c| 1.0 / c.0.z), at: q.map(|c| c.1), y0, y1 });
                        }
                    }
                    out
                })
            })
            .collect();
        for j in jobs {
            pieces.extend(j.join().unwrap());
        }
    });
    if pieces.is_empty() {
        return;
    }
    // only the rows it touches
    let low = pieces.iter().map(|q| q.y0).fold(f64::MAX, f64::min).max(0.0) as usize / ss;
    let high = (pieces.iter().map(|q| q.y1).fold(f64::MIN, f64::max).min(sh as f64) as usize / ss + 1).min(h);
    if high <= low {
        return;
    }
    let from_row = low * ss;
    let mut hits = vec![Hit { z: f32::INFINITY, t: NONE, a: 0.0, b: 0.0 }; sw * (high - low) * ss];
    let band = (high - low).div_ceil(cv.threads * 2).max(1);
    std::thread::scope(|s| {
        for (j, hits) in hits.chunks_mut(band * ss * sw).enumerate() {
            let pieces = &pieces;
            s.spawn(move || {
                let top = from_row + j * band * ss;
                let rows = hits.len() / sw;
                for q in pieces {
                    if q.y1 < top as f64 || q.y0 >= (top + rows) as f64 {
                        continue;
                    }
                    let [a, b, c] = q.p;
                    let area = (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1);
                    if area.abs() < 1e-9 {
                        continue;
                    }
                    let y0 = (q.y0.floor().max(top as f64)) as usize;
                    let y1 = (q.y1.ceil() as usize).min(top + rows);
                    for y in y0..y1 {
                        let py = y as f64 + 0.5;
                        // the weights along the row are straight lines: find
                        // where all three are positive
                        let w0 = |x: f64| ((b.0 - x) * (c.1 - py) - (c.0 - x) * (b.1 - py)) / area;
                        let w1 = |x: f64| ((c.0 - x) * (a.1 - py) - (a.0 - x) * (c.1 - py)) / area;
                        let (o0, o1) = (w0(0.5), w1(0.5));
                        let (d0, d1) = (w0(1.5) - o0, w1(1.5) - o1);
                        let (mut lo, mut hi) = (0.0f64, sw as f64 - 1.0);
                        for (o, d) in [(o0, d0), (o1, d1), (1.0 - o0 - o1, -d0 - d1)] {
                            if d > 1e-12 {
                                lo = lo.max(-o / d);
                            } else if d < -1e-12 {
                                hi = hi.min(-o / d);
                            } else if o < 0.0 {
                                hi = -1.0;
                            }
                        }
                        if hi < lo {
                            continue;
                        }
                        for x in lo.ceil() as usize..=hi.floor() as usize {
                            let (l0, l1) = (o0 + d0 * x as f64, o1 + d1 * x as f64);
                            let l2 = 1.0 - l0 - l1;
                            let iz = l0 * q.iz[0] + l1 * q.iz[1] + l2 * q.iz[2];
                            let z = 1.0 / iz;
                            let hit = &mut hits[(y - top) * sw + x];
                            if (z as f32) < hit.z {
                                let k = [l0 * q.iz[0] * z, l1 * q.iz[1] * z, l2 * q.iz[2] * z];
                                *hit = Hit {
                                    z: z as f32,
                                    t: q.t,
                                    a: (k[0] * q.at[0].0 + k[1] * q.at[1].0 + k[2] * q.at[2].0) as f32,
                                    b: (k[0] * q.at[0].1 + k[1] * q.at[1].1 + k[2] * q.at[2].1) as f32,
                                };
                            }
                        }
                    }
                }
            });
        }
    });
    // a spiral of ten looks round about each point, for its corners
    let looks: [(f32, f32); 10] = std::array::from_fn(|q| {
        let (s, c) = (q as f32 * 2.39996 + 0.7).sin_cos();
        let d = ((q as f32 + 0.7) / 10.0).sqrt();
        (c * d, s * d)
    });
    // light what is seen, and lay it over the picture
    let hits = &hits;
    let place = |x: usize, y: usize, z: f64| {
        let (x, y) = (x as f64 + 0.5, y as f64 + 0.5);
        let (nx, ny) = (x / sw as f64 * 2.0 - 1.0, 1.0 - y / sh as f64 * 2.0);
        from + (cam.fwd + cam.right * (nx * wide) + cam.up * (ny * cam.tan_y)) * z
    };
    std::thread::scope(|s| {
        for (j, (img, depth)) in cv.img[low * w..high * w].chunks_mut(band * w).zip(cv.depth[low * w..high * w].chunks_mut(band * w)).enumerate() {
            let place = &place;
            s.spawn(move || {
                for (i, (out, dep)) in img.iter_mut().zip(depth.iter_mut()).enumerate() {
                    let (x, y) = (i % w, low + j * band + i / w);
                    let mut sum = [0f32; 3];
                    let mut n = 0u32;
                    let mut near = f32::INFINITY;
                    // pieces of one surface in a pixel share its light
                    let mut lit: [(u32, Rgb); 9] = [(NONE, [0.0; 3]); 9];
                    let mut kinds = 0;
                    for sy in 0..ss {
                        for sx in 0..ss {
                            let (kx, ky) = (x * ss + sx, y * ss + sy);
                            let hit = hits[(ky - from_row) * sw + kx];
                            if hit.t == NONE || hit.z >= *dep {
                                continue;
                            }
                            near = near.min(hit.z);
                            let c = match lit[..kinds].iter().find(|l| l.0 == hit.t) {
                                Some(l) => l.1,
                                None => {
                                    let [a, b, c] = mesh.t[hit.t as usize].map(|k| &mesh.v[k as usize]);
                                    let (fa, fb) = (hit.a as f64, hit.b as f64);
                                    let fc = 1.0 - fa - fb;
                                    let p = place(kx, ky, hit.z as f64);
                                    let mut n = (a.n * fa + b.n * fb + c.n * fc).normalize();
                                    // face the eye by the flat side seen
                                    let mut flat = (b.p - a.p).cross(c.p - a.p);
                                    if flat.dot(p - from) > 0.0 {
                                        flat = flat * -1.0;
                                    }
                                    if n.dot(flat) < 0.0 {
                                        n = n * -1.0;
                                    }
                                    let mix = |i: usize| a.c[i] * hit.a + b.c[i] * hit.b + c.c[i] * fc as f32;
                                    let mut open = 1.0;
                                    if let Some(r) = soft {
                                        // in the eye's own space, in single precision:
                                        // this is most of a room's cost
                                        let mut shut = 0.0f32;
                                        let r = r as f32 * 1.6;
                                        let reach = r / 1.6 * focal as f32 / hit.z;
                                        let ne = [n.dot(cam.right) as f32, n.dot(cam.up) as f32, n.dot(cam.fwd) as f32];
                                        let (px, py) = ((x * ss + sx) as f32, (y * ss + sy) as f32);
                                        let ex = |x: f32| (x + 0.5 - sw as f32 * 0.5) / focal as f32;
                                        let ey = |y: f32| (sh as f32 * 0.5 - y - 0.5) / focal as f32;
                                        let e = [ex(px) * hit.z, ey(py) * hit.z, hit.z];
                                        for o in &looks {
                                            let (ix, iy) = ((px + o.0 * reach).round(), (py + o.1 * reach).round());
                                            if ix < 0.0 || iy < from_row as f32 || ix >= sw as f32 || iy >= (high * ss) as f32 {
                                                continue;
                                            }
                                            let z = hits[(iy as usize - from_row) * sw + ix as usize].z;
                                            // (too near or far to matter, or nothing there)
                                            if (z - e[2]).abs() > r {
                                                continue;
                                            }
                                            let to = [ex(ix) * z - e[0], ey(iy) * z - e[1], z - e[2]];
                                            let l2 = to[0] * to[0] + to[1] * to[1] + to[2] * to[2];
                                            if l2 > 1e-8 && l2 < r * r {
                                                let l = l2.sqrt();
                                                shut += ((ne[0] * to[0] + ne[1] * to[1] + ne[2] * to[2]) / l - 0.12).max(0.0) * (1.0 - l / r);
                                            }
                                        }
                                        open = (1.0 - shut as f64 * 0.26).clamp(0.3, 1.0);
                                    }
                                    let l = shade(&Spot { p, n, c: [mix(0), mix(1), mix(2)], m: a.m, far: (p - from).mag(), open });
                                    if kinds < 9 {
                                        lit[kinds] = (hit.t, l);
                                        kinds += 1;
                                    }
                                    l
                                }
                            };
                            for i in 0..3 {
                                // very bright points would leave their edges
                                // jagged, so hold them to a sane white
                                sum[i] += c[i].min(6.0);
                            }
                            n += 1;
                        }
                    }
                    if n > 0 {
                        let all = (ss * ss) as f32;
                        let f = n as f32 / all;
                        for i in 0..3 {
                            out[i] = out[i].min(6.0f32.max(out[i] * f)) * (1.0 - f) + sum[i] / all;
                        }
                        if f >= 0.5 {
                            *dep = near;
                        }
                    }
                }
            });
        }
    });
}

/// The sun's own picture of a scene: how far its light gets.
#[derive(Clone)]
pub struct Shadow {
    n: usize,
    mid: Vec3,
    u: Vec3,
    v: Vec3,
    sun: Vec3,
    /// Texels a metre.
    k: f64,
    z: Vec<f32>,
}

impl Shadow {
    /// Room for everything within `r` metres of `mid`, n x n.
    pub fn new(mid: Vec3, r: f64, sun: Vec3, n: usize) -> Shadow {
        let u = v3(0.0, 1.0, 0.0).cross(sun).normalize();
        Shadow { n, mid, u, v: sun.cross(u), sun, k: n as f64 * 0.5 / r, z: vec![f32::MIN; n * n] }
    }

    fn see(&self, p: Vec3) -> (f64, f64, f64) {
        let r = p - self.mid;
        let h = self.n as f64 * 0.5;
        (r.dot(self.u) * self.k + h, r.dot(self.v) * self.k + h, r.dot(self.sun))
    }

    pub fn cast(&mut self, mesh: &Mesh) {
        let at: Vec<_> = mesh.v.iter().map(|v| self.see(v.p)).collect();
        let n = self.n as f64;
        for (t, v) in mesh.t.iter().map(|t| (t, &mesh.v[t[0] as usize])) {
            if v.m == Mat::Glow {
                continue;
            }
            let [a, b, c] = t.map(|i| at[i as usize]);
            let area = (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1);
            if area.abs() < 1e-9 {
                continue;
            }
            let lo = |f: fn(&(f64, f64, f64)) -> f64| [a, b, c].iter().map(f).fold(f64::MAX, f64::min).floor().clamp(0.0, n) as usize;
            let hi = |f: fn(&(f64, f64, f64)) -> f64| [a, b, c].iter().map(f).fold(f64::MIN, f64::max).ceil().clamp(0.0, n) as usize;
            let (x0, x1) = (lo(|p| p.0), hi(|p| p.0));
            for y in lo(|p| p.1)..hi(|p| p.1) {
                let py = y as f64 + 0.5;
                for x in x0..x1 {
                    let px = x as f64 + 0.5;
                    let w0 = ((b.0 - px) * (c.1 - py) - (c.0 - px) * (b.1 - py)) / area;
                    let w1 = ((c.0 - px) * (a.1 - py) - (a.0 - px) * (c.1 - py)) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                        let z = (w0 * a.2 + w1 * b.2 + w2 * c.2) as f32;
                        let t = &mut self.z[y * self.n + x];
                        *t = t.max(z);
                    }
                }
            }
        }
    }

    /// How much sun reaches p: 0 to 1, soft at the edges.
    pub fn sun(&self, p: Vec3, n: Vec3) -> f64 {
        // (off the surface by a texel or so, or it would shade itself)
        let off = (1.5 / self.k).max(0.02);
        let (x, y, z) = self.see(p + n * off);
        let (x, y) = (x - 0.5, y - 0.5);
        let z = (z + 0.01) as f32;
        if x < 1.0 || y < 1.0 || x >= self.n as f64 - 3.0 || y >= self.n as f64 - 3.0 {
            return 1.0;
        }
        let (ix, iy) = (x as usize, y as usize);
        let (fx, fy) = (x - ix as f64, y - iy as f64);
        // nine texels' worth, slid by where the point lies among them
        let mut s = 0.0;
        for (j, wy) in [1.0 - fy, 1.0, 1.0, fy].into_iter().enumerate() {
            for (i, wx) in [1.0 - fx, 1.0, 1.0, fx].into_iter().enumerate() {
                if self.z[(iy + j - 1) * self.n + ix + i - 1] <= z {
                    s += wx * wy;
                }
            }
        }
        s / 9.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas_draw(mesh: &Mesh, wall: f32) -> (Vec<Rgb>, Vec<f32>) {
        let (w, h) = (40, 30);
        let mut cam = Camera::new(v3(0.0, 0.0, 0.0), v3(0.0, 0.0, 1.0), 0.0, 60.0);
        cam.aspect = w as f64 / h as f64;
        let mut img = vec![[0f32; 3]; w * h];
        let mut depth = vec![wall; w * h];
        draw(&mut Canvas { img: &mut img, depth: &mut depth, w, h, threads: 4 }, &cam, v3(0.0, 0.0, 0.0), mesh, None, &|s| s.c);
        (img, depth)
    }

    #[test]
    fn a_ball_is_drawn_in_front_and_hidden_behind() {
        let mut m = Mesh::default();
        m.ball(v3(0.0, 0.0, 5.0), v3(1.0, 1.0, 1.0), [1.0, 0.5, 0.25], Mat::Plain);
        let (img, depth) = canvas_draw(&m, 100.0);
        let mid = 15 * 40 + 20;
        assert!((img[mid][0] - 1.0).abs() < 1e-3 && (depth[mid] - 4.0).abs() < 0.1, "{:?} {}", img[mid], depth[mid]);
        assert_eq!(img[0], [0.0; 3]);
        let (img, _) = canvas_draw(&m, 3.0);
        assert!(img.iter().all(|c| *c == [0.0; 3]), "drawn through a wall");
    }

    /// A floor that runs under and behind the eye fills the lower half.
    #[test]
    fn what_passes_the_eye_is_cut_not_dropped() {
        let mut m = Mesh::default();
        m.quad([v3(-50.0, -1.0, -50.0), v3(50.0, -1.0, -50.0), v3(50.0, -1.0, 50.0), v3(-50.0, -1.0, 50.0)], [1.0; 3], Mat::Plain);
        let (img, depth) = canvas_draw(&m, f32::INFINITY);
        for y in 16..30 {
            for x in 0..40 {
                assert_eq!(img[y * 40 + x], [1.0; 3], "hole at {x},{y}");
            }
        }
        let want = 1.0 / ((29.5 / 30.0 * 2.0 - 1.0) * 30f64.to_radians().tan());
        assert!((depth[29 * 40 + 20] as f64 - want).abs() < 0.1, "{} against {want}", depth[29 * 40 + 20]);
    }

    #[test]
    fn a_roof_keeps_the_sun_off() {
        let mut m = Mesh::default();
        m.block(v3(-1.0, 2.0, -1.0), v3(1.0, 2.1, 1.0), [1.0; 3], Mat::Plain);
        let mut s = Shadow::new(v3(0.0, 1.0, 0.0), 4.0, v3(0.1, 1.0, 0.2).normalize(), 256);
        s.cast(&m);
        let up = v3(0.0, 1.0, 0.0);
        assert!(s.sun(v3(0.0, 0.0, 0.0), up) < 0.01);
        assert!(s.sun(v3(2.5, 0.0, 0.0), up) > 0.99);
        assert!(s.sun(v3(0.0, 2.1, 0.0), up) > 0.99, "the roof shades itself");
    }
}
