//! The club's people (and its kea), built of lofted shapes each frame from
//! how they hold themselves: arms and legs reach for where the hands and
//! feet are, heads turn, eyes blink, and mouths move when they talk.
//!
//! A person stands at the origin facing +z, their left hand at +x.

use crate::glider::{Kind, Trick};
use crate::math::Vec3;
use crate::mesh::{v3, Mat, Mesh, Ring};
use crate::render::Rgb;

#[derive(Clone, Copy, PartialEq, Debug)]
#[allow(clippy::enum_variant_names)]
pub enum Hair {
    Bun,
    Tail,
    Beanie,
    Cap,
}

#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub skin: Rgb,
    pub hair: Rgb,
    pub style: Hair,
    pub hat: Rgb,
    pub beard: bool,
    pub glasses: bool,
    pub top: Rgb,
    /// A waistcoat or the bib of overalls over the top.
    pub over: Option<Rgb>,
    pub scarf: Option<Rgb>,
    pub trousers: Rgb,
    pub shoes: Rgb,
    /// Height against 1.75 m, and breadth.
    pub tall: f64,
    pub broad: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// Height of the hips; the feet stay on the floor.
    pub hips: f64,
    /// Radians forward from the hips.
    pub lean: f64,
    /// Left and right hands, and the feet, in the person's own space (for
    /// someone 1.75 m tall).
    pub hands: [Vec3; 2],
    pub feet: [Vec3; 2],
    /// The head: turned to its left, and nodded down.
    pub turn: f64,
    pub nod: f64,
    /// Mouth: 0 shut to 1 open; eyes: 1 open to 0 shut.
    pub mouth: f64,
    pub eyes: f64,
    pub smile: f64,
}

impl Default for Pose {
    fn default() -> Pose {
        Pose {
            hips: 0.93,
            lean: 0.02,
            hands: [v3(0.27, 0.80, 0.08), v3(-0.27, 0.80, 0.08)],
            feet: [v3(0.12, 0.0, 0.03), v3(-0.12, 0.0, 0.0)],
            turn: 0.0,
            nod: 0.0,
            mouth: 0.0,
            eyes: 1.0,
            smile: 0.5,
        }
    }
}

impl Pose {
    /// Sitting on a seat this high.
    pub fn sitting(seat: f64) -> Pose {
        Pose { hips: seat + 0.10, lean: 0.10, hands: [v3(0.17, seat + 0.30, 0.42), v3(-0.17, seat + 0.30, 0.42)], feet: [v3(0.13, 0.0, 0.46), v3(-0.13, 0.0, 0.40)], ..Pose::default() }
    }
}

/// The middle joint of a limb from a to b, bent toward `hint`.
fn joint(a: Vec3, b: Vec3, (l1, l2): (f64, f64), hint: Vec3) -> (Vec3, Vec3) {
    let to = b - a;
    let d = to.mag().clamp(0.05, (l1 + l2) * 0.999);
    let dir = to.normalize();
    let x = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let h = (l1 * l1 - x * x).max(0.0).sqrt();
    let side = (hint - dir * hint.dot(dir)).normalize();
    (a + dir * x + side * h, a + dir * d)
}

fn shade(c: Rgb, k: f32) -> Rgb {
    c.map(|x| x * k)
}

fn smooth(e0: f64, e1: f64, x: f64) -> f64 {
    crate::terrain::smooth(e0, e1, x)
}

/// A person as triangles.
pub fn person(look: &Look, pose: &Pose) -> Mesh {
    let mut m = Mesh::default();
    let b = look.broad;
    let hip = v3(0.0, pose.hips, 0.0);
    let (ls, lc) = pose.lean.sin_cos();
    let up = v3(0.0, lc, ls);
    let front = v3(0.0, -ls, lc);
    let side = v3(1.0, 0.0, 0.0);
    // the trunk, hips to neck
    let trunk = [(-0.09, 0.130, 0.100, 0.0), (-0.05, 0.160, 0.118, 0.0), (0.0, 0.166, 0.121, 0.0), (0.001, 0.172, 0.126, 0.0), (0.02, 0.168, 0.122, 0.0), (0.12, 0.152, 0.112, 0.004), (0.24, 0.165, 0.122, 0.010), (0.34, 0.184, 0.124, 0.008), (0.405, 0.192, 0.112, 0.0), (0.445, 0.165, 0.098, -0.004), (0.475, 0.105, 0.080, -0.008), (0.51, 0.064, 0.064, -0.004)];
    let rings: Vec<Ring> = trunk.iter().map(|&(y, w, d, z)| Ring { c: hip + up * y + front * z, u: side * (w * b), v: front * (d * (0.5 + 0.5 * b)) }).collect();
    let cols: Vec<Rgb> = trunk.iter().map(|t| if t.0 <= 0.0 { look.trousers } else { look.top }).collect();
    m.loft(&rings, 18, &cols, Mat::Plain);
    if let Some(c) = look.over {
        // over the chest and back, open under the arms and at the neck
        let rings: Vec<Ring> = trunk[4..9].iter().map(|&(y, w, d, z)| Ring { c: hip + up * (y * 0.97) + front * z, u: side * (w * b * 0.93), v: front * (d * (0.5 + 0.5 * b) + 0.014) }).collect();
        m.loft(&rings, 18, &[c], Mat::Plain);
        for s in [-1.0, 1.0] {
            let p = |y: f64, z: f64| hip + up * y + front * z + side * (0.075 * s);
            m.tube(&[(p(0.36, 0.135), 0.017), (p(0.455, 0.09), 0.017), (p(0.475, 0.0), 0.017), (p(0.44, -0.09), 0.017), (p(0.34, -0.125), 0.017)], 6, c, Mat::Plain);
        }
    }
    if let Some(c) = look.scarf {
        let ring: Vec<(Vec3, f64)> = (0..=10)
            .map(|i| {
                let a = i as f64 / 10.0 * std::f64::consts::TAU;
                (hip + up * (0.50 + 0.012 * a.sin()) + side * (0.076 * a.sin()) + front * (0.078 * a.cos()), 0.027)
            })
            .collect();
        m.tube(&ring, 7, c, Mat::Plain);
        m.tube(&[(hip + up * 0.49 + front * 0.09 + side * 0.02, 0.028), (hip + up * 0.38 + front * 0.142 + side * 0.035, 0.03), (hip + up * 0.27 + front * 0.142 + side * 0.03, 0.026)], 7, shade(c, 0.9), Mat::Plain);
    }
    // legs
    for (i, s) in [1.0, -1.0].into_iter().enumerate() {
        let top = hip + side * (0.088 * s * b) + up * -0.03;
        let ankle = pose.feet[i] + v3(0.0, 0.085, 0.0);
        let (knee, ankle) = joint(top, ankle, (0.43, 0.43), v3(0.12 * s, 0.25, 1.0));
        let r = 0.5 + 0.5 * b;
        m.tube(&[(top, 0.086 * r), (top + (knee - top) * 0.5, 0.074 * r), (knee - (knee - top) * 0.08, 0.059 * r), (knee + (ankle - knee) * 0.08, 0.057 * r), (knee + (ankle - knee) * 0.45, 0.055 * r), (ankle, 0.047 * r)], 10, look.trousers, Mat::Plain);
        let f = v3(0.12 * s, 0.0, 1.0).normalize();
        let w = v3(f.z, 0.0, -f.x);
        let toe = |y: f64, z: f64, hw: f64, hh: f64| Ring { c: ankle + v3(0.0, y - 0.085, 0.0) + f * z, u: w * hw, v: v3(0.0, hh, 0.0) };
        m.loft(&[toe(0.045, -0.075, 0.018, 0.022), toe(0.05, -0.055, 0.038, 0.046), toe(0.055, 0.0, 0.043, 0.052), toe(0.045, 0.08, 0.047, 0.042), toe(0.034, 0.15, 0.045, 0.03), toe(0.028, 0.19, 0.022, 0.018)], 10, &[look.shoes], Mat::Plain);
    }
    // arms
    for (i, s) in [1.0, -1.0].into_iter().enumerate() {
        let top = hip + up * 0.405 + side * (0.158 * s * b);
        let (elbow, wrist) = joint(top, pose.hands[i], (0.285, 0.25), v3(0.75 * s, -0.8, -0.75));
        let r = 0.45 + 0.55 * b;
        m.tube(&[(top, 0.056 * r), (top + (elbow - top) * 0.25, 0.054 * r), (top + (elbow - top) * 0.6, 0.047 * r), (elbow - (elbow - top) * 0.1, 0.043 * r), (elbow + (wrist - elbow) * 0.1, 0.042 * r), (elbow + (wrist - elbow) * 0.9, 0.034 * r)], 10, look.top, Mat::Plain);
        // the cuff, the palm and its fingers, and a thumb
        let d = (wrist - elbow).normalize();
        let across = v3(0.0, 1.0, 0.0).cross(d).normalize();
        let back = d.cross(across);
        m.tube(&[(wrist - d * 0.02, 0.024), (wrist + d * 0.015, 0.024)], 8, look.skin, Mat::Plain);
        let ring = |z: f64, a: f64, c: f64, drop: f64| Ring { c: wrist + d * z - back * drop, u: across * a, v: back * c };
        m.loft(&[ring(0.0, 0.024, 0.018, 0.0), ring(0.03, 0.038, 0.019, 0.0), ring(0.07, 0.041, 0.017, 0.002), ring(0.11, 0.035, 0.013, 0.010), ring(0.14, 0.018, 0.008, 0.02)], 10, &[look.skin], Mat::Plain);
        let inner = across * -s;
        m.tube(&[(wrist + d * 0.02 + inner * 0.022, 0.013), (wrist + d * 0.06 + inner * 0.05, 0.012), (wrist + d * 0.085 + inner * 0.05, 0.010)], 6, look.skin, Mat::Plain);
    }
    head(&mut m, look, pose, hip + up * 0.50, up);
    // to the person's own height
    for v in &mut m.v {
        v.p = v.p * look.tall;
    }
    m
}

fn head(m: &mut Mesh, look: &Look, pose: &Pose, neck: Vec3, up: Vec3) {
    // the head's own axes: hx to its left, hy up, hz where it looks
    let (ts, tc) = pose.turn.sin_cos();
    let (ns, nc) = pose.nod.sin_cos();
    let hz = v3(ts * nc, -ns, tc * nc);
    let hx = v3(tc, 0.0, -ts);
    let hy = hz.cross(hx);
    let mid = neck + (up * 0.55 + hy * 0.45).normalize() * 0.185 + hz * 0.018;
    // heads a little large and round read better at this size
    let (hx, hy, hz) = (hx * 1.16, hy * 1.05, hz * 1.08);
    let at = |x: f64, y: f64, z: f64| mid + hx * x + hy * y + hz * z;
    let skin = look.skin;
    m.tube(&[(neck - up * 0.03, 0.058), (neck + up * 0.05, 0.053), (at(0.0, -0.075, -0.018), 0.055)], 10, skin, Mat::Plain);
    // jaw to crown
    let open = pose.mouth * 0.012;
    let rows = [(-0.123 - open, 0.018, 0.022, 0.040), (-0.116 - open, 0.036, 0.042, 0.032), (-0.092 - open * 0.8, 0.054, 0.068, 0.017), (-0.055, 0.066, 0.086, 0.004), (-0.015, 0.0725, 0.093, -0.002), (0.03, 0.0755, 0.097, -0.004), (0.07, 0.071, 0.092, -0.006), (0.10, 0.056, 0.074, -0.009), (0.122, 0.032, 0.043, -0.012), (0.130, 0.010, 0.014, -0.012)];
    let rings: Vec<Ring> = rows.iter().map(|&(y, w, d, z)| Ring { c: at(0.0, y, z), u: hx * w, v: hz * d }).collect();
    m.loft(&rings, 20, &[skin], Mat::Plain);
    // nose, ears
    m.loft(
        &[Ring { c: at(0.0, 0.022, 0.090), u: hx * 0.007, v: hz * 0.006 }, Ring { c: at(0.0, -0.005, 0.097), u: hx * 0.010, v: hz * 0.011 }, Ring { c: at(0.0, -0.026, 0.100), u: hx * 0.016, v: hz * 0.016 }, Ring { c: at(0.0, -0.036, 0.094), u: hx * 0.012, v: hz * 0.010 }],
        8,
        &[shade(skin, 1.03)],
        Mat::Plain,
    );
    for s in [-1.0, 1.0] {
        m.blob(at(0.076 * s, -0.008, -0.008), hx * 0.010, hy * 0.030, hz * 0.018, (8, 6), shade(skin, 0.92), Mat::Plain, &|_| 1.0);
        // eyes, and the lid coming down over them
        let e = pose.eyes.clamp(0.0, 1.0);
        let (ex, ey, ez) = (0.030 * s, 0.014, 0.0815);
        m.blob(at(ex, ey, ez), hx * 0.0150, hy * (0.0095 * e + 0.0005), hz * 0.0095, (10, 6), [0.75, 0.75, 0.73], Mat::Gloss, &|_| 1.0);
        if e > 0.3 {
            m.blob(at(ex - 0.001 * s, ey, ez + 0.0062), hx * 0.0072, hy * (0.0078 * e), hz * 0.0050, (8, 6), [0.035, 0.022, 0.014], Mat::Gloss, &|_| 1.0);
        }
        m.tube(&[(at(ex - 0.016 * s, ey - 0.002 + 0.011 * e, ez + 0.004), 0.0028), (at(ex, ey + 0.003 + 0.010 * e, ez + 0.0075), 0.0032), (at(ex + 0.016 * s, ey - 0.002 + 0.010 * e, ez), 0.0028)], 5, shade(skin, 0.55), Mat::Plain);
        let brow = if look.style == Hair::Beanie || look.style == Hair::Cap { shade(look.hair, 0.9) } else { shade(look.hair, 0.75) };
        m.tube(&[(at(0.012 * s, 0.039, 0.089), 0.0040), (at(0.030 * s, 0.045, 0.085), 0.0046), (at(0.049 * s, 0.038, 0.072), 0.0032)], 5, brow, Mat::Plain);
        if look.glasses {
            let ring: Vec<(Vec3, f64)> = (0..=12)
                .map(|i| {
                    let a = i as f64 / 12.0 * std::f64::consts::TAU;
                    (at(0.031 * s + 0.024 * a.cos(), 0.010 + 0.021 * a.sin(), 0.102 - 0.010 * (a.cos() * s).max(0.0)), 0.0025)
                })
                .collect();
            m.tube(&ring, 5, [0.05, 0.045, 0.05], Mat::Plain);
            m.tube(&[(at(0.055 * s, 0.014, 0.092), 0.0022), (at(0.078 * s, 0.012, 0.0), 0.0022)], 5, [0.05, 0.045, 0.05], Mat::Plain);
        }
    }
    if look.glasses {
        m.tube(&[(at(-0.008, 0.014, 0.106), 0.0025), (at(0.008, 0.014, 0.106), 0.0025)], 5, [0.05, 0.045, 0.05], Mat::Plain);
    }
    // the mouth: a line that smiles, and opens to talk
    let lip = [skin[0] * 0.72, skin[1] * 0.50, skin[2] * 0.48];
    let k = 0.009 * pose.smile;
    m.tube(&[(at(-0.024, -0.063 + k, 0.079), 0.0026), (at(-0.010, -0.066, 0.0885), 0.0036), (at(0.010, -0.066, 0.0885), 0.0036), (at(0.024, -0.063 + k, 0.079), 0.0026)], 6, lip, Mat::Plain);
    if pose.mouth > 0.05 {
        let h = 0.003 + 0.010 * pose.mouth;
        m.blob(at(0.0, -0.067 - h * 0.7, 0.083), hx * 0.016, hy * h, hz * 0.007, (10, 6), [0.09, 0.015, 0.015], Mat::Plain, &|_| 1.0);
        m.tube(&[(at(-0.016, -0.069 - h * 1.3, 0.080), 0.0030), (at(0.0, -0.071 - h * 1.7, 0.0865), 0.0040), (at(0.016, -0.069 - h * 1.3, 0.080), 0.0030)], 6, lip, Mat::Plain);
    }

    // hair: a shell a little outside the skull that dives under the skin
    // where the face is
    let hair = look.hair;
    let face = move |line: f64, sides: f64| {
        move |d: Vec3| {
            // d: the direction from the head's middle, z forward
            let fore = smooth(0.05, 0.30, d.z);
            let low = smooth(line + 0.10, line - 0.02, d.y);
            let under = smooth(sides + 0.08, sides - 0.06, d.y) * smooth(-0.45, -0.05, d.z);
            let nape = smooth(-0.62, -0.78, d.y);
            1.0 - 0.22 * (fore * low).max(under).max(nape)
        }
    };
    let shell = |m: &mut Mesh, puff: f64, line: f64, sides: f64| {
        m.blob(at(0.0, 0.020, -0.012), hx * (0.085 * puff), hy * (0.120 * puff), hz * (0.108 * puff), (26, 18), hair, Mat::Plain, &face(line, sides));
    };
    match look.style {
        Hair::Bun => {
            shell(m, 1.08, 0.30, -0.10);
            m.blob(at(0.0, 0.148, -0.060), hx * 0.044, hy * 0.040, hz * 0.044, (12, 8), shade(hair, 0.92), Mat::Plain, &|_| 1.0);
        }
        Hair::Tail => {
            shell(m, 1.05, 0.31, -0.08);
            m.tube(&[(at(0.0, 0.035, -0.112), 0.022), (at(0.0, 0.02, -0.150), 0.033), (at(0.005, -0.06, -0.165), 0.031), (at(0.01, -0.15, -0.150), 0.020), (at(0.01, -0.19, -0.142), 0.010)], 9, shade(hair, 0.95), Mat::Plain);
        }
        Hair::Beanie | Hair::Cap => {
            shell(m, 0.97, 0.35, -0.15);
            let hat = look.hat;
            let r = |y: f64, k: f64| Ring { c: at(0.0, y, -0.010), u: hx * (0.090 * k), v: hz * (0.112 * k) };
            if look.style == Hair::Beanie {
                m.loft(&[r(0.048, 0.98), r(0.052, 1.06), r(0.078, 1.05), r(0.082, 0.98)], 20, &[shade(hat, 0.8)], Mat::Plain);
                m.loft(&[r(0.078, 0.99), r(0.105, 0.93), r(0.135, 0.74), r(0.155, 0.45), r(0.163, 0.12)], 20, &[hat], Mat::Plain);
                m.blob(at(0.0, 0.178, -0.010), hx * 0.024, hy * 0.024, hz * 0.024, (10, 8), shade(hat, 1.25), Mat::Plain, &|_| 1.0);
            } else {
                m.loft(&[r(0.055, 1.0), r(0.085, 0.99), r(0.118, 0.83), r(0.138, 0.52), r(0.146, 0.1)], 20, &[hat], Mat::Plain);
                let b = |z: f64, w: f64, y: f64| Ring { c: at(0.0, y, z), u: hx * w, v: hy * 0.005 };
                m.loft(&[b(0.070, 0.074, 0.060), b(0.110, 0.072, 0.057), b(0.145, 0.058, 0.050), b(0.165, 0.030, 0.045)], 12, &[shade(hat, 0.8)], Mat::Plain);
            }
        }
    }
    if look.beard {
        // the same trick the other way up: out only round the jaw
        let f = |d: Vec3| 1.0 - 0.25 * smooth(-0.40, -0.18, d.y).max(smooth(0.10, -0.25, d.z)).max(smooth(0.20, 0.05, d.x.abs()) * smooth(-0.66, -0.60, d.y) * smooth(0.5, 0.7, d.z));
        m.blob(at(0.0, -0.012, 0.003), hx * 0.081, hy * 0.135, hz * 0.104, (26, 20), hair, Mat::Plain, &f);
        for s in [-1.0, 1.0] {
            m.tube(&[(at(0.003 * s, -0.050, 0.097), 0.0065), (at(0.020 * s, -0.054, 0.090), 0.0070), (at(0.036 * s, -0.067, 0.074), 0.0045)], 6, shade(hair, 1.05), Mat::Plain);
        }
    }
}

/// A kea, the mountain parrot, on its feet at the origin facing +z. `bend`
/// 0 to 1 reaches down with its beak; `turn` and `tilt` are its head's.
pub fn kea(turn: f64, tilt: f64, bend: f64, flap: f64) -> Mesh {
    let mut m = Mesh::default();
    let green = [0.19, 0.21, 0.055];
    let dark = [0.10, 0.125, 0.045];
    let slate = [0.05, 0.05, 0.055];
    let (bs, bc) = (0.75 + bend * 0.75f64).sin_cos();
    // the body's long axis, tail to neck, leaning forward
    let long = v3(0.0, bc, bs);
    let back = v3(0.0, bs, -bc);
    let x = v3(1.0, 0.0, 0.0);
    let mid = v3(0.0, 0.175, 0.0);
    let ring = |a: f64, w: f64, d: f64, o: f64| Ring { c: mid + long * a + back * o, u: x * w, v: back * d };
    m.loft(&[ring(-0.32, 0.018, 0.005, 0.0), ring(-0.30, 0.032, 0.008, 0.0), ring(-0.17, 0.034, 0.016, 0.005), ring(-0.10, 0.058, 0.046, 0.0), ring(0.0, 0.074, 0.070, 0.0), ring(0.08, 0.066, 0.062, 0.0), ring(0.15, 0.042, 0.042, 0.004), ring(0.18, 0.036, 0.036, 0.008)], 14, &[dark, dark, dark, green, green, green, green, green], Mat::Plain);
    for s in [-1.0, 1.0] {
        let shoulder = mid + long * 0.07 + x * (0.060 * s) + back * 0.015;
        let (fs, fc) = (flap * 1.5).sin_cos();
        let out = x * (s * fs) + long * (-fc);
        let wide = long * -fs + x * (-0.12 * s * fc) + back * (0.4 * fc);
        let r = |a: f64, w: f64| Ring { c: shoulder + out * a, u: wide.normalize() * w, v: back.cross(out).cross(out).normalize() * 0.012 };
        m.loft(&[r(0.0, 0.040), r(0.08, 0.052), r(0.17, 0.046), r(0.24, 0.018)], 10, &[green, green, dark, slate], Mat::Plain);
        if flap > 0.1 {
            let q = |a: f64, w: f64| shoulder + out * a + wide.normalize() * w - back * 0.014;
            m.quad([q(0.02, -0.03), q(0.15, -0.035), q(0.15, 0.03), q(0.02, 0.03)], [0.75, 0.17, 0.02], Mat::Plain);
        }
        let hip = mid - long * 0.03 + x * (0.032 * s) - v3(0.0, 0.05, 0.0);
        let foot = v3(0.035 * s, 0.008, 0.01);
        m.tube(&[(hip, 0.024), (hip + (foot - hip) * 0.55, 0.013), (foot, 0.008)], 7, slate, Mat::Plain);
        for t in [-0.35, 0.0, 0.35f64] {
            m.tube(&[(foot, 0.006), (foot + v3(t.sin() * 0.05, -0.002, t.cos() * 0.05), 0.005)], 5, slate, Mat::Plain);
        }
    }
    // the head, that tilts as they do
    let top = mid + long * 0.225 + back * 0.012;
    let (ts, tc) = turn.sin_cos();
    let hz = v3(ts, -0.12 - bend * 0.9, tc).normalize();
    let hx0 = v3(tc, 0.0, -ts);
    let hy0 = hz.cross(hx0);
    let (rs, rc) = tilt.sin_cos();
    let (hx, hy) = (hx0 * rc + hy0 * rs, hy0 * rc - hx0 * rs);
    m.blob(top, hx * 0.040, hy * 0.043, hz * 0.050, (12, 9), green, Mat::Plain, &|_| 1.0);
    m.tube(&[(top + hz * 0.042 + hy * 0.008, 0.017), (top + hz * 0.070 + hy * 0.004, 0.013), (top + hz * 0.092 - hy * 0.012, 0.008), (top + hz * 0.100 - hy * 0.032, 0.003)], 8, slate, Mat::Gloss);
    m.tube(&[(top + hz * 0.040 - hy * 0.014, 0.012), (top + hz * 0.066 - hy * 0.018, 0.006)], 7, slate, Mat::Plain);
    for s in [-1.0, 1.0] {
        let e = top + hz * 0.022 + hx * (0.034 * s) + hy * 0.010;
        m.blob(e, hx * 0.006, hy * 0.010, hz * 0.010, (8, 6), [0.55, 0.40, 0.05], Mat::Gloss, &|_| 1.0);
        m.blob(e + hx * (0.0035 * s), hx * 0.005, hy * 0.007, hz * 0.007, (8, 6), [0.01, 0.01, 0.01], Mat::Gloss, &|_| 1.0);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limbs_reach_and_do_not_stretch() {
        let (a, b) = (v3(0.0, 1.0, 0.0), v3(0.3, 0.8, 0.2));
        let (j, e) = joint(a, b, (0.28, 0.25), v3(0.0, -1.0, 0.0));
        assert!((e - b).mag() < 1e-9 && ((j - a).mag() - 0.28).abs() < 1e-9 && ((e - j).mag() - 0.25).abs() < 1e-9);
        let (j, e) = joint(a, v3(0.0, -3.0, 0.0), (0.28, 0.25), v3(1.0, 0.0, 0.0));
        assert!(((j - a).mag() - 0.28).abs() < 1e-6 && ((e - a).mag() - 0.53).abs() < 1e-3, "an arm stretched");
    }
}

/// Someone flying a wingsuit: head at +z, right hand at +x, belly down.
/// In a trick the arms and legs draw in, and open again out of it.
pub fn wingsuit(trick: Option<(Trick, f64)>) -> Mesh {
    const ORANGE: Rgb = [0.86, 0.26, 0.03];
    const DARK: Rgb = [0.045, 0.05, 0.075];
    const STRIPE: Rgb = [0.85, 0.80, 0.70];
    let tuck = trick.map_or(0.0, |(_, p)| (p * std::f64::consts::PI).sin().powf(0.7));
    let flip = trick.is_some_and(|(k, _)| k.kind() == Kind::Flip);
    let open = 1.0 - tuck * if flip { 0.45 } else { 0.6 };
    // the knees come up in a flip
    let bend = if flip { tuck } else { 0.0 };
    let mut m = Mesh::default();
    let ring = |z: f64, y: f64, w: f64, h: f64| Ring { c: v3(0.0, y, z), u: v3(w, 0.0, 0.0), v: v3(0.0, h, 0.0) };
    m.loft(&[ring(-0.12, 0.0, 0.10, 0.08), ring(0.0, 0.0, 0.18, 0.125), ring(0.25, 0.01, 0.175, 0.125), ring(0.48, 0.02, 0.215, 0.13), ring(0.60, 0.02, 0.17, 0.11), ring(0.68, 0.03, 0.07, 0.07)], 14, &[DARK, ORANGE, ORANGE, ORANGE], Mat::Plain);
    // the parachute's pack, and the helmet with its visor
    m.ball(v3(0.0, 0.15, 0.30), v3(0.15, 0.085, 0.24), DARK, Mat::Plain);
    m.ball(v3(0.0, 0.06, 0.82), v3(0.125, 0.13, 0.15), STRIPE, Mat::Gloss);
    m.ball(v3(0.0, 0.02, 0.875), v3(0.10, 0.085, 0.115), DARK, Mat::Gloss);
    for s in [-1.0, 1.0] {
        let shoulder = v3(0.19 * s, 0.02, 0.52);
        let hand = v3(s * (0.24 + 0.72 * open), -0.03, 0.30 - 0.25 * (1.0 - open));
        let hip = v3(0.10 * s, 0.0, -0.05);
        let knee = v3(s * (0.13 + 0.10 * open), -0.38 * bend, -0.46 + 0.36 * bend);
        let foot = v3(s * (0.12 + 0.28 * open), -0.30 * bend, -0.92 + 0.34 * bend);
        m.tube(&[(shoulder, 0.075), (shoulder + (hand - shoulder) * 0.5, 0.058), (hand, 0.042)], 8, ORANGE, Mat::Plain);
        m.ball(hand + v3(0.03 * s, 0.0, 0.0), v3(0.06, 0.03, 0.045), DARK, Mat::Plain);
        m.tube(&[(hip, 0.10), (knee, 0.075), (foot, 0.055)], 8, DARK, Mat::Plain);
        m.ball(foot + v3(0.0, -0.03, -0.05), v3(0.05, 0.05, 0.11), STRIPE, Mat::Plain);
        // the wing from arm to knee, a little full of air, with a stripe
        let edge = v3(s * (0.20 + 0.34 * open), 0.05, -0.22);
        let side = v3(0.17 * s, 0.0, 0.05);
        let mid = (hand + edge) * 0.5 + v3(0.0, 0.05, 0.0);
        m.flat([shoulder, hand, mid], ORANGE, Mat::Plain);
        m.flat([shoulder, mid, side], ORANGE, Mat::Plain);
        m.flat([side, mid, edge], STRIPE, Mat::Plain);
        m.flat([side, edge, knee], DARK, Mat::Plain);
        // half the wing between the legs
        m.flat([v3(0.0, 0.0, -0.10), knee, foot], ORANGE, Mat::Plain);
        m.flat([v3(0.0, 0.0, -0.10), foot, v3(0.0, foot.y + 0.04, foot.z + 0.10)], ORANGE, Mat::Plain);
    }
    m
}
