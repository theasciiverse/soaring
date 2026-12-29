//! The challenge board: eight things to do in the air, each to be done to a
//! silver, a gold and a diamond mark. Any flight counts toward all of them.
//! The marks are the club's own, sized to this valley.

use crate::air::wrap_delta;
use crate::glider::Craft;
use crate::math::Vec3;
use crate::score::{Flight, Progress};

pub const MARKS: [&str; 3] = ["silver", "gold", "diamond"];

/// What a flight amounted to, for the board.
#[derive(Clone, Copy, Debug)]
pub struct Tally {
    last: Option<Vec3>,
    /// From where the flight began, however often the land repeats.
    away: Vec3,
    /// Seconds in the air.
    pub up: f64,
    lowest: f64,
    /// The most height made from a lowest point, in metres.
    pub gain: f64,
    /// The farthest from the start, in metres.
    pub far: f64,
}

impl Default for Tally {
    fn default() -> Tally {
        Tally { last: None, away: Vec3::new(0.0, 0.0, 0.0), up: 0.0, lowest: f64::INFINITY, gain: 0.0, far: 0.0 }
    }
}

impl Tally {
    pub fn fly(&mut self, p: Vec3, dt: f64) {
        if let Some(q) = self.last {
            self.away = self.away + Vec3::new(wrap_delta(q.x, p.x), 0.0, wrap_delta(q.z, p.z));
        }
        self.last = Some(p);
        self.up += dt;
        self.lowest = self.lowest.min(p.y);
        self.gain = self.gain.max(p.y - self.lowest);
        self.far = self.far.max(self.away.mag());
    }
}

/// A finished flight, as the board looks at it.
pub struct Flown {
    pub tally: Tally,
    pub craft: Craft,
    /// Down in one piece.
    pub safe: bool,
    pub on_strip: bool,
    pub from_mark: f64,
    pub streak: usize,
    pub proximity: f64,
}

/// How a challenge is best tried.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Try {
    /// Off tow with no rings: the whole valley to fly in.
    Open(Craft),
    Rings(Craft),
    /// Any of the flights: choose one.
    Choose,
}

pub struct Challenge {
    pub key: &'static str,
    pub name: &'static str,
    pub does: &'static str,
    pub marks: [f64; 3],
    pub unit: &'static str,
    /// Nearer is better, rather than more.
    pub near: bool,
    pub how: Try,
    /// What a flight did toward it; nothing if it does not count.
    of: fn(&Flown, &Progress) -> Option<f64>,
}

pub const ALL: [Challenge; 8] = [
    Challenge { key: "rings", name: "Round the rings", does: "Win stars on the six ring flights: three on each.", marks: [4.0, 8.0, 12.0], unit: "stars", near: false, how: Try::Choose, of: |_, p| Some(Flight::ALL.iter().map(|&f| p.stars(f) as f64).sum()) },
    Challenge { key: "streak", name: "In a row", does: "Fly rings one after another without a miss.", marks: [10.0, 20.0, 36.0], unit: "rings", near: false, how: Try::Rings(Craft::Sailplane), of: |f, _| Some(f.streak as f64) },
    Challenge { key: "mark", name: "On the mark", does: "Land on the strip, close to the red and white mark.", marks: [150.0, 50.0, 10.0], unit: "m", near: true, how: Try::Open(Craft::Sailplane), of: |f, _| (f.safe && f.on_strip && f.craft != Craft::Wingsuit).then_some(f.from_mark) },
    Challenge { key: "slot", name: "Close to the rock", does: "Proximity points in one wingsuit jump, and a safe landing.", marks: [300.0, 500.0, 800.0], unit: "points", near: false, how: Try::Rings(Craft::Wingsuit), of: |f, _| f.safe.then_some(f.proximity) },
    Challenge { key: "up", name: "Stay up", does: "Time in the air in one flight, and a safe landing.", marks: [10.0, 20.0, 40.0], unit: "min", near: false, how: Try::Open(Craft::Sailplane), of: |f, _| f.safe.then_some(f.tally.up / 60.0) },
    Challenge { key: "gain", name: "Height gained", does: "Climb this far above your lowest point, and land safely.", marks: [400.0, 900.0, 1500.0], unit: "m", near: false, how: Try::Open(Craft::Sailplane), of: |f, _| f.safe.then_some(f.tally.gain) },
    Challenge { key: "far", name: "Far away", does: "Get this far from where you began, and land safely, anywhere.", marks: [5.0, 12.0, 25.0], unit: "km", near: false, how: Try::Open(Craft::Sailplane), of: |f, _| f.safe.then_some(f.tally.far / 1000.0) },
    Challenge { key: "back", name: "There and back", does: "Get this far away, then land back on the club's strip.", marks: [4.0, 8.0, 14.0], unit: "km", near: false, how: Try::Open(Craft::Sailplane), of: |f, _| (f.safe && f.on_strip).then_some(f.tally.far / 1000.0) },
];

impl Challenge {
    fn best_key(&self) -> String {
        format!("board.{}", self.key)
    }

    pub fn best(&self, p: &Progress) -> Option<f64> {
        p.get(&self.best_key()).and_then(|v| v.parse().ok())
    }

    /// How many of the three marks this much is worth.
    pub fn level(&self, v: f64) -> usize {
        self.marks.iter().take_while(|&&m| if self.near { v <= m } else { v >= m }).count()
    }

    pub fn won(&self, p: &Progress) -> usize {
        self.best(p).map_or(0, |v| self.level(v))
    }

    pub fn show(&self, v: f64) -> String {
        // to what is reached, never rounded up to a mark not made
        let v = if self.near { v } else { (v * 10.0 + 1e-6).floor() / 10.0 };
        if self.unit == "km" || self.unit == "min" { format!("{v:.1} {}", self.unit) } else if self.near { format!("{v:.1} {}", self.unit) } else { format!("{:.0} {}", v.floor(), self.unit) }
    }
}

/// Medals won, of 24.
pub fn count(p: &Progress) -> usize {
    ALL.iter().map(|c| c.won(p)).sum()
}

/// The badge: the best mark reached in every challenge.
pub fn badge(p: &Progress) -> Option<&'static str> {
    let l = ALL.iter().map(|c| c.won(p)).min().unwrap_or(0);
    (l > 0).then(|| MARKS[l - 1])
}

/// Put a flight on the board: what it won that was not won before.
pub fn enter(p: &mut Progress, f: &Flown) -> Vec<(&'static str, &'static str)> {
    let mut new = Vec::new();
    for c in &ALL {
        let Some(v) = (c.of)(f, p) else { continue };
        let had = c.won(p);
        if c.best(p).is_none_or(|b| if c.near { v < b } else { v > b }) {
            p.set(&c.best_key(), v);
        }
        let has = c.won(p);
        if has > had {
            new.push((c.name, MARKS[has - 1]));
        }
    }
    p.save();
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::SIZE;

    fn flown(tally: Tally) -> Flown {
        Flown { tally, craft: Craft::Sailplane, safe: true, on_strip: true, from_mark: 30.0, streak: 12, proximity: 0.0 }
    }

    #[test]
    fn a_flight_is_measured_across_the_lands_edge() {
        let mut t = Tally::default();
        // 30 km east, down 200 m then up 950
        for i in 0..=3000 {
            let y = if i < 1000 { 1000.0 - i as f64 * 0.2 } else { 800.0 + (i - 1000) as f64 * 0.475 };
            t.fly(Vec3::new((i as f64 * 10.0).rem_euclid(SIZE), y, 5.0), 0.4);
        }
        assert!((t.far - 30_000.0).abs() < 1.0, "{}", t.far);
        assert!((t.gain - 950.0).abs() < 1.0, "{}", t.gain);
        let mut p = Progress::default();
        let new = enter(&mut p, &flown(t));
        assert!(new.contains(&("Far away", "diamond")) && new.contains(&("Height gained", "gold")) && new.contains(&("On the mark", "gold")) && new.contains(&("In a row", "silver")), "{new:?}");
        assert!(enter(&mut p, &flown(t)).is_empty(), "won twice");
        // a worse flight takes nothing away
        let n = count(&p);
        enter(&mut p, &Flown { from_mark: 140.0, streak: 1, ..flown(Tally::default()) });
        assert_eq!(count(&p), n);
    }

    #[test]
    fn a_crash_wins_nothing_that_needs_a_landing() {
        let mut t = Tally::default();
        t.fly(Vec3::new(0.0, 500.0, 0.0), 0.0);
        t.fly(Vec3::new(9000.0, 2500.0, 0.0), 3600.0);
        let mut p = Progress::default();
        let new = enter(&mut p, &Flown { safe: false, on_strip: false, streak: 0, ..flown(t) });
        assert!(new.is_empty(), "{new:?}");
        assert_eq!(badge(&p), None);
    }
}
