//! The air: a wind that gusts and swings, thermals that rise from sunny
//! ground and lean with the wind, each with its cumulus at the cloud base,
//! and the lift where the wind meets a slope (and the sink behind it).

use std::f64::consts::TAU;

use crate::math::Vec3;
use crate::terrain::{self, hash, Terrain, SIZE, WATER};

/// Height of the cloud base above sea level.
pub const CLOUD_BASE: f64 = 2900.0;
/// How fast a thermal's air rises on average, for its lean in the wind.
const RISE: f64 = 4.5;
/// Grid the clouds are filed in, for finding the ones over a point.
const G: usize = 32;
const GS: f64 = SIZE / G as f64;

#[derive(Clone, Copy, Debug)]
pub struct Thermal {
    pub x: f64,
    pub z: f64,
    /// Core radius in metres.
    pub r: f64,
    /// Peak climb of the air in the core, m/s.
    pub s: f64,
    /// Height of the ground it rises from.
    pub ground: f64,
    pub phase: f64,
}

pub struct Air {
    /// The mean wind, m/s, horizontal.
    pub wind: Vec3,
    pub thermals: Vec<Thermal>,
}

/// Distance from a to b the short way round the world.
pub fn wrap_delta(a: f64, b: f64) -> f64 {
    let d = (b - a).rem_euclid(SIZE);
    if d > SIZE / 2.0 {
        d - SIZE
    } else {
        d
    }
}

impl Air {
    /// The day's air, with a wind of this many m/s from the east (so it
    /// climbs the main range's valley face).
    pub fn new(t: &Terrain, sun: Vec3, wind_speed: f64) -> Air {
        let wind = Vec3::new(-6.5, 0.0, 1.5).normalize() * wind_speed;
        let mut thermals = Vec::new();
        let mut k = 0i64;
        while thermals.len() < 260 && k < 20000 {
            k += 1;
            let x = hash(k, 1, 901) * SIZE;
            let z = hash(k, 2, 901) * SIZE;
            let g = t.height(x, z);
            if g < WATER + 8.0 || g > 2000.0 {
                continue;
            }
            let n = t.normal(x, z);
            // sunny ground makes the best thermals
            let sunny = n.dot(sun);
            if sunny < 0.55 + 0.3 * hash(k, 3, 901) {
                continue;
            }
            thermals.push(Thermal {
                x,
                z,
                r: 110.0 + 120.0 * hash(k, 4, 901),
                s: 1.4 + 3.0 * hash(k, 5, 901) * sunny,
                ground: g,
                phase: hash(k, 6, 901) * TAU,
            });
        }
        Air { wind, thermals }
    }

    /// Add a thermal (for a course that needs one in a given place).
    pub fn add(&mut self, th: Thermal) {
        self.thermals.push(th);
    }

    /// The wind now, with its gusts: stronger and weaker, and swinging
    /// side to side.
    pub fn wind_at(&self, time: f64) -> Vec3 {
        let w = self.wind;
        let side = Vec3::new(-w.z, 0.0, w.x).normalize();
        let surge = 1.0 + 0.3 * (0.21 * time).sin() * (0.067 * time + 1.0).sin();
        let swing = 2.2 * (0.37 * time).sin() * (0.13 * time + 2.0).sin();
        w * surge + side * swing
    }

    /// A thermal's strength now: they wax and wane.
    pub fn strength(th: &Thermal, time: f64) -> f64 {
        th.s * (0.85 + 0.15 * (time * TAU / 240.0 + th.phase).sin())
    }

    /// Where a thermal's core is at height y: carried downwind as it rises.
    pub fn core_at(&self, th: &Thermal, y: f64) -> (f64, f64) {
        let rise = (y - th.ground).max(0.0) / RISE;
        (th.x + self.wind.x * rise, th.z + self.wind.z * rise)
    }

    /// Vertical air speed at p (m/s, up is positive), and how rough it is
    /// there (0 calm to 1 rough), for the bumps.
    pub fn lift(&self, t: &Terrain, p: Vec3, time: f64) -> (f64, f64) {
        let ground = t.height(p.x, p.z);
        let agl = (p.y - ground).max(0.0);
        let mut w = if ground < WATER + 1.0 { -0.55 } else { -0.2 };
        let mut rough: f64 = 0.0;
        if p.y < CLOUD_BASE {
            for th in &self.thermals {
                let (cx, cz) = self.core_at(th, p.y);
                let dx = wrap_delta(cx, p.x);
                let dz = wrap_delta(cz, p.z);
                if dx.abs().max(dz.abs()) > th.r * 3.0 {
                    continue;
                }
                let d = (dx * dx + dz * dz).sqrt();
                if d > th.r * 3.0 {
                    continue;
                }
                let s = Self::strength(th, time);
                // weaker near the ground and just under the cloud
                let fade = terrain::smooth(0.0, 120.0, p.y - th.ground) * terrain::smooth(CLOUD_BASE, CLOUD_BASE - 250.0, p.y);
                let core = (-(d / th.r).powi(2)).exp();
                let ring = (-((d - 1.7 * th.r) / (0.45 * th.r)).powi(2)).exp();
                w += fade * s * (core - 0.45 * ring);
                rough = rough.max(fade * ring);
            }
        }
        // ridge lift: the wind follows the slope up, and down behind it
        let wind = self.wind_at(time);
        let (gx, gz) = t.gradient(p.x, p.z);
        // (capped: a cliff does not throw the air up faster than the wind)
        let up = (wind.x * gx + wind.z * gz).clamp(-0.6 * wind.mag(), 0.55 * wind.mag());
        let near = (-agl / 260.0).exp();
        if up > 0.0 {
            w += 1.3 * up * near;
        } else {
            w += 1.6 * up * near;
            rough = rough.max((-up * near * 0.6).min(1.0));
        }
        (w, rough)
    }
}

/// The cumulus at one moment, filed by where they are, for drawing.
pub struct CloudMap {
    /// Middle (x, z), radius, and how solid.
    pub list: Vec<[f64; 4]>,
    /// Where each bin's clouds start in `items`, and the end.
    pub start: Vec<u32>,
    pub items: Vec<u32>,
}

impl CloudMap {
    pub fn new(air: &Air, time: f64) -> CloudMap {
        let list: Vec<[f64; 4]> = air
            .thermals
            .iter()
            .map(|th| {
                let (x, z) = air.core_at(th, CLOUD_BASE);
                let s = Air::strength(th, time);
                [x.rem_euclid(SIZE), z.rem_euclid(SIZE), th.r * (2.6 + 0.5 * s), 0.6 + 0.12 * s]
            })
            .collect();
        let mut bins = vec![Vec::new(); G * G];
        for (i, c) in list.iter().enumerate() {
            let span = |m: f64| ((m - c[2]) / GS).floor() as i64..=((m + c[2]) / GS).floor() as i64;
            for bz in span(c[1]) {
                for bx in span(c[0]) {
                    bins[bz.rem_euclid(G as i64) as usize * G + bx.rem_euclid(G as i64) as usize].push(i as u32);
                }
            }
        }
        let mut start = vec![0];
        let mut items = Vec::new();
        for b in bins {
            items.extend(b);
            start.push(items.len() as u32);
        }
        CloudMap { list, start, items }
    }

    /// How much cumulus there is at a point of the cloud base: 0 to 1.
    pub fn cover(&self, x: f64, z: f64) -> f64 {
        let bin = |a: f64| (a.rem_euclid(SIZE) / GS) as usize % G;
        let k = bin(z) * G + bin(x);
        let mut c: f64 = 0.0;
        for &i in &self.items[self.start[k] as usize..self.start[k + 1] as usize] {
            let [cx, cz, r, solid] = self.list[i as usize];
            let (dx, dz) = (wrap_delta(cx, x), wrap_delta(cz, z));
            c = c.max((1.0 - (dx * dx + dz * dz) / (r * r)) * solid);
        }
        if c <= 0.0 {
            return 0.0;
        }
        let n = terrain::draw_noise(x / 180.0, z / 180.0, 5) * 0.6 + terrain::draw_noise(x / 60.0, z / 60.0, 6) * 0.4;
        terrain::smooth(0.25, 0.6, c * (0.55 + 0.9 * n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every cumulus means lift under it, wherever its thermal starts.
    #[test]
    fn there_is_lift_under_every_cloud() {
        let t = Terrain::generate();
        let sun = Vec3::new(-0.42, 0.62, 0.66).normalize();
        let air = Air::new(&t, sun, 6.7);
        let y = 2300.0;
        let mut dead = Vec::new();
        for (i, th) in air.thermals.iter().enumerate() {
            let (x, z) = air.core_at(th, y);
            let p = Vec3::new(x.rem_euclid(SIZE), y, z.rem_euclid(SIZE));
            // the same air without this thermal
            let mut rest = air.thermals.clone();
            rest.remove(i);
            let without = Air { wind: air.wind, thermals: rest };
            let gives = air.lift(&t, p, 0.0).0 - without.lift(&t, p, 0.0).0;
            if gives < 0.9 * Air::strength(th, 0.0) * terrain::smooth(0.0, 120.0, y - th.ground) {
                dead.push((th.ground, gives));
            }
        }
        assert!(dead.is_empty(), "{} thermals of {} lift nothing at {y} m (ground, lift): {dead:.1?}", dead.len(), air.thermals.len());
    }
}
