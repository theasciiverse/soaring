//! A ring course through the home valley, laid to teach the air without
//! saying so: north along the valley, then along the main range's face
//! where the wind rises up the slope, then a spiral of rings climbing round
//! a thermal (and leaning with it in the wind), then a final glide home to
//! land on the club's strip.

use std::f64::consts::PI;

use crate::air::{wrap_delta, Air, Thermal};
use crate::glider::{Controls, Craft, Glider, Kind, State};
use crate::lines::Arch;
use crate::math::Vec3;
use crate::mesh::Mesh;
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
    /// Where the flight starts, and its heading.
    pub start: (Vec3, f64),
    pub rings: Vec<Ring>,
    pub next: usize,
    /// Rings flown past without going through.
    pub missed: usize,
    pub legs: Vec<&'static str>,
    /// Bonus rings off the line, flown in any order, and which are got.
    pub bonus: Vec<Ring>,
    pub bonus_got: Vec<bool>,
    /// The spot to land on, on the strip (the gliders).
    pub mark: Option<Vec3>,
    /// The trick each ring asks for (the wingsuit's trick lines; empty
    /// elsewhere).
    pub gates: Vec<Option<Kind>>,
    pub arches: Vec<Arch>,
    /// The arches to draw, measured from the start.
    pub stone: Mesh,
}

/// The landing mark: on the strip's centre line, 220 m in from its north
/// end, where the courses come in to land to the south.
pub fn landing_mark(t: &Terrain) -> Vec3 {
    let (x, z) = (AIRFIELD.0 * SIZE, AIRFIELD.1 * SIZE + STRIP.1 - 220.0);
    Vec3::new(x, t.height(x, z), z)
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
    /// The trick ring `i` asks for.
    pub fn gate(&self, i: usize) -> Option<Kind> {
        self.gates.get(i).copied().flatten()
    }

    pub fn new(t: &Terrain, start: (Vec3, f64), rings: Vec<Ring>, legs: Vec<&'static str>, wingsuit: bool) -> Course {
        let mut c = Course { start, rings, next: 0, missed: 0, legs, bonus: Vec::new(), bonus_got: Vec::new(), mark: (!wingsuit).then(|| landing_mark(t)), gates: Vec::new(), arches: Vec::new(), stone: Mesh::default() };
        c.add_bonus(t, wingsuit);
        c
    }

    /// A few bonus rings beside the line on its straighter stretches (for
    /// the wingsuit, below it, nearer the canyon's floor), smaller than
    /// the line's, where the ground leaves room to fly them.
    fn add_bonus(&mut self, t: &Terrain, wingsuit: bool) {
        let n = self.rings.len();
        let mut side = 1.0;
        let mut i = 3;
        while i + 3 < n && self.bonus.len() < 4 {
            let (a, r, b) = (self.rings[i - 1], self.rings[i], self.rings[i + 1]);
            let straight = a.n.dot(r.n) > 0.9 && r.n.dot(b.n) > 0.9 && a.leg == r.leg && r.leg == b.leg;
            if !straight {
                i += 1;
                continue;
            }
            let right = Vec3::new(r.n.z, 0.0, -r.n.x);
            let c = if wingsuit { r.c - Vec3::new(0.0, 38.0, 0.0) } else { r.c + right * (70.0 * side) - Vec3::new(0.0, 10.0, 0.0) };
            let rr = r.r * 0.8;
            // room under it, and on the way in and out of it
            let clear = |p: Vec3, room: f64| t.height(p.x, p.z) < p.y - room;
            let room = if wingsuit { rr + 10.0 } else { rr + 25.0 };
            let ok = (0..=8).all(|k| {
                let f = k as f64 / 8.0;
                clear(a.c + (c - a.c) * f, room) && clear(c + (b.c - c) * f, room)
            });
            if ok {
                self.bonus.push(Ring { c, n: r.n, r: rr, leg: r.leg });
                side = -side;
                i += if wingsuit { 4 } else { 7 };
            } else {
                i += 1;
            }
        }
        self.bonus_got = vec![false; self.bonus.len()];
        log::debug!("{} bonus rings", self.bonus.len());
    }

    /// Did the move from p0 to p1 fly through a bonus ring not yet got?
    pub fn check_bonus(&mut self, p0: Vec3, p1: Vec3) -> bool {
        for (j, r) in self.bonus.iter().enumerate() {
            if self.bonus_got[j] || hdist(p1, r.c) > 200.0 {
                continue;
            }
            if through(r, p0, p1) {
                self.bonus_got[j] = true;
                return true;
            }
        }
        false
    }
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
        Course::new(t, start(), rings, legs, false)
    }

    /// The wingsuit line: exit from the head of the gorge, down the slot
    /// canyon between its walls, each ring where a suit flown at its best
    /// speed gets to, out over the valley where the spur falls away, and
    /// pull.
    pub fn wingsuit(t: &Terrain, air: &Air) -> Course {
        let (gx0, _) = terrain::GORGE;
        // the exit: on the headwall, well above the canyon's floor
        // the brink of the summit, where the headwall drops away
        let mut ex = gx0 - 600.0;
        let hc = |x: f64| t.height(x, terrain::gorge_z(x));
        while ex < gx0 && hc(ex + 30.0) > hc(ex) - 15.0 {
            ex += 5.0;
        }
        // a running jump off the edge
        let top_h = hc(ex);
        ex += 28.0;
        let ez = terrain::gorge_z(ex);
        let pos0 = Vec3::new(ex, top_h + 10.0, ez);
        // facing down the canyon, at its first bend's line
        let heading = (gx0 + 180.0 - ex).atan2(terrain::gorge_z(gx0 + 180.0) - ez);
        let start = (pos0, heading);
        let mut sim = Glider::new(Craft::Wingsuit, pos0, heading);
        let mut sim_time = 0.0;
        let mut rings = Vec::new();
        let mut s = 180.0;
        // to where the spur falls away, and one ring out over the valley
        while s < terrain::GORGE_LEN - 700.0 {
            let x = gx0 + s;
            let z = terrain::gorge_z(x);
            let Some((g, time, _)) = Self::fly_to(&sim, sim_time, x, z, 10.0, air, t) else { break };
            let dir = Vec3::new(1.0, 0.0, terrain::gorge_z(x + 20.0) - terrain::gorge_z(x - 20.0)) .normalize();
            let leg = if s < 500.0 { 0 } else if s < terrain::GORGE_LEN - 900.0 { 1 } else { 2 };
            rings.push(Ring { c: Vec3::new(x, g.pos.y, z), n: dir, r: RING_R * 0.8, leg });
            sim = g;
            sim_time = time;
            s += 200.0;
        }
        if let Some(l) = rings.last_mut() {
            l.leg = 2;
        }
        let legs = vec!["Exit! Dive for speed and follow the rings.", "Down the gorge: between the walls, fast.", "Out over the valley: pull the canopy with p, then land."];
        log::debug!("wingsuit line: exit at {:.0} m, {} rings, last at {:.0} m", start.0.y, rings.len(), rings.last().map_or(0.0, |r| r.c.y));
        Course::new(t, start, rings, legs, true)
    }

    /// Fly a copy of the craft at trim speed straight for (x, z), as a
    /// player would, and give back where it gets to, the time then, and
    /// its lowest height over the ground on the way. None if it lands.
    fn fly_to(g: &Glider, time: f64, x: f64, z: f64, near: f64, air: &Air, t: &Terrain) -> Option<(Glider, f64, f64)> {
        let mut g = g.clone();
        let mut time = time;
        let dt = 1.0 / 15.0;
        let mut low = f64::MAX;
        // time for the way at 3 m/s over the ground, into a headwind
        let steps = 15 * (90 + (hdist(g.pos, Vec3::new(x, 0.0, z)) / 3.0) as usize);
        for _ in 0..steps {
            let dx = wrap_delta(g.pos.x, x);
            let dz = wrap_delta(g.pos.z, z);
            let dist = (dx * dx + dz * dz).sqrt();
            let behind = dx * g.yaw.sin() + dz * g.yaw.cos() < 0.0;
            if dist < near || behind && dist < 4.0 * near {
                return Some((g, time, low));
            }
            let err = (dx.atan2(dz) - g.yaw + PI).rem_euclid(2.0 * PI) - PI;
            let want = g.bank_for(err, 1.6, 0.75);
            let roll = g.roll_for(want);
            g.update(dt, &Controls { roll, pitch: 0.0, stick: 0.0, auto_level: false, brakes: false }, air, t, time);
            time += dt;
            if g.state != State::Flying {
                return None;
            }
            low = low.min(g.agl(t));
        }
        None
    }

    /// Circle a thermal's core at this radius, turning toward it, until
    /// `sweep` radians have gone round; for placing a spiral's rings.
    fn circle(g: &Glider, time: f64, th: &Thermal, radius: f64, sweep: f64, air: &Air, t: &Terrain) -> Option<(Glider, f64)> {
        let mut g = g.clone();
        let mut time = time;
        let dt = 1.0 / 15.0;
        let core_dir = |g: &Glider| {
            let (cx, cz) = air.core_at(th, g.pos.y);
            Vec3::new(wrap_delta(g.pos.x, cx), 0.0, wrap_delta(g.pos.z, cz))
        };
        let c = core_dir(&g);
        let side = if (c.x.atan2(c.z) - g.yaw + PI).rem_euclid(2.0 * PI) - PI >= 0.0 { 1.0 } else { -1.0 };
        let mut last = (-c.x).atan2(-c.z);
        let mut gone = 0.0;
        for _ in 0..15 * 120 {
            let c = core_dir(&g);
            let d = c.mag().max(1.0);
            let ang = (-c.x).atan2(-c.z);
            gone += ((ang - last + PI).rem_euclid(2.0 * PI) - PI) * side;
            last = ang;
            if gone >= sweep {
                return Some((g, time));
            }
            // along the circle, leaning in or out to hold the radius
            let along = ang + side * PI / 2.0;
            let want = along + side * ((d - radius) / radius).clamp(-0.6, 0.6);
            let err = (want - g.yaw + PI).rem_euclid(2.0 * PI) - PI;
            let hold = (g.v * g.v / (crate::glider::G * radius)).atan() * side;
            let bank = (hold + g.bank_for(err, 1.2, 0.5)).clamp(-0.9, 0.9);
            g.update(dt, &Controls { roll: g.roll_for(bank), pitch: 0.0, stick: 0.0, auto_level: false, brakes: false }, air, t, time);
            time += dt;
            if g.state != State::Flying {
                return None;
            }
        }
        None
    }

    /// A slope-launched flight for a hang glider or paraglider: off the
    /// main range's valley face into the wind, along the face in ridge
    /// lift, up a thermal out over the valley in a tight spiral, and down
    /// to land at the club.
    pub fn slope(t: &Terrain, air: &mut Air, hang: bool) -> Course {
        let az = AIRFIELD.1 * SIZE;
        let ring_r = if hang { 20.0 } else { 17.0 };
        let step = if hang { 300.0 } else { 230.0 };
        // the launch: a gentle grassy slope facing the wind, about 1200 m up
        let mut launch: Option<(Vec3, f64)> = None;
        let mut z = az + 1500.0;
        while z < az + 5000.0 && launch.is_none() {
            let crest = terrain::range_line(z / SIZE) * SIZE;
            let mut x = crest;
            while x < crest + 4000.0 {
                let h = t.height(x, z);
                if (1150.0..1300.0).contains(&h) {
                    let (gx, gz) = t.gradient(x, z);
                    let steep = (gx * gx + gz * gz).sqrt();
                    // open ahead: the ground falls away to the east and
                    // nothing beside rises over the launch (not in a gully)
                    let open = (1..=12).all(|k| t.height(x + 50.0 * k as f64, z) < h - 12.0 * k as f64)
                        && (1..=8).all(|k| {
                            let d = 40.0 * k as f64;
                            t.height(x + d * 0.5, z + d) < h + 10.0 && t.height(x + d * 0.5, z - d) < h + 10.0
                        });
                    if open && -gx > 0.22 && (0.25..0.65).contains(&steep) && gz.abs() < 0.25 {
                        let (w, _) = air.lift(t, Vec3::new(x + 40.0, h + 40.0, z), 0.0);
                        if w > 0.8 {
                            launch = Some((Vec3::new(x + 12.0, h + 9.0, z), w));
                            break;
                        }
                    }
                }
                x += 20.0;
            }
            z += 120.0;
        }
        let (lp, _) = launch.unwrap_or((Vec3::new(terrain::range_line(az / SIZE) * SIZE + 2000.0, 1250.0, az + 2000.0), 0.0));
        let start = (lp, PI / 2.0);
        let mut rings = Vec::new();

        // along the face, turning south, each ring where a craft flown at
        // trim gets to, picked where the wind rises best
        let craft = if hang { Craft::HangGlider } else { Craft::Paraglider };
        let mut sim = Glider::new(craft, lp, PI / 2.0);
        let mut sim_time = 0.0;
        let mut pos = lp + Vec3::new(60.0, 0.0, 0.0);
        let mut heading = PI * 0.75;
        for i in 0..8 {
            let mut best: Option<(Vec3, f64, f64, Glider, f64)> = None;
            for da in -6i32..=6 {
                let hdg = heading + da as f64 * 10f64.to_radians();
                if (hdg - PI).abs() > 75f64.to_radians() {
                    continue;
                }
                for k in [0.8, 1.0, 1.2] {
                    let (x, z) = (pos.x + hdg.sin() * step * k, pos.z + hdg.cos() * step * k);
                    let Some((g, time, low)) = Self::fly_to(&sim, sim_time, x, z, 12.0, air, t) else { continue };
                    // a little under where it got to, for a player's wander
                    let c = Vec3::new(x, g.pos.y - 8.0, z);
                    let agl = c.y - t.height(c.x, c.z);
                    if !(50.0..300.0).contains(&agl) || low < 30.0 {
                        continue;
                    }
                    let (w, _) = air.lift(t, c, time);
                    let score = w - 0.02 * da.abs() as f64;
                    if best.as_ref().map_or(true, |b| score > b.1) {
                        best = Some((c, score, hdg, g, time));
                    }
                }
            }
            let Some((c, score, hdg, g, time)) = best else { break };
            if score < 0.5 && i >= 3 {
                break;
            }
            rings.push(Ring { c, n: heading_vec(hdg), r: ring_r, leg: 0 });
            pos = c;
            heading = hdg;
            sim = g;
            sim_time = time;
        }

        // a thermal out over the valley, and a tight spiral up it
        let last = rings.last().map_or(Ring { c: pos, n: heading_vec(PI), r: ring_r, leg: 0 }, |r| *r);
        let tx = last.c.x + 900.0;
        let tz = last.c.z - 300.0;
        let tg = t.height(tx, tz);
        air.add(Thermal { x: tx, z: tz, r: 190.0, s: 5.2, ground: tg, phase: PI * 0.5 });
        let th = *air.thermals.last().unwrap();
        // the thermal's air reaches back over the face: fly the ridge rings
        // again in the finished air and set their heights from that
        let mut sim = Glider::new(craft, lp, PI / 2.0);
        let mut sim_time = 0.0;
        for r in rings.iter_mut() {
            if let Some((g, time, _)) = Self::fly_to(&sim, sim_time, r.c.x, r.c.z, 12.0, air, t) {
                r.c.y = g.pos.y - 8.0;
                sim = g;
                sim_time = time;
            }
        }
        let (cx, cz) = air.core_at(&th, sim.pos.y - 50.0);
        let lead = Vec3::new(0.5 * (sim.pos.x + cx), 0.0, 0.5 * (sim.pos.z + cz));
        if let Some((g, time, _)) = Self::fly_to(&sim, sim_time, lead.x, lead.z, 12.0, air, t) {
            sim = g;
            sim_time = time;
        }
        // facing the way it is flown, from the last ring
        rings.push(Ring { c: Vec3::new(lead.x, sim.pos.y - 8.0, lead.z), n: Vec3::new(wrap_delta(last.c.x, lead.x), 0.0, wrap_delta(last.c.z, lead.z)).normalize(), r: ring_r, leg: 1 });
        // round the core at this radius, a ring every 40 degrees, each as
        // high as the craft has climbed by then
        let radius = if hang { 50.0 } else { 40.0 };
        // until there is height for the glide home, with some to spare
        let ax = AIRFIELD.0 * SIZE;
        let home = Vec3::new(ax, 0.0, az + STRIP.1 - 60.0);
        let glide_home = if hang { 9.0 } else { 6.5 };
        for k in 0..160 {
            // (checked by flying the glide home from here)
            if k >= 8 && k % 2 == 0 && sim.pos.y > AIRFIELD_H + 100.0 + hdist(sim.pos, home) / glide_home {
                let pre = Vec3::new(home.x, 0.0, home.z + 500.0);
                if Self::fly_to(&sim, sim_time, pre.x, pre.z, 30.0, air, t).is_some_and(|(g, _, _)| g.pos.y > AIRFIELD_H + 130.0) {
                    break;
                }
            }
            // where the craft is after the next 40 degrees round, facing
            // the way it flies
            let Some((g, time)) = Self::circle(&sim, sim_time, &th, radius, 40f64.to_radians(), air, t) else { break };
            sim = g;
            sim_time = time;
            rings.push(Ring { c: Vec3::new(sim.pos.x, sim.pos.y - 6.0, sim.pos.z), n: sim.forward(), r: ring_r + 14.0, leg: 1 });
        }
        let top = *rings.last().unwrap();

        // home to the club's strip, landing to the south, each ring where
        // the craft gets to
        let thr = Vec3::new(ax, AIRFIELD_H + 25.0, az + STRIP.1 - 60.0);
        let pre = Vec3::new(thr.x, 0.0, thr.z + 500.0);
        let n = ((hdist(top.c, pre) / 600.0).ceil() as usize).max(2);
        let d = Vec3::new(wrap_delta(top.c.x, pre.x), 0.0, wrap_delta(top.c.z, pre.z)).normalize();
        for i in 1..=n {
            let f = i as f64 / n as f64;
            let c = top.c + Vec3::new(wrap_delta(top.c.x, pre.x), 0.0, wrap_delta(top.c.z, pre.z)) * f;
            if let Some((g, time, _)) = Self::fly_to(&sim, sim_time, c.x, c.z, 20.0, air, t) {
                sim = g;
                sim_time = time;
            }
            let n = if i == n { heading_vec(PI) } else { d };
            rings.push(Ring { c: Vec3::new(c.x, sim.pos.y - 10.0, c.z), n, r: ring_r, leg: 2 });
        }
        rings.push(Ring { c: thr, n: heading_vec(PI), r: ring_r, leg: 2 });
        log::debug!("slope course ({}): launch at {:.0} m, {} rings, final glide {:.0} m from {:.0} m", if hang { "hang glider" } else { "paraglider" }, lp.y, rings.len(), hdist(top.c, thr), top.c.y);
        let legs = vec!["Off the hill! Along the face: the wind rises up it.", "A thermal: circle up tight with the rings.", "Home to the club's strip, then land."];
        Course::new(t, start, rings, legs, false)
    }

    pub fn done(&self) -> bool {
        self.next >= self.rings.len()
    }

    /// Did the move from p0 to p1 fly through the next ring, or one of
    /// the few after it (the ones between count as missed)?
    pub fn check(&mut self, p0: Vec3, p1: Vec3) -> bool {
        for j in self.next..(self.next + 4).min(self.rings.len()) {
            if through(&self.rings[j], p0, p1) {
                self.missed += j - self.next;
                self.next = j + 1;
                return true;
            }
        }
        false
    }
}

/// Did the move from p0 to p1 cross the ring's plane, the way it faces,
/// inside it?
fn through(r: &Ring, p0: Vec3, p1: Vec3) -> bool {
    let rel = |p: Vec3| Vec3::new(wrap_delta(r.c.x, p.x), p.y - r.c.y, wrap_delta(r.c.z, p.z));
    let (a, b) = (rel(p0), rel(p1));
    let (s0, s1) = (a.dot(r.n), b.dot(r.n));
    if s0 < 0.0 && s1 >= 0.0 {
        let q = a + (b - a) * (s0 / (s0 - s1));
        return q.mag() < r.r;
    }
    false
}
