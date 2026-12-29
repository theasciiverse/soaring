//! The game on top of the flying: points for rings (more for a streak of
//! them), bonus rings off the line, the wingsuit's proximity, the time and
//! the landing; stars for how well a flight went; and the best of each
//! flight, kept between runs with the settings.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::glider::Craft;

pub const RING: f64 = 100.0;
pub const BONUS: f64 = 250.0;

/// Seconds a pilot who flies it well takes: to the landing for the
/// gliders, to the last ring for the wingsuit. (The test autopilot has to
/// beat these.)
pub fn par(craft: Craft) -> f64 {
    match craft {
        Craft::Sailplane => 840.0,
        Craft::HangGlider => 800.0,
        Craft::Paraglider => 1100.0,
        Craft::Wingsuit | Craft::Canopy => 56.0,
    }
}

/// The key a flight's best is filed under.
pub fn key(craft: Craft) -> &'static str {
    match craft {
        Craft::Sailplane => "sailplane",
        Craft::HangGlider => "hang",
        Craft::Paraglider => "para",
        Craft::Wingsuit | Craft::Canopy => "wingsuit",
    }
}

#[derive(Default)]
pub struct Score {
    pub streak: usize,
    pub best_streak: usize,
    pub rings: f64,
    pub bonus: f64,
    pub bonus_got: usize,
    pub proximity: f64,
    /// A short line to show by the craft: "+120 x1.2".
    pub popup: Option<(String, Instant)>,
}

impl Score {
    /// The streak's multiplier: 1 for the first ring, up 0.2 a ring to 4.
    pub fn mult(&self) -> f64 {
        (1.0 + self.streak.saturating_sub(1) as f64 * 0.2).min(4.0)
    }

    pub fn total(&self) -> f64 {
        self.rings + self.bonus + self.proximity
    }

    fn pop(&mut self, s: String) {
        self.popup = Some((s, Instant::now() + Duration::from_millis(1600)));
    }

    /// A ring flown, `skipped` rings missed on the way to it.
    pub fn ring(&mut self, skipped: usize) {
        if skipped > 0 {
            self.streak = 0;
        }
        self.streak += 1;
        self.best_streak = self.best_streak.max(self.streak);
        let p = RING * self.mult();
        self.rings += p;
        let s = if self.streak >= 2 { format!("+{p:.0}  streak x{:.1}", self.mult()) } else { format!("+{p:.0}") };
        self.pop(s);
    }

    pub fn bonus_ring(&mut self) {
        let p = BONUS * self.mult();
        self.bonus += p;
        self.bonus_got += 1;
        self.pop(format!("+{p:.0}  bonus ring!"));
    }

    /// The wingsuit close to the rock: points by the second, more the
    /// closer, none beyond 60 m.
    pub fn near(&mut self, clearance: f64, dt: f64) {
        if clearance < 60.0 {
            self.proximity += 50.0 * (1.0 - clearance / 60.0) * dt;
        }
    }
}

/// How a flight ended, scored.
pub struct Outcome {
    pub title: &'static str,
    /// What was done, and the points for it (none in an open flight).
    pub lines: Vec<(String, Option<i64>)>,
    pub total: i64,
    pub stars: u8,
    /// What each star asks, and whether it was met.
    pub asks: Vec<(String, bool)>,
    pub best: Option<i64>,
    pub new_best: bool,
    pub open: bool,
    /// Won on the challenge board: which challenge, which mark.
    pub medals: Vec<(&'static str, &'static str)>,
}

pub struct Ending {
    pub craft: Craft,
    pub rings: usize,
    pub of: usize,
    pub missed: usize,
    pub bonus_of: usize,
    /// Seconds, to the landing (gliders) or the last ring (wingsuit).
    pub time: f64,
    pub crashed: Option<&'static str>,
    pub on_strip: bool,
    /// Metres from the landing mark, for a landing on the strip.
    pub from_mark: f64,
    /// Sink at touchdown, m/s.
    pub sink: f64,
}

/// An open flight, with no rings and no score: what it did, and how it
/// ended. It wins what it wins on the challenge board.
pub fn open_outcome(up: f64, gain: f64, far: f64, e: &Ending) -> Outcome {
    let mut lines = vec![(format!("In the air {}", clock(up)), None), (format!("Climbed {gain:.0} m from the lowest point"), None), (format!("Farthest from the start {:.1} km", far / 1000.0), None)];
    let title = match e.crashed {
        Some(_) => "CRASHED",
        None if e.on_strip => "BACK AT THE CLUB",
        None => "LANDED OUT",
    };
    if e.crashed.is_none() && e.on_strip {
        lines.push((format!("Down {:.0} m from the mark, at {:.1} m/s", e.from_mark, e.sink), None));
    }
    Outcome { title, lines, total: 0, stars: 0, asks: Vec::new(), best: None, new_best: false, open: true, medals: Vec::new() }
}

pub fn outcome(sc: &Score, e: &Ending) -> Outcome {
    let wingsuit = e.craft == Craft::Wingsuit || e.craft == Craft::Canopy;
    let done = e.rings >= e.of;
    let mut lines = vec![(format!("Rings {} of {}, best streak {}", e.rings - e.missed.min(e.rings), e.of, sc.best_streak), Some(sc.rings.round() as i64))];
    if e.bonus_of > 0 {
        lines.push((format!("Bonus rings {} of {}", sc.bonus_got, e.bonus_of), Some(sc.bonus.round() as i64)));
    }
    if wingsuit {
        lines.push(("Proximity".to_string(), Some(sc.proximity.round() as i64)));
    }
    let par = par(e.craft);
    let mut landing = 0.0;
    let mut time_pts = 0.0;
    if e.crashed.is_none() {
        if wingsuit {
            landing = 500.0;
            lines.push(("Safe landing under the canopy".to_string(), Some(500)));
        } else if e.on_strip {
            let spot = 1000.0 * (1.0 - e.from_mark / 200.0).max(0.0);
            let soft = 300.0 * (1.0 - e.sink / 2.5).clamp(0.0, 1.0);
            landing = 500.0 + spot + soft;
            lines.push((format!("Landing on the strip, {:.0} m from the mark", e.from_mark), Some((500.0 + spot).round() as i64)));
            lines.push((format!("Touchdown at {:.1} m/s", e.sink), Some(soft.round() as i64)));
        } else {
            landing = 100.0;
            lines.push(("Landed out in a paddock".to_string(), Some(100)));
        }
        if done {
            // full at par, nothing at one and a half times par
            time_pts = 1500.0 * ((par * 1.5 - e.time) / (par * 0.5)).clamp(0.0, 1.0);
            lines.push((format!("Time {} (par {})", clock(e.time), clock(par)), Some(time_pts.round() as i64)));
        }
    }
    let total = (sc.total() + landing + time_pts).round() as i64;
    let safe = e.crashed.is_none();
    let asks = if wingsuit {
        vec![
            ("Fly the line and land safely".to_string(), done && safe),
            ("At most one ring missed, 300 proximity".to_string(), done && safe && e.missed <= 1 && sc.proximity >= 300.0),
            (format!("No ring missed, every bonus ring, under {}", clock(par)), done && safe && e.missed == 0 && sc.bonus_got >= e.bonus_of && e.time <= par),
        ]
    } else {
        vec![
            ("Fly every ring and land safely".to_string(), done && safe),
            ("At most two rings missed, land on the strip".to_string(), done && safe && e.missed <= 2 && e.on_strip),
            (format!("No ring missed, under {}, within 50 m of the mark", clock(par)), done && safe && e.missed == 0 && e.on_strip && e.time <= par && e.from_mark <= 50.0),
        ]
    };
    // each star needs the ones before it
    let stars = asks.iter().take_while(|(_, ok)| *ok).count() as u8;
    let title = match e.crashed {
        Some(_) => "CRASHED",
        None if wingsuit => "DOWN SAFE",
        None if e.on_strip && done => "HOME!",
        None if e.on_strip => "BACK AT THE CLUB",
        None => "LANDED OUT",
    };
    Outcome { title, lines, total, stars, asks, best: None, new_best: false, open: false, medals: Vec::new() }
}

pub fn clock(t: f64) -> String {
    let s = t.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// A number with its thousands apart: 14 500.
pub fn thousands(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// The best of each flight, and the settings, in a small text file.
#[derive(Default)]
pub struct Progress {
    vals: BTreeMap<String, String>,
    path: Option<PathBuf>,
}

fn data_dir() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        env("APPDATA").map(|p| p.join("soaring"))
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|p| p.join("Library/Application Support/soaring"))
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|p| p.join(".local/share"))).map(|p| p.join("soaring"))
    }
}

impl Progress {
    /// The player's file: read it if there is one.
    pub fn load() -> Progress {
        let path = data_dir().map(|d| d.join("progress.txt"));
        let mut vals = BTreeMap::new();
        if let Some(text) = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) {
            for line in text.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    vals.insert(k.trim().to_string(), v.trim().to_string());
                }
            }
        }
        log::info!("progress from {path:?}: {} entries", vals.len());
        Progress { vals, path }
    }

    pub fn get(&self, k: &str) -> Option<&str> {
        self.vals.get(k).map(|s| s.as_str())
    }

    pub fn num(&self, k: &str) -> Option<i64> {
        self.get(k).and_then(|v| v.parse().ok())
    }

    pub fn set(&mut self, k: &str, v: impl ToString) {
        self.vals.insert(k.to_string(), v.to_string());
    }

    pub fn stars(&self, craft: Craft) -> u8 {
        self.num(&format!("{}.stars", key(craft))).unwrap_or(0).clamp(0, 3) as u8
    }

    pub fn best(&self, craft: Craft) -> Option<i64> {
        self.num(&format!("{}.best", key(craft)))
    }

    pub fn flights(&self, craft: Craft) -> i64 {
        self.num(&format!("{}.flights", key(craft))).unwrap_or(0)
    }

    /// File a flight's outcome: the best score and the most stars.
    pub fn record(&mut self, craft: Craft, o: &mut Outcome) {
        let k = key(craft);
        o.best = self.best(craft);
        o.new_best = o.best.is_none_or(|b| o.total > b);
        if o.new_best {
            self.set(&format!("{k}.best"), o.total);
        }
        if o.stars > self.stars(craft) {
            self.set(&format!("{k}.stars"), o.stars);
        }
        self.set(&format!("{k}.flights"), self.flights(craft) + 1);
        self.save();
    }

    /// Where a flight's ghost is kept; none in the tests, as they have no
    /// file.
    pub fn ghost_path(&self, craft: Craft) -> Option<PathBuf> {
        self.path.as_ref().map(|p| p.with_file_name(format!("ghost-{}.txt", key(craft))))
    }

    pub fn save(&self) {
        let Some(p) = &self.path else { return };
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let text: String = self.vals.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        if let Err(e) = std::fs::write(p, text) {
            log::warn!("cannot save progress to {p:?}: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_streak_builds_and_a_miss_breaks_it() {
        let mut s = Score::default();
        for _ in 0..6 {
            s.ring(0);
        }
        assert_eq!(s.streak, 6);
        assert!((s.mult() - 2.0).abs() < 1e-9);
        assert!((s.rings - 100.0 * (1.0 + 1.2 + 1.4 + 1.6 + 1.8 + 2.0)).abs() < 1e-6);
        s.ring(1);
        assert_eq!(s.streak, 1);
        assert_eq!(s.best_streak, 6);
    }

    #[test]
    fn stars_need_the_ones_before() {
        let s = Score::default();
        let e = Ending { craft: Craft::Sailplane, rings: 45, of: 45, missed: 0, bonus_of: 3, time: 700.0, crashed: None, on_strip: false, from_mark: 0.0, sink: 0.5 };
        assert_eq!(outcome(&s, &e).stars, 1, "off the strip: one star");
        let e = Ending { on_strip: true, from_mark: 30.0, ..e };
        assert_eq!(outcome(&s, &e).stars, 3);
        let e = Ending { crashed: Some("x"), ..e };
        assert_eq!(outcome(&s, &e).stars, 0);
    }
}
