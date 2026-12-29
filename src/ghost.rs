//! The ghost: the best run of each flight, recorded a few times a second
//! and flown again beside the player. One small text file a flight, next to
//! the progress file.

use std::path::Path;

use crate::air::wrap_delta;
use crate::glider::{Craft, Glider};
use crate::math::Vec3;
use crate::terrain::SIZE;

/// Seconds between samples.
const STEP: f64 = 0.25;
const HEADER: &str = "soaring-ghost 1";

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    t: f64,
    pos: Vec3,
    yaw: f64,
    bank: f64,
    pitch: f64,
    /// The wingsuit, under its parachute.
    canopy: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ghost {
    /// What the run scored.
    pub total: i64,
    /// When each ring was flown; none for one missed.
    pub rings: Vec<Option<f64>>,
    samples: Vec<Sample>,
}

impl Ghost {
    /// Add the craft as it is now, if it is time for the next sample (or
    /// `last`, at the end of the flight).
    pub fn record(&mut self, t: f64, g: &Glider, last: bool) {
        if !last && self.samples.last().is_some_and(|s| t < s.t + STEP) {
            return;
        }
        self.samples.push(Sample { t, pos: g.pos, yaw: g.yaw, bank: g.bank, pitch: g.pitch, canopy: g.craft == Craft::Canopy });
    }

    /// Ring `n` (counted from 0) flown at `t`; any before it not flown
    /// were missed.
    pub fn ring(&mut self, n: usize, t: f64) {
        self.rings.resize(n.max(self.rings.len()), None);
        self.rings.push(Some(t));
    }

    /// The craft at a moment of the run; none once it is over.
    pub fn at(&self, t: f64, craft: Craft) -> Option<Glider> {
        let i = self.samples.partition_point(|s| s.t <= t);
        if i == 0 || i >= self.samples.len() {
            return None;
        }
        let (a, b) = (&self.samples[i - 1], &self.samples[i]);
        let k = ((t - a.t) / (b.t - a.t).max(1e-6)).clamp(0.0, 1.0);
        let turn = |a: f64, b: f64| a + ((b - a + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI) * k;
        // the land wraps, so go the short way over its edge
        let pos = Vec3::new(
            (a.pos.x + wrap_delta(a.pos.x, b.pos.x) * k).rem_euclid(SIZE),
            a.pos.y + (b.pos.y - a.pos.y) * k,
            (a.pos.z + wrap_delta(a.pos.z, b.pos.z) * k).rem_euclid(SIZE),
        );
        let mut g = Glider::new(if a.canopy { Craft::Canopy } else { craft }, pos, turn(a.yaw, b.yaw));
        g.bank = a.bank + (b.bank - a.bank) * k;
        g.pitch = a.pitch + (b.pitch - a.pitch) * k;
        Some(g)
    }

    fn to_text(&self) -> String {
        let mut s = format!("{HEADER}\ntotal {}\n", self.total);
        for (i, t) in self.rings.iter().enumerate() {
            if let Some(t) = t {
                s.push_str(&format!("ring {i} {t:.3}\n"));
            }
        }
        for p in &self.samples {
            s.push_str(&format!("{:.3} {:.2} {:.2} {:.2} {:.4} {:.4} {:.4} {}\n", p.t, p.pos.x, p.pos.y, p.pos.z, p.yaw, p.bank, p.pitch, p.canopy as u8));
        }
        s
    }

    /// None for a file that is damaged or from another version: the next
    /// flight writes a new one.
    fn from_text(text: &str) -> Option<Ghost> {
        let mut lines = text.lines();
        if lines.next()? != HEADER {
            return None;
        }
        let mut g = Ghost { total: lines.next()?.strip_prefix("total ")?.parse().ok()?, ..Ghost::default() };
        for l in lines {
            if let Some(r) = l.strip_prefix("ring ") {
                let (n, t) = r.split_once(' ')?;
                let n: usize = n.parse().ok()?;
                if n < g.rings.len() || n > 1000 {
                    return None;
                }
                g.ring(n, t.parse().ok().filter(|t: &f64| t.is_finite())?);
                continue;
            }
            let v = l.split(' ').map(|x| x.parse::<f64>().ok().filter(|x| x.is_finite())).collect::<Option<Vec<f64>>>()?;
            let [t, x, y, z, yaw, bank, pitch, canopy] = v[..] else { return None };
            if g.samples.last().is_some_and(|s| t < s.t) {
                return None;
            }
            g.samples.push(Sample { t, pos: Vec3::new(x, y, z), yaw, bank, pitch, canopy: canopy != 0.0 });
        }
        Some(g)
    }

    pub fn load(path: &Path) -> Option<Ghost> {
        let g = Ghost::from_text(&std::fs::read_to_string(path).ok()?);
        if g.is_none() {
            log::warn!("cannot read the ghost in {path:?}");
        }
        g
    }

    pub fn save(&self, path: &Path) {
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Err(e) = std::fs::write(path, self.to_text()) {
            log::warn!("cannot save the ghost to {path:?}: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> Ghost {
        let mut g = Ghost { total: 4321, ..Ghost::default() };
        // over the edge of the land, turning through north
        for i in 0..=40 {
            let t = i as f64 * 0.1;
            let mut c = Glider::new(Craft::Wingsuit, Vec3::new((SIZE - 20.0 + 10.0 * t).rem_euclid(SIZE), 900.0 - t, 50.0), (-0.2 + 0.1 * t).rem_euclid(std::f64::consts::TAU));
            if t > 3.0 {
                c.craft = Craft::Canopy;
            }
            g.record(t, &c, i == 40);
        }
        g.ring(0, 1.0);
        g.ring(2, 3.5);
        g
    }

    #[test]
    fn it_flies_the_run_again() {
        let g = run();
        assert!(g.samples.len() < 20, "{} samples", g.samples.len());
        for i in 1..39 {
            let t = i as f64 * 0.1;
            let c = g.at(t, Craft::Wingsuit).unwrap();
            assert!(wrap_delta(c.pos.x, (SIZE - 20.0 + 10.0 * t).rem_euclid(SIZE)).abs() < 0.1, "x {} at {t}", c.pos.x);
            assert!((c.yaw - (-0.2 + 0.1 * t)).sin().abs() < 0.01, "yaw {} at {t}", c.yaw);
        }
        assert_eq!(g.at(3.8, Craft::Wingsuit).unwrap().craft, Craft::Canopy);
        assert!(g.at(5.0, Craft::Wingsuit).is_none(), "flies on after the end");
        assert_eq!(g.rings, [Some(1.0), None, Some(3.5)]);
    }

    #[test]
    fn it_reads_back_what_it_writes_and_refuses_damage() {
        let text = run().to_text();
        let back = Ghost::from_text(&text).unwrap();
        assert_eq!(back.to_text(), text);
        assert_eq!(back.rings, run().rings);
        assert!(Ghost::from_text("").is_none());
        assert!(Ghost::from_text(&text.replace("900.00", "NaN")).is_none());
        assert!(Ghost::from_text(&text[..text.len() - 12]).is_none());
    }
}
