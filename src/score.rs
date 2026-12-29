//! The game on top of the flying: points for rings (more for a streak of
//! them), bonus rings off the line, the wingsuit's proximity, the time and
//! the landing; stars for how well a flight went; and the best of each
//! flight, kept between runs with the settings.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::glider::{Craft, Kind, Trick};
use crate::lines::Line;

/// One of the flights with rings, a score and a best: a craft's own, or for
/// the wingsuit one of its lines.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Flight {
    pub craft: Craft,
    pub line: Line,
}

impl From<Craft> for Flight {
    fn from(craft: Craft) -> Flight {
        Flight { craft, line: Line::Gorge }
    }
}

impl From<Line> for Flight {
    fn from(line: Line) -> Flight {
        Flight { craft: Craft::Wingsuit, line }
    }
}

impl Flight {
    pub const ALL: [Flight; 6] = {
        const fn f(craft: Craft, line: Line) -> Flight {
            Flight { craft, line }
        }
        [f(Craft::Sailplane, Line::Gorge), f(Craft::HangGlider, Line::Gorge), f(Craft::Paraglider, Line::Gorge), f(Craft::Wingsuit, Line::Gorge), f(Craft::Wingsuit, Line::Needles), f(Craft::Wingsuit, Line::Steps)]
    };

    pub fn name(self) -> &'static str {
        match (self.craft, self.line) {
            (Craft::Sailplane, _) => "Sailplane",
            (Craft::HangGlider, _) => "Hang glider",
            (Craft::Paraglider, _) => "Paraglider",
            (_, Line::Gorge) => "Wingsuit: Gorge",
            (_, Line::Needles) => "Wingsuit: Needles",
            (_, Line::Steps) => "Wingsuit: Steps",
        }
    }
}

pub const RING: f64 = 100.0;
pub const BONUS: f64 = 250.0;

/// Seconds a pilot who flies it well takes: to the landing for the
/// gliders, to the last ring for the wingsuit. (The test autopilot has to
/// beat these.)
pub fn par(f: impl Into<Flight>) -> f64 {
    let f = f.into();
    match f.craft {
        Craft::Sailplane => 840.0,
        Craft::HangGlider => 800.0,
        Craft::Paraglider => 1100.0,
        _ if f.line == Line::Needles => 52.0,
        _ if f.line == Line::Steps => 50.0,
        Craft::Wingsuit | Craft::Canopy => 56.0,
    }
}

/// The key a flight's best is filed under.
pub fn key(f: impl Into<Flight>) -> &'static str {
    let f = f.into();
    match f.craft {
        Craft::Sailplane => "sailplane",
        Craft::HangGlider => "hang",
        Craft::Paraglider => "para",
        _ if f.line == Line::Needles => "needles",
        _ if f.line == Line::Steps => "steps",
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
    /// Points for tricks, how many, and how many trick gates were flown
    /// with the trick they ask for.
    pub tricks: f64,
    pub trick_n: usize,
    pub gates: usize,
    /// The last trick, and how many times running it has been done.
    last: Option<(Trick, i32)>,
    /// A short line to show by the craft: "+120 x1.2".
    pub popup: Option<(String, Instant)>,
}

impl Score {
    /// The streak's multiplier: 1 for the first ring, up 0.2 a ring to 4.
    pub fn mult(&self) -> f64 {
        (1.0 + self.streak.saturating_sub(1) as f64 * 0.2).min(4.0)
    }

    pub fn total(&self) -> f64 {
        self.rings + self.bonus + self.proximity + self.tricks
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

    /// A trick finished: more near the rock and on a streak, half as much
    /// each time the same one is done again.
    pub fn trick(&mut self, k: Trick, clearance: f64) {
        let again = match self.last {
            Some((l, n)) if l == k => n + 1,
            _ => 0,
        };
        self.last = Some((k, again));
        let near = (1.0 - clearance / 60.0).max(0.0);
        let p = if k.kind() == Kind::Roll { 100.0 } else { 150.0 } * self.mult() * (1.0 + near) * 0.5f64.powi(again);
        self.tricks += p;
        self.trick_n += 1;
        self.pop(format!("+{p:.0}  {}{}", k.name(), if near > 0.0 { ", close to the rock!" } else if again > 0 { " again" } else { "" }));
    }

    /// A trick gate flown with the trick it asks for.
    pub fn gate(&mut self) {
        let p = 300.0 * self.mult();
        self.tricks += p;
        self.gates += 1;
        self.pop(format!("+{p:.0}  trick gate!  faster!"));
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
    pub flight: Flight,
    /// Trick gates on the line.
    pub gates_of: usize,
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
    let wingsuit = e.flight.craft == Craft::Wingsuit;
    let done = e.rings >= e.of;
    let mut lines = vec![(format!("Rings {} of {}, best streak {}", e.rings - e.missed.min(e.rings), e.of, sc.best_streak), Some(sc.rings.round() as i64))];
    if e.bonus_of > 0 {
        lines.push((format!("Bonus rings {} of {}", sc.bonus_got, e.bonus_of), Some(sc.bonus.round() as i64)));
    }
    if wingsuit {
        lines.push(("Proximity".to_string(), Some(sc.proximity.round() as i64)));
    }
    if sc.trick_n > 0 || e.gates_of > 0 {
        let gates = if e.gates_of > 0 { format!(", gates {} of {}", sc.gates, e.gates_of) } else { String::new() };
        lines.push((format!("Tricks {}{gates}", sc.trick_n), Some(sc.tricks.round() as i64)));
    }
    let par = par(e.flight);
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
    let asks = if e.gates_of > 0 {
        let half = e.gates_of.div_ceil(2);
        vec![
            ("Fly the line and land safely".to_string(), done && safe),
            (format!("At most two rings missed, {half} trick gates"), done && safe && e.missed <= 2 && sc.gates >= half),
            (format!("No ring missed, every trick gate, under {}", clock(par)), done && safe && e.missed == 0 && sc.gates >= e.gates_of && e.time <= par),
        ]
    } else if wingsuit {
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

    pub fn stars(&self, f: impl Into<Flight>) -> u8 {
        self.num(&format!("{}.stars", key(f))).unwrap_or(0).clamp(0, 3) as u8
    }

    pub fn best(&self, f: impl Into<Flight>) -> Option<i64> {
        self.num(&format!("{}.best", key(f)))
    }

    pub fn flights(&self, f: impl Into<Flight>) -> i64 {
        self.num(&format!("{}.flights", key(f))).unwrap_or(0)
    }

    /// File a flight's outcome: the best score and the most stars.
    pub fn record(&mut self, f: Flight, o: &mut Outcome) {
        let k = key(f);
        o.best = self.best(f);
        o.new_best = o.best.is_none_or(|b| o.total > b);
        if o.new_best {
            self.set(&format!("{k}.best"), o.total);
        }
        if o.stars > self.stars(f) {
            self.set(&format!("{k}.stars"), o.stars);
        }
        self.set(&format!("{k}.flights"), self.flights(f) + 1);
        self.save();
    }

    /// Where a flight's ghost is kept; none in the tests, as they have no
    /// file.
    pub fn ghost_path(&self, f: Flight) -> Option<PathBuf> {
        self.path.as_ref().map(|p| p.with_file_name(format!("ghost-{}.txt", key(f))))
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
    fn the_same_trick_again_is_worth_less() {
        let mut s = Score::default();
        s.trick(Trick::Back, 100.0);
        assert_eq!(s.tricks, 150.0);
        s.trick(Trick::Back, 100.0);
        assert_eq!(s.tricks, 225.0);
        s.trick(Trick::RollLeft, 0.0);
        assert_eq!(s.tricks, 425.0, "a roll at the rock counts twice");
    }

    #[test]
    fn stars_need_the_ones_before() {
        let s = Score::default();
        let e = Ending { flight: Craft::Sailplane.into(), gates_of: 0, rings: 45, of: 45, missed: 0, bonus_of: 3, time: 700.0, crashed: None, on_strip: false, from_mark: 0.0, sink: 0.5 };
        assert_eq!(outcome(&s, &e).stars, 1, "off the strip: one star");
        let e = Ending { on_strip: true, from_mark: 30.0, ..e };
        assert_eq!(outcome(&s, &e).stars, 3);
        let e = Ending { crashed: Some("x"), ..e };
        assert_eq!(outcome(&s, &e).stars, 0);
    }
}
