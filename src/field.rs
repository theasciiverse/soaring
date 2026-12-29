//! The club's airfield as it stands beside the strip: the clubhouse with its
//! deck, the hangar, gliders on the grass, trailers, the windsock and
//! some trees. Built in the club's own space: x to the right and z ahead for
//! someone looking out of the clubhouse door, y up from its floor.

use crate::air::wrap_delta;
use crate::math::Vec3;
use crate::mesh::{v3, Mat, Mesh, Ring, Shadow};
use crate::render::Rgb;
use crate::terrain::{self, AIRFIELD, CLUB, SIZE};

/// Which way the clubhouse door looks: south-west, over the strip and the
/// woods to the range's highest peaks.
const YAW: f64 = 4.10;
/// The floor above the grass.
pub const FLOOR: f64 = 0.6;

/// The clubhouse floor's middle, in the world.
pub fn origin() -> Vec3 {
    v3(AIRFIELD.0 * SIZE + CLUB.0, terrain::AIRFIELD_H + FLOOR, AIRFIELD.1 * SIZE + CLUB.1)
}

pub fn to_world(d: Vec3) -> Vec3 {
    let (s, c) = YAW.sin_cos();
    v3(d.x * c + d.z * s, d.y, d.z * c - d.x * s)
}

pub fn to_club(d: Vec3) -> Vec3 {
    let (s, c) = YAW.sin_cos();
    v3(d.x * c - d.z * s, d.y, d.x * s + d.z * c)
}

/// A place in the world, in the club's space.
pub fn place(p: Vec3) -> Vec3 {
    let o = origin();
    to_club(v3(wrap_delta(o.x, p.x), p.y - o.y, wrap_delta(o.z, p.z)))
}

/// What a craft flies into at a point, if anything.
pub fn hits(p: Vec3) -> Option<&'static str> {
    let q = place(p);
    let within = |x0: f64, x1: f64, z0: f64, z1: f64, top: f64| q.x > x0 && q.x < x1 && q.z > z0 && q.z < z1 && q.y < top;
    if within(-5.5, 5.5, -4.5, 6.0, 4.5) {
        Some("Into the clubhouse. There go the scones.")
    } else if within(22.0, 42.0, -12.0, 6.0, 6.5) {
        Some("Into the hangar, but not by the door.")
    } else {
        None
    }
}

const WHITE: Rgb = [0.80, 0.80, 0.77];
const RED: Rgb = [0.62, 0.055, 0.035];
const TIN: Rgb = [0.36, 0.38, 0.39];

/// A sailplane: nose at +z, right wing at +x, its middle at the origin.
pub fn sailplane(stripe: Rgb) -> Mesh {
    let mut m = Mesh::default();
    let ring = |z: f64, y: f64, w: f64, h: f64| Ring { c: v3(0.0, y, z), u: v3(w, 0.0, 0.0), v: v3(0.0, h, 0.0) };
    let body = [ring(3.45, -0.06, 0.02, 0.02), ring(3.35, -0.05, 0.10, 0.10), ring(3.0, -0.02, 0.20, 0.22), ring(2.4, 0.02, 0.29, 0.36), ring(1.6, 0.05, 0.32, 0.43), ring(0.8, 0.05, 0.31, 0.42), ring(0.0, 0.06, 0.24, 0.32), ring(-0.9, 0.08, 0.15, 0.19), ring(-2.4, 0.11, 0.095, 0.115), ring(-4.0, 0.15, 0.06, 0.075), ring(-4.5, 0.17, 0.02, 0.04)];
    m.loft(&body, 16, &[stripe, stripe, WHITE], Mat::Gloss);
    // the canopy: a dark bubble over the front
    m.blob(v3(0.0, 0.20, 1.85), v3(0.255, 0.0, 0.0), v3(0.0, 0.34, 0.0), v3(0.0, 0.0, 1.05), (16, 10), [0.03, 0.05, 0.075], Mat::Gloss, &|_| 1.0);
    for s in [-1.0, 1.0] {
        let wing = |x: f64, y: f64, z: f64, chord: f64| Ring { c: v3(x * s, y, z), u: v3(0.0, 0.0, chord * 0.5), v: v3(0.0, 0.055 * chord + 0.006, 0.0) };
        m.loft(&[wing(0.15, 0.27, 0.25, 0.95), wing(3.0, 0.37, 0.24, 0.82), wing(5.9, 0.52, 0.18, 0.58)], 10, &[WHITE], Mat::Plain);
        m.loft(&[wing(5.9, 0.52, 0.18, 0.585), wing(7.1, 0.61, 0.11, 0.38), wing(7.5, 0.80, 0.02, 0.18)], 10, &[stripe], Mat::Plain);
    }
    // fin, and the tailplane on top of it
    let fin = |y: f64, z: f64, chord: f64| Ring { c: v3(0.0, y, z), u: v3(0.0, 0.0, chord * 0.5), v: v3(0.05 * chord, 0.0, 0.0) };
    m.loft(&[fin(0.12, -4.05, 0.95), fin(0.8, -4.25, 0.72), fin(1.42, -4.42, 0.55)], 8, &[WHITE, stripe, stripe], Mat::Plain);
    let tail = |x: f64, chord: f64| Ring { c: v3(x, 1.44, -4.42 - 0.08 * x.abs()), u: v3(0.0, 0.0, chord * 0.5), v: v3(0.0, 0.05 * chord, 0.0) };
    m.loft(&[tail(-1.4, 0.28), tail(0.0, 0.52), tail(1.4, 0.28)], 8, &[WHITE], Mat::Plain);
    // the wheel
    m.ball(v3(0.0, -0.40, 0.75), v3(0.06, 0.17, 0.17), [0.03, 0.03, 0.03], Mat::Plain);
    m
}

/// A poplar, or with `round` a broad tree, `h` metres tall.
fn tree(m: &mut Mesh, at: Vec3, h: f64, round: bool, seed: i64) {
    let k = |i: i64| terrain::hash(seed, i, 77);
    m.tube(&[(at, 0.05 * h.sqrt()), (at + v3(0.0, h * 0.4, 0.0), 0.035 * h.sqrt())], 7, [0.13, 0.10, 0.075], Mat::Plain);
    let n = if round { 9 } else { 11 };
    for i in 0..n {
        let f = i as f64 / (n - 1) as f64;
        let a = i as f64 * 2.4 + k(i) * 1.5;
        let (y, off, r, tall) = if round { (h * (0.42 + 0.42 * f), h * 0.20 * (1.0 - f * 0.8), h * (0.20 - 0.05 * f), 0.85) } else { (h * (0.18 + 0.70 * f), h * 0.035, h * (0.105 - 0.055 * (2.0 * f - 0.7).abs()), 1.75) };
        let g = 0.75 + 0.5 * k(i + 20) as f32;
        let c = [0.055 * g, 0.105 * g, 0.030 * g];
        let lump = move |d: Vec3| 0.92 + 0.16 * ((d.x * 7.0 + a).sin() * (d.y * 6.0).cos() * (d.z * 7.0 - a).sin());
        m.blob(at + v3(a.sin() * off, y, a.cos() * off), v3(r, 0.0, 0.0), v3(0.0, r * tall, 0.0), v3(0.0, 0.0, r), (12, 8), c, Mat::Plain, &lump);
    }
}

pub struct Field {
    /// All but the clubhouse, which is another thing seen from inside.
    pub yard: Mesh,
    pub house: Mesh,
    /// The sun, and its shadows, in the club's space.
    pub sun: Vec3,
    pub shadow: Shadow,
}

impl Field {
    pub fn new(sun: Vec3) -> Field {
        let sun = to_club(sun);
        let g = -FLOOR;
        let mut m = Mesh::default();
        // two gliders on the grass, a wing down each
        for (x, z, yaw, bank, c) in [(-7.5, 24.0, 1.95, 0.10f64, RED), (9.0, 31.0, 1.75, -0.10, [0.05, 0.17, 0.42])] {
            let (s, co) = bank.sin_cos();
            let mut tilted = Mesh::default();
            let roll = |p: Vec3| v3(p.x * co - p.y * s, p.y * co + p.x * s, p.z);
            tilted.put_by(&sailplane(c), roll, roll);
            m.put(&tilted, v3(x, g + 0.56, z), yaw);
        }
        // the hangar: a half round of iron over an open front
        let (x0, x1, z0, z1) = (22.0, 42.0, -12.0, 6.0);
        let mid = (x0 + x1) / 2.0;
        let arch = |a: f64, r: f64| v3(mid - a.cos() * 10.0 * r, g + 1.6 + a.sin() * 4.9 * r, 0.0);
        let n = 14;
        for i in 0..n {
            let (a, b) = (i as f64 / n as f64 * std::f64::consts::PI, (i + 1) as f64 / n as f64 * std::f64::consts::PI);
            let (p, q) = (arch(a, 1.0), arch(b, 1.0));
            let z = |p: Vec3, z: f64| v3(p.x, p.y, z);
            m.quad([z(p, z0), z(q, z0), z(q, z1), z(p, z1)], TIN, Mat::Lap);
            // the back wall, and a rim round the front
            m.quad([z(p, z0), z(q, z0), v3(q.x, g, z0), v3(p.x, g, z0)], [0.20, 0.20, 0.20], Mat::Plain);
            let (pi, qi) = (arch(a, 0.94), arch(b, 0.94));
            m.quad([z(p, z1 + 0.02), z(q, z1 + 0.02), z(qi, z1 + 0.02), z(pi, z1 + 0.02)], RED, Mat::Plain);
        }
        for x in [x0, x1] {
            m.quad([v3(x, g, z0), v3(x, g, z1), v3(x, g + 1.6, z1), v3(x, g + 1.6, z0)], TIN, Mat::Lap);
        }
        m.quad([v3(x0, g + 0.02, z0), v3(x1, g + 0.02, z0), v3(x1, g + 0.02, z1 + 3.0), v3(x0, g + 0.02, z1 + 3.0)], [0.30, 0.29, 0.27], Mat::Plain);
        m.put(&sailplane([0.70, 0.42, 0.05]), v3(mid - 0.5, g + 0.6, -3.0), 0.35);
        // two trailers
        for (x, z, yaw) in [(16.5, 12.0, 1.35), (17.6, 15.0, 1.42f64)] {
            let mut t = Mesh::default();
            let r = |z: f64, w: f64, h: f64| Ring { c: v3(0.0, 0.95, z), u: v3(w, 0.0, 0.0), v: v3(0.0, h, 0.0) };
            t.loft(&[r(-4.2, 0.35, 0.30), r(-3.9, 0.55, 0.48), r(-1.0, 0.68, 0.60), r(3.0, 0.68, 0.60), r(3.8, 0.45, 0.40)], 14, &[WHITE], Mat::Gloss);
            for s in [-1.0, 1.0] {
                t.ball(v3(0.72 * s, 0.32, -0.4), v3(0.09, 0.32, 0.32), [0.03, 0.03, 0.03], Mat::Plain);
            }
            t.tube(&[(v3(0.0, 0.6, 3.6), 0.05), (v3(0.0, 0.5, 5.0), 0.04)], 6, [0.1, 0.1, 0.1], Mat::Plain);
            m.put(&t, v3(x, g, z), yaw);
        }
        // the windsock's pole
        m.tube(&[(v3(SOCK.x, g, SOCK.z), 0.09), (v3(SOCK.x, SOCK.y + 0.3, SOCK.z), 0.05)], 8, WHITE, Mat::Plain);
        // trees behind the club, and beside the hangar
        for (i, &(x, z, h, round)) in [(-14.0, -12.0, 15.0, false), (-18.5, -11.0, 17.0, false), (-23.0, -10.5, 16.0, false), (-27.5, -9.0, 18.0, false), (-32.0, -8.0, 15.5, false), (12.0, -13.0, 11.0, true), (17.0, -20.0, 13.0, true), (48.0, -6.0, 12.0, true), (53.0, 3.0, 9.5, true), (-9.0, -19.0, 12.0, true)].iter().enumerate() {
            tree(&mut m, v3(x, g - 0.2, z), h, round, i as i64);
        }
        let house = house();
        let mut shadow = Shadow::new(v3(6.0, 2.0, 4.0), 62.0, sun, 1536);
        shadow.cast(&m);
        shadow.cast(&house);
        Field { yard: m, house, sun, shadow }
    }

    /// The windsock in this wind (in the world), streaming from its pole.
    pub fn sock(&self, wind: Vec3, time: f64) -> Mesh {
        let mut m = Mesh::default();
        let w = to_club(wind);
        let v = w.mag();
        let out = v3(w.x, 0.0, w.z).normalize();
        // it lifts to level in about 8 m/s
        let lift = (v / 8.0).clamp(0.05, 1.0);
        let mut p = SOCK;
        let mut path = Vec::new();
        for i in 0..=6 {
            let f = i as f64 / 6.0;
            path.push((p, 0.34 - 0.15 * f));
            let droop = (1.0 - lift) * 1.25 * f.sqrt() + 0.08 * (time * 5.0 - f * 5.0).sin() * (0.3 + lift);
            p = p + (out * droop.cos() - v3(0.0, droop.sin(), 0.0)) * 0.45;
        }
        for (i, q) in path.windows(2).enumerate() {
            let c = if i % 2 == 0 { [0.85, 0.20, 0.02] } else { WHITE };
            let d = (q[1].0 - q[0].0).normalize();
            let u = v3(0.0, 1.0, 0.0).cross(d).normalize();
            let r = |(c, r): (Vec3, f64)| Ring { c, u: u * r, v: d.cross(u) * r };
            m.loft(&[r(q[0]), r(q[1])], 10, &[c], Mat::Plain);
        }
        m
    }
}

/// The top of the windsock's pole.
const SOCK: Vec3 = v3(-13.0, 5.6, 40.0);

/// How high the clubhouse's one slope of roof is over a place in it: low at
/// the back, tall at the front.
pub fn ceiling(z: f64) -> f64 {
    2.7 + (z + 3.6) * 0.193
}

/// The clubhouse from outside: weatherboards, a red iron roof rising to a
/// tall glazed front, and the deck along it.
fn house() -> Mesh {
    let mut m = Mesh::default();
    let g = -FLOOR;
    let cream = [0.62, 0.57, 0.44];
    let (x0, x1, z0, z1) = (-4.35, 4.15, -3.75, 3.35);
    let (h0, h1) = (ceiling(z0) + 0.1, ceiling(z1) + 0.1);
    for x in [x0, x1] {
        m.quad([v3(x, g, z0), v3(x, g, z1), v3(x, h1, z1), v3(x, h0, z0)], cream, Mat::Lap);
    }
    for (z, h) in [(z0, h0), (z1, h1)] {
        m.quad([v3(x0, g, z), v3(x1, g, z), v3(x1, h, z), v3(x0, h, z)], cream, Mat::Lap);
    }
    let (a, b) = (x0 - 0.35, x1 + 0.35);
    m.quad([v3(a, ceiling(4.0) + 0.16, 4.0), v3(b, ceiling(4.0) + 0.16, 4.0), v3(b, ceiling(-4.2) + 0.16, -4.2), v3(a, ceiling(-4.2) + 0.16, -4.2)], RED, Mat::Iron);
    m.block(v3(a, ceiling(4.0) - 0.05, 3.97), v3(b, ceiling(4.0) + 0.17, 4.03), WHITE, Mat::Plain);
    // the dark of the room behind the glass, and a window at the side
    m.quad([v3(-1.55, 0.0, z1 + 0.01), v3(3.3, 0.0, z1 + 0.01), v3(3.3, 3.8, z1 + 0.01), v3(-1.55, 3.8, z1 + 0.01)], [0.045, 0.035, 0.028], Mat::Gloss);
    m.quad([v3(x1 + 0.01, 0.9, 0.2), v3(x1 + 0.01, 0.9, 2.4), v3(x1 + 0.01, 2.2, 2.4), v3(x1 + 0.01, 2.2, 0.2)], [0.05, 0.06, 0.07], Mat::Gloss);
    m.block(v3(-3.0, 3.2, 0.7), v3(-2.45, 4.75, 1.2), [0.33, 0.17, 0.12], Mat::Plain);
    m.block(v3(x0, -0.12, z1), v3(x1 + 0.3, 0.0, 5.45), [0.30, 0.22, 0.14], Mat::Plain);
    deck_rail(&mut m);
    m
}

/// The deck's rail and steps, the same from inside and out.
pub fn deck_rail(m: &mut Mesh) {
    let white = [0.72, 0.71, 0.66];
    for (a, b) in [(-4.5, -0.25), (1.15, 4.35)] {
        for x in [a, b] {
            m.block(v3(x - 0.045, -FLOOR, 5.305), v3(x + 0.045, 1.04, 5.395), white, Mat::Plain);
        }
        m.block(v3(a, 0.92, 5.29), v3(b, 0.98, 5.41), white, Mat::Plain);
        m.block(v3(a, 0.12, 5.33), v3(b, 0.17, 5.37), white, Mat::Plain);
        let n = ((b - a) / 0.42_f64).round() as usize;
        for i in 0..=n {
            let x = a + (b - a) * i as f64 / n as f64;
            m.block(v3(x - 0.014, 0.15, 5.336), v3(x + 0.014, 0.94, 5.364), white, Mat::Plain);
        }
    }
    for i in 0..3 {
        let y = -0.15 * (i as f64 + 1.0);
        let z = 5.45 + 0.30 * i as f64;
        m.block(v3(-0.25, y - 0.05, z), v3(1.15, y, z + 0.32), [0.30, 0.22, 0.14], Mat::Plain);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::Terrain;

    #[test]
    fn the_club_stands_on_flat_ground_clear_of_the_strip() {
        let t = Terrain::generate();
        for (x, z) in [(-5.0, -4.0), (5.0, 6.0), (22.0, -12.0), (42.0, 6.0), (-13.0, 40.0), (9.0, 31.0)] {
            let p = origin() + to_world(v3(x, 0.0, z));
            let h = t.height(p.x, p.z);
            assert!((h - terrain::AIRFIELD_H).abs() < 0.4, "ground at {h:.2} under {x},{z}");
        }
        for (x, z) in [(-5.5, 6.0), (5.5, 6.0), (22.0, 6.0), (42.0, 6.0), (9.0, 31.0), (-7.5, 24.0)] {
            let p = origin() + to_world(v3(x, 0.0, z));
            assert!(!terrain::on_strip(p.x, p.z, 0.0), "{x},{z} is on the strip");
        }
        let p = v3(123.0, 456.0, 789.0);
        assert!((place(origin() + to_world(p)) - p).mag() < 1e-6);
        assert!(hits(origin()).is_some() && hits(origin() + v3(0.0, 30.0, 0.0)).is_none());
    }
}
