//! A ring course through the home valley, laid to teach the air without
//! saying so: north along the valley, then along the main range's face
//! where the wind rises up the slope, then a spiral of rings climbing round
//! a thermal (and leaning with it in the wind), then a final glide home to
//! land on the club's strip.

use std::f64::consts::PI;

use crate::air::{wrap_delta, Air, Thermal};
use crate::math::Vec3;
use crate::terrain::{self, Terrain, AIRFIELD, AIRFIELD_H, SIZE, STRIP};

pub const RING_R: f64 = 28.0;
/// The glide the rings are laid on: metres forward for each metre down,
/// a little steeper than the glider's best, so they are easy to make.
const GLIDE: f64 = 22.0;

fn hdist(a: Vec3, b: Vec3) -> f64 {
    let dx = wrap_delta(a.x, b.x);
    let dz = wrap_delta(a.z, b.z);
    (dx * dx + dz * dz).sqrt()
}

#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub c: Vec3,
    /// Direction to fly through it.
    pub n: Vec3,
    pub r: f64,
    /// Which part of the course it belongs to, for the messages.
    pub leg: usize,
}

pub struct Course {
    pub rings: Vec<Ring>,
    pub next: usize,
    /// Rings flown past without going through.
    pub missed: usize,
    pub legs: Vec<&'static str>,
}

pub fn start() -> (Vec3, f64) {
    let ax = AIRFIELD.0 * SIZE;
    let az = AIRFIELD.1 * SIZE;
    (Vec3::new(ax, AIRFIELD_H + 850.0, az - STRIP.1 * 0.5), 0.0)
}

fn heading_vec(psi: f64) -> Vec3 {
    Vec3::new(psi.sin(), 0.0, psi.cos())
}

impl Course {
    /// Lay the course on this terrain, adding the thermal it needs.
    pub fn home_valley(t: &Terrain, air: &mut Air) -> Course {
        let mut rings = Vec::new();
        let (s, _) = start();
        let legs = vec![
            "North along the valley: fly through the gold rings.",
            "The wind climbs the range's face: ride it along the slope.",
            "A thermal: circle up with the rings. Bank and keep turning.",
            "Final glide: home to the club's strip, then land.",
        ];

        // 1: north along the valley, a gentle descent
        let mut p = s;
        for i in 1..=5 {
            p = Vec3::new(s.x - 60.0 * i as f64, s.y - 523.0 * i as f64 / GLIDE, s.z + 520.0 * i as f64);
            rings.push(Ring { c: p, n: heading_vec(-0.11), r: RING_R, leg: 0 });
        }

        // 2: west to the range, then south along its sunny valley face
        let v = (p.z + 1400.0) / SIZE;
        let crest = terrain::range_line(v) * SIZE;
        let ridge_y = p.y - 2600.0 / GLIDE;
        let face_x = |z: f64, y: f64| -> f64 {
            // the first point east of the crest where the slope is 110 m
            // below the ring
            let mut x = terrain::range_line(z / SIZE) * SIZE;
            while x < crest + 6000.0 && t.height(x, z) > y - 110.0 {
                x += 15.0;
            }
            x + 25.0
        };
        let turn_z = p.z + 1400.0;
        let fx = face_x(turn_z, ridge_y);
        let mut mid = Vec3::new(0.5 * (p.x + fx) + 200.0, 0.0, turn_z - 150.0);
        mid.y = p.y - hdist(p, mid) / GLIDE;
        let dir = Vec3::new(mid.x - p.x, 0.0, mid.z - p.z).normalize();
        rings.push(Ring { c: mid, n: dir, r: RING_R, leg: 1 });
        // along the face: from each ring, look ahead in a fan and take the
        // point where the wind rises best at that height, with a clear line
        // to it; stop early rather than lay a ring in sinking air
        // start the search just off the face, heading in toward it
        let mut pos = Vec3::new(fx + 500.0, ridge_y, turn_z + 400.0);
        let mut heading = PI + 0.6;
        let mut y = ridge_y;
        for i in 0..7 {
            let mut best: Option<(Vec3, f64, f64)> = None;
            for da in -6i32..=6 {
                let hdg = heading + da as f64 * 10f64.to_radians();
                // after the first ring, keep heading roughly south
                if i > 0 && (hdg - PI).abs() > 70f64.to_radians() {
                    continue;
                }
                let steps: &[f64] = if i == 0 { &[500.0, 700.0, 900.0, 1100.0, 1300.0, 1500.0, 1700.0] } else { &[380.0, 460.0, 540.0] };
                for &step in steps {
                    let c = Vec3::new(pos.x + hdg.sin() * step, y, pos.z + hdg.cos() * step);
                    let agl = y - t.height(c.x, c.z);
                    if !(70.0..230.0).contains(&agl) {
                        continue;
                    }
                    let clear = (1..8).all(|k| {
                        let f = k as f64 / 8.0;
                        let q = pos + (c - pos) * f;
                        q.y - t.height(q.x, q.z) > 45.0
                    });
                    if !clear {
                        continue;
                    }
                    let (w, _) = air.lift(t, c, 0.0);
                    let score = w - 0.02 * da.abs() as f64;
                    if best.map_or(true, |b| score > b.1) {
                        best = Some((c, score, hdg));
                    }
                }
            }
            let Some((c, score, hdg)) = best else { break };
            if score < 0.4 && i >= 3 {
                break;
            }
            log::debug!("ridge ring {i}: lift {score:+.2} at agl {:.0}", y - t.height(c.x, c.z));
            rings.push(Ring { c, n: heading_vec(hdg), r: RING_R, leg: 1 });
            pos = c;
            heading = hdg;
            y += 6.0;
        }
        let last = *rings.last().unwrap();

        // 3: a strong thermal out on the valley floor, and a spiral up it
        let tx = last.c.x + 1700.0;
        let tz = last.c.z - 600.0;
        let tg = t.height(tx, tz);
        air.add(Thermal { x: tx, z: tz, r: 190.0, s: 5.2, ground: tg, phase: PI * 0.5 });
        let th = *air.thermals.last().unwrap();
        let (cx, cz) = air.core_at(&th, last.c.y - 60.0);
        let mut lead = Vec3::new(0.5 * (last.c.x + cx), 0.0, 0.5 * (last.c.z + cz));
        lead.y = last.c.y - hdist(last.c, lead) / GLIDE;
        let y0 = (lead.y - hdist(lead, Vec3::new(cx, 0.0, cz)) / GLIDE).max(tg + 250.0);
        rings.push(Ring { c: lead, n: Vec3::new(cx - last.c.x, 0.0, cz - last.c.z).normalize(), r: RING_R, leg: 2 });
        let radius = 95.0;
        let psi0 = (cx - lead.x).atan2(cz - lead.z) - PI / 2.0;
        // 7.5 m a ring: the climb at 95 m from this core, at 79 km/h and
        // 27 degrees of bank, over 40 degrees of circle
        for k in 0..27 {
            let yk = y0 + 7.5 * k as f64;
            let (cx, cz) = air.core_at(&th, yk);
            let psi = psi0 + k as f64 * 40f64.to_radians();
            let right = Vec3::new(psi.cos(), 0.0, -psi.sin());
            let c = Vec3::new(cx, yk, cz) - right * radius;
            rings.push(Ring { c, n: heading_vec(psi), r: RING_R + 6.0, leg: 2 });
        }
        let top = *rings.last().unwrap();

        // 4: final glide to the strip's north end, landing to the south
        let ax = AIRFIELD.0 * SIZE;
        let az = AIRFIELD.1 * SIZE;
        let thr = Vec3::new(ax, AIRFIELD_H + 35.0, az + STRIP.1 - 40.0);
        let dx = wrap_delta(top.c.x, thr.x);
        let dz = wrap_delta(top.c.z, thr.z);
        let dist = (dx * dx + dz * dz).sqrt();
        let pre = Vec3::new(thr.x, thr.y + 90.0, thr.z + 900.0);
        let n = ((dist / 700.0).ceil() as usize).max(2);
        for i in 1..n {
            let f = i as f64 / n as f64;
            let c = Vec3::new(top.c.x + (pre.x - top.c.x) * f, top.c.y + (pre.y - top.c.y) * f, top.c.z + (pre.z - top.c.z) * f);
            let d = Vec3::new(pre.x - top.c.x, 0.0, pre.z - top.c.z).normalize();
            rings.push(Ring { c, n: d, r: RING_R, leg: 3 });
        }
        rings.push(Ring { c: pre, n: heading_vec(PI), r: RING_R, leg: 3 });
        rings.push(Ring { c: thr, n: heading_vec(PI), r: RING_R, leg: 3 });
        log::debug!("course: {} rings, final glide {:.0} m from {:.0} m to {:.0} m", rings.len(), dist, top.c.y, thr.y);
        Course { rings, next: 0, missed: 0, legs }
    }

    pub fn done(&self) -> bool {
        self.next >= self.rings.len()
    }

    /// Did the move from p0 to p1 fly through the next ring, or one of
    /// the few after it (the ones between count as missed)?
    pub fn check(&mut self, p0: Vec3, p1: Vec3) -> bool {
        for j in self.next..(self.next + 4).min(self.rings.len()) {
            let r = self.rings[j];
            let rel = |p: Vec3| Vec3::new(wrap_delta(r.c.x, p.x), p.y - r.c.y, wrap_delta(r.c.z, p.z));
            let (a, b) = (rel(p0), rel(p1));
            let (s0, s1) = (a.dot(r.n), b.dot(r.n));
            if s0 < 0.0 && s1 >= 0.0 {
                let q = a + (b - a) * (s0 / (s0 - s1));
                if q.mag() < r.r {
                    self.missed += j - self.next;
                    self.next = j + 1;
                    return true;
                }
            }
        }
        false
    }
}
