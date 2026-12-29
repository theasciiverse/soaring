//! The wingsuit's jumps. The first is the gorge (`terrain::gorge`); the other
//! two are for tricks, each on a mountain of its own west of the main range
//! (well clear of its east face, where the gliders' courses are):
//!
//! - **The Needles**: a steep bowl full of rock spires, flown as a slalom,
//!   with stone arches to go through.
//! - **The Steps**: a stair of cliffs, skimming each edge as it drops away.
//!
//! Both have trick gates: rings that ask for a roll or a flip.

use std::f64::consts::PI;

use crate::air::{wrap_delta, Air};
use crate::course::{Course, Ring};
use crate::glider::{Controls, Craft, Glider, Kind, State, G};
use crate::math::Vec3;
use crate::mesh::{Mat, Mesh};
use crate::terrain::{hash, smooth, vnoise, Terrain};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Line {
    #[default]
    Gorge,
    Needles,
    Steps,
}

/// A mountain built for a jump: its line starts at (x, z), `h` metres up, and
/// runs west, falling `fall` for each metre.
struct Spur {
    x: f64,
    z: f64,
    h: f64,
    fall: f64,
    len: f64,
    /// How high the summit stands over the line's start.
    head: f64,
    /// Half the width of the bowl's floor, how wide its walls are, how high.
    half: f64,
    wall: f64,
    top: f64,
}

const NEEDLES: Spur = Spur { x: 5500.0, z: 10700.0, h: 2350.0, fall: 0.335, len: 3300.0, head: 185.0, half: 105.0, wall: 110.0, top: 150.0 };
const STEPS: Spur = Spur { x: 5400.0, z: 14300.0, h: 2300.0, fall: 0.33, len: 3300.0, head: 290.0, half: 75.0, wall: 90.0, top: 190.0 };

/// The first spire's place along the line, how far apart they are, how many.
const SPIRES: (f64, f64, usize) = (640.0, 440.0, 5);
/// How far the line swings to either side of the middle to round them.
const SWING: f64 = 20.0;
/// From one cliff's edge to the next, and where in that the edge is.
const STEP: f64 = 440.0;
const EDGE: f64 = 0.84;

/// How far the line's middle is off straight, `s` metres along it.
fn bend(line: Line, s: f64) -> f64 {
    match line {
        Line::Needles => 130.0 * (s / 900.0).sin(),
        _ => 150.0 * (s / 430.0).sin(),
    }
}

/// The slalom: to one side at each spire, and across between them.
fn weave(line: Line, s: f64) -> f64 {
    if line != Line::Needles {
        return 0.0;
    }
    let (first, step, n) = SPIRES;
    let end = first + step * (n - 1) as f64;
    SWING * ((s - first) / step * PI).cos() * smooth(first - step, first, s) * smooth(end + step, end, s)
}

fn spur(line: Line) -> &'static Spur {
    if line == Line::Needles { &NEEDLES } else { &STEPS }
}

/// The world's (x, z) for a point `s` along a line and `d` to the side.
fn at(line: Line, s: f64, d: f64) -> (f64, f64) {
    let p = spur(line);
    (p.x - s, p.z + bend(line, s) + d)
}

/// The floor's height along a line, before any rubble; the cliffs as
/// `sharp` as asked, 0 for none.
fn floor(line: Line, s: f64, sharp: f64) -> f64 {
    let p = spur(line);
    if s < 0.0 {
        // a sheer headwall under a flat summit
        return p.h + (-s * 3.0).min(p.head);
    }
    let along = if line == Line::Steps {
        let k = (s / STEP).floor();
        let u = s / STEP - k;
        let g = if u < EDGE { 0.14 * u / EDGE } else { 0.14 + 0.86 * smooth(EDGE, 1.0, u) };
        s + ((k + g) * STEP - s) * sharp
    } else {
        s
    };
    (p.h - along * p.fall - 900.0 * smooth(p.len - 800.0, p.len, s)).max(485.0)
}

/// The spires standing in the bowl at (s, d): how much higher they make it.
fn spires(s: f64, d: f64) -> f64 {
    let (first, step, n) = SPIRES;
    let mut up: f64 = 0.0;
    let mut stand = |cs: f64, cd: f64, high: f64, r: f64| {
        let q = ((s - cs).powi(2) + (d - cd).powi(2)).sqrt();
        up = up.max(high * smooth(r, r * 0.22, q));
    };
    for i in 0..n {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let cs = first + step * i as f64;
        // the one to round, and two for show nearer the walls
        stand(cs, -side * 48.0, 165.0, 46.0);
        stand(cs + 120.0, side * 112.0, 130.0 + 60.0 * hash(i as i64, 5, 77), 44.0);
        stand(cs + 200.0, -side * 125.0, 110.0 + 70.0 * hash(i as i64, 6, 77), 40.0);
    }
    up
}

/// Raise the two mountains out of the land: the new height from the old.
pub fn raise(x: f64, z: f64, h: f64) -> f64 {
    let mut h = h;
    for line in [Line::Needles, Line::Steps] {
        let p = spur(line);
        let s = p.x - x;
        if !(-1500.0..p.len).contains(&s) {
            continue;
        }
        let d = z - p.z - bend(line, s);
        if d.abs() > 1500.0 {
            continue;
        }
        let wide = smooth(p.len - 1100.0, p.len, s) * 120.0;
        // (behind the summit it falls away all round)
        let back = (-300.0 - s).max(0.0);
        let (half, a) = (p.half + wide, d.abs().hypot(back));
        let rim = half + p.wall + wide;
        let top = p.top * smooth(-160.0, 0.0, s) * (1.0 + 0.3 * (s / 510.0).sin());
        let rough = 6.0 * vnoise(x / 40.0, z / 40.0, 1 << 20, 95) + 30.0 * vnoise(x / 150.0, z / 90.0, 1 << 20, 94);
        let f = floor(line, s, smooth(rim + 350.0, rim, a));
        let up = if line == Line::Needles { spires(s, d) } else { 0.0 };
        let target = if a < half {
            f + rough * 0.2 + up
        } else if a < rim {
            f + top * ((a - half) / (rim - half)).powf(1.4) + rough * smooth(half, rim, a).max(0.2) + up
        } else {
            f + top + rough + 90.0 * smooth(rim, rim + 200.0, a) * (vnoise(x / 260.0, z / 200.0, 1 << 20, 93) - 0.5) - (f + top - 380.0) * smooth(rim, 1480.0, a).powf(1.15)
        };
        let open = smooth(p.len, p.len - 300.0, s) * smooth(-1500.0, -1200.0, s);
        let new = if a < rim && back == 0.0 { target } else { h.max(target) };
        h += (new - h) * open;
    }
    h
}

/// An arch of stone over the line, round a ring's middle.
pub struct Arch {
    /// Its middle line from foot to foot, and how thick it is there.
    path: Vec<(Vec3, f64)>,
}

impl Arch {
    fn over(t: &Terrain, c: Vec3, n: Vec3) -> Arch {
        let right = Vec3::new(n.z, 0.0, -n.x);
        let foot = |side: f64, out: f64| {
            let p = c + right * (side * out);
            Vec3::new(p.x, t.height(p.x, p.z) - 8.0, p.z)
        };
        let mut path = vec![(foot(-1.0, 66.0), 13.0)];
        for i in 0..=14 {
            let a = PI * (1.0 - i as f64 / 14.0);
            let thick = 6.0 + 3.0 * a.cos().abs() + 2.0 * hash(i, c.x as i64, 78);
            path.push((c + right * (58.0 * a.cos()) + Vec3::new(0.0, 52.0 * a.sin() - 4.0, 0.0), thick));
        }
        path.push((foot(1.0, 66.0), 13.0));
        Arch { path }
    }

    /// Has something at `p` flown into the stone?
    pub fn hits(&self, p: Vec3) -> bool {
        self.path.windows(2).any(|w| {
            let to = |q: Vec3| Vec3::new(wrap_delta(p.x, q.x), q.y - p.y, wrap_delta(p.z, q.z));
            let (a, b) = (to(w[0].0), to(w[1].0));
            let ab = b - a;
            let k = (-a.dot(ab) / ab.mag2().max(1e-9)).clamp(0.0, 1.0);
            (a + ab * k).mag() < w[0].1 + (w[1].1 - w[0].1) * k
        })
    }
}

/// The arches as one mesh, measured from `from`.
pub fn stone(arches: &[Arch], from: Vec3) -> Mesh {
    let mut m = Mesh::default();
    for a in arches {
        // finer along its length than the path, for the rock to be rough
        let mut path = Vec::new();
        for w in a.path.windows(2) {
            let n = ((w[1].0 - w[0].0).mag() / 3.5).ceil().max(1.0) as usize;
            for i in 0..n {
                let k = i as f64 / n as f64;
                path.push((w[0].0 + (w[1].0 - w[0].0) * k - from, w[0].1 + (w[1].1 - w[0].1) * k));
            }
        }
        path.push((a.path[a.path.len() - 1].0 - from, 13.0));
        m.tube(&path, 20, [0.36, 0.34, 0.31], Mat::Rock);
    }
    for v in &mut m.v {
        let p = v.p + from;
        let k = |f: f64, seed: u64| vnoise((p.x + 0.8 * p.y) / f, (p.z - 0.8 * p.y) / f, 1 << 20, seed) - 0.55;
        v.p = v.p + v.n * (5.0 * k(9.0, 79) + 2.4 * k(3.5, 80));
    }
    m
}

/// Lay a trick line: its rings where a suit flown for them gets to.
pub fn course(line: Line, t: &Terrain, air: &Air) -> Course {
    let p = spur(line);
    let ground = |s: f64| {
        let (x, z) = at(line, s, 0.0);
        t.height(x, z)
    };
    // the brink of the summit, and a running jump off it
    let mut s = -600.0;
    while s < 0.0 && ground(s + 30.0) > ground(s) - 15.0 {
        s += 5.0;
    }
    let top = ground(s);
    s += 28.0;
    let (x, z) = at(line, s, 0.0);
    let (tx, tz) = at(line, 200.0, 0.0);
    let start = (Vec3::new(x, top + 10.0, z), (tx - x).atan2(tz - z));

    // where the rings go: how far along, how far aside, what they ask
    let (roll, flip) = (Some(Kind::Roll), Some(Kind::Flip));
    let mut plan: Vec<(f64, Option<Kind>, bool)> = Vec::new();
    if line == Line::Needles {
        plan.push((200.0, None, false));
        plan.push((400.0, roll, false));
        for i in 0..SPIRES.2 {
            let here = SPIRES.0 + SPIRES.1 * i as f64;
            plan.push((here, if i % 3 == 2 { flip } else { None }, false));
            if i + 1 < SPIRES.2 {
                // through the middle between two: arches and rolls by turns
                plan.push((here + SPIRES.1 * 0.5, if i % 2 == 0 { None } else { roll }, i % 2 == 0));
            }
        }
        plan.push((2640.0, flip, false));
    } else {
        plan.push((200.0, None, false));
        for k in 0..6 {
            let edge = (k as f64 + EDGE) * STEP;
            plan.push((edge, if k % 2 == 0 { flip } else { roll }, false));
            if k < 5 {
                plan.push((edge + STEP * 0.5, if k % 2 == 1 { flip } else { None }, k % 2 == 0));
            }
        }
    }
    let mut sim = Glider::new(Craft::Wingsuit, start.0, start.1);
    let mut time = 0.0;
    let (mut rings, mut gates, mut arches) = (Vec::new(), Vec::new(), Vec::new());
    let last = plan.len() - 1;
    // flown along the weaving line, looking a little ahead, as a good pilot
    // would; each ring where that takes the suit
    let dt = 1.0 / 60.0;
    'rings: for (i, (s, ask, arch)) in plan.into_iter().enumerate() {
        while p.x - sim.pos.x < s {
            // the bank the bend ahead needs, as the roll takes a moment,
            // and a little for being off the line or off its direction
            let here = p.x - sim.pos.x;
            let way = |s: f64| bend(line, s) + weave(line, s);
            let slope = |s: f64| (way(s + 5.0) - way(s - 5.0)) / 10.0;
            let ahead = here + 0.6 * sim.v;
            let curve = (slope(ahead + 10.0) - slope(ahead - 10.0)) / 20.0;
            let off = p.z + way(here + 20.0) - sim.pos.z - 20.0 * slope(here);
            let head = slope(here + 20.0).atan() + (off / 110.0).clamp(-0.4, 0.4);
            // (west is -90 degrees, and north, the side, to its right)
            let err = (head - PI / 2.0 - sim.yaw + PI).rem_euclid(2.0 * PI) - PI;
            let bank = ((sim.v * sim.v * curve / G).atan() + 1.8 * err).clamp(-0.85, 0.85);
            sim.update(dt, &Controls { roll: sim.roll_for(bank), pitch: 0.0, stick: 0.0, auto_level: false, brakes: false }, air, t, time);
            time += dt;
            if sim.state != State::Flying {
                log::warn!("{line:?}: the line ends in the ground at {:.0} m", p.x - sim.pos.x);
                break 'rings;
            }
        }
        let (c, n) = (sim.pos, sim.forward());
        rings.push(Ring { c, n, r: 30.0, leg: if i == 0 { 0 } else if i < last { 1 } else { 2 } });
        gates.push(ask);
        if arch {
            arches.push(Arch::over(t, c, n));
        }
    }
    let legs = vec![
        "Exit! Dive for speed.",
        if line == Line::Needles { "Round the needles. Violet asks for a roll, green for a flip." } else { "Skim the edges. Violet asks for a roll, green for a flip." },
        "Out over the valley: pull the canopy with p, then land.",
    ];
    log::debug!("{line:?}: exit at {:.0} m, {} rings, last at {:.0} m, spur {:.0} m long", start.0.y, rings.len(), rings.last().map_or(0.0, |r: &Ring| r.c.y), p.len);
    let mut c = Course::new(t, start, rings, legs, true);
    c.gates = gates;
    c.stone = stone(&arches, start.0);
    c.arches = arches;
    c
}
