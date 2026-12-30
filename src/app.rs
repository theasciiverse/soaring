//! The game: the glider, the air, the course, the views and the HUD.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use log::{debug, info};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};

use crate::air::{wrap_delta, Air};
use crate::audio::{Live, Sfx};
use crate::blit::Blitter;
use crate::board::{self, Flown, Tally, Try};
use crate::camera::Camera;
use crate::club::{self, Club, Place, Room, PLACES};
use crate::course::Course;
use crate::field::{self, Field};
use crate::ghost::Ghost;
use crate::glider::{Controls, Craft, Glider, Kind, State, Trick};
use crate::lines::{self, Line};
use crate::math::Vec3;
use crate::pad::{Button, PadState};
use crate::render::{Inside, Overlay, Renderer, Scene};
use crate::score::{self, thousands, Ending, Flight, Outcome, Progress, Score};
use crate::terrain::Terrain;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Act {
    RollLeft,
    RollRight,
    Faster,
    Slower,
    Brakes,
}

/// The menus: the title, where a flight is chosen, and the one a flight
/// pauses into.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MenuKind {
    Title,
    Pause,
    /// The flight scored, after a landing or a crash.
    Results,
}

/// What sounds: everything, all but the vario's tones, or nothing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sound {
    All,
    NoVario,
    Off,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Item {
    Resume,
    Again,
    Fly(Flight),
    Choose,
    Invert,
    Level,
    ViewItem,
    MapItem,
    SoundItem,
    GhostItem,
    Drawing,
    Help,
    Quit,
}

pub struct Menu {
    pub kind: MenuKind,
    sel: usize,
}

impl Menu {
    fn items(&self) -> Vec<Item> {
        let mut v = match self.kind {
            MenuKind::Title => Flight::ALL.map(Item::Fly).to_vec(),
            MenuKind::Pause => vec![Item::Resume, Item::Again, Item::Choose],
            MenuKind::Results => return vec![Item::Again, Item::Choose, Item::Quit],
        };
        v.extend([Item::Invert, Item::Level, Item::ViewItem, Item::MapItem, Item::SoundItem, Item::GhostItem, Item::Drawing, Item::Help, Item::Quit]);
        v
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View {
    Chase,
    Cockpit,
}

pub struct App {
    pub terrain: Terrain,
    pub air: Air,
    pub glider: Glider,
    pub course: Course,
    pub renderer: Renderer,
    pub view: View,
    pub sun: Vec3,
    pub time: f64,
    pub paused: bool,
    pub help: bool,
    pub auto_level: bool,
    pub invert: bool,
    /// The small map in the corner.
    pub map: bool,
    pub sound: Sound,
    /// Whether there is a sound device to play it on.
    pub sound_ok: bool,
    /// Effects waiting for the main loop to play them.
    sfx: Vec<Sfx>,
    /// Fly against the best run so far.
    pub show_ghost: bool,
    ghost: Option<Ghost>,
    /// This run, as it is flown.
    run: Ghost,
    pub quit: bool,
    pub menu: Option<Menu>,
    /// The pads now, from the main loop.
    pad: PadState,
    /// A stick held up or down in a menu: which way, and when it moves on.
    nav: Option<(i32, Instant)>,
    /// The clubhouse, between flights.
    pub club: Option<Club>,
    /// Its room, built when first looked at.
    room: Option<Room>,
    field: Field,
    /// An open flight: no rings, the whole valley to fly in.
    pub open: bool,
    tally: Tally,
    /// Which jump, in the wingsuit.
    line: Line,
    /// A trick asked for while another is under way.
    next_trick: Option<Trick>,
    /// The last trick finished, and when.
    tricked: Option<(Trick, f64)>,
    /// A trick gate just flown with no trick: until when it still counts.
    owed: Option<(Kind, f64)>,
    pub score: Score,
    /// The bests and the settings; saved only when it has a file (the
    /// game itself, not the tests).
    pub progress: Progress,
    outcome: Option<Outcome>,
    /// When the flight ended, to show the results a moment later.
    ended: Option<Instant>,
    /// Time of the last ring (the wingsuit's time is to there).
    last_ring_at: f64,
    releases: bool,
    held: HashMap<Act, Instant>,
    /// The keys' roll and pitch, building up while held.
    keys: (f64, f64),
    msg: String,
    msg_until: Instant,
    course_start: f64,
    finished: Option<f64>,
    cam_offset: Vec3,
    leg: usize,
}

impl App {
    pub fn new(blitter: Blitter, releases: bool) -> App {
        let t0 = Instant::now();
        let terrain = Terrain::generate();
        info!("terrain generated in {:.0} ms, highest point {:.0} m", t0.elapsed().as_secs_f64() * 1000.0, terrain.max_h);
        // the sun in the north-west, for an afternoon in the southern hemisphere
        let sun = Vec3::new(-0.42, 0.62, 0.66).normalize();
        let mut air = Air::new(&terrain, sun, 6.7);
        let course = Course::home_valley(&terrain, &mut air);
        let (pos, yaw) = course.start;
        let glider = Glider::new(Craft::Sailplane, pos, yaw);
        let app = App {
            terrain,
            air,
            glider,
            course,
            renderer: Renderer::new(blitter),
            view: View::Chase,
            sun,
            time: 0.0,
            paused: false,
            help: false,
            auto_level: true,
            invert: false,
            map: true,
            sound: Sound::All,
            sound_ok: true,
            sfx: Vec::new(),
            show_ghost: true,
            ghost: None,
            run: Ghost::default(),
            quit: false,
            menu: None,
            pad: PadState::default(),
            nav: None,
            club: Some(Club::default()),
            room: None,
            field: Field::new(sun),
            open: false,
            tally: Tally::default(),
            line: Line::Gorge,
            next_trick: None,
            tricked: None,
            owed: None,
            score: Score::default(),
            progress: Progress::default(),
            outcome: None,
            ended: None,
            last_ring_at: 0.0,
            releases,
            held: HashMap::new(),
            keys: (0.0, 0.0),
            msg: String::new(),
            msg_until: Instant::now(),
            course_start: 0.0,
            finished: None,
            cam_offset: Vec3::new(0.0, 4.5, -19.0),
            leg: 0,
        };
        app
    }

    /// The craft chosen: the one flying, or the wingsuit under its canopy.
    pub fn chosen(&self) -> Craft {
        if self.glider.craft == Craft::Canopy {
            Craft::Wingsuit
        } else {
            self.glider.craft
        }
    }

    /// The flight under way.
    pub fn flight(&self) -> Flight {
        Flight { craft: self.chosen(), line: self.line }
    }

    pub fn restart(&mut self) {
        if self.open {
            self.start_open(self.chosen());
        } else {
            self.start(self.flight());
        }
    }

    /// A flight with no rings: off tow over the club, to go anywhere.
    pub fn start_open(&mut self, craft: Craft) {
        self.start(craft);
        self.open = true;
        self.course.rings.clear();
        self.course.bonus.clear();
        self.course.bonus_got.clear();
        self.ghost = None;
        self.say("An open flight: no rings, just the valley. Look for a cloud.", 6.0);
    }

    /// Back to the clubhouse.
    pub fn enter_club(&mut self) {
        info!("the clubhouse");
        self.menu = None;
        self.help = false;
        self.held.clear();
        self.ended = None;
        self.msg.clear();
        self.score.popup = None;
        // (the board may have won a medal since the room was last seen)
        self.room = None;
        self.club = Some(Club::default());
        self.renderer.reset();
    }

    /// A new flight.
    pub fn start(&mut self, flight: impl Into<Flight>) {
        let Flight { craft, line } = flight.into();
        self.line = line;
        (self.next_trick, self.tricked, self.owed) = (None, None, None);
        // each craft flies its own day: the wind it would be flown in
        let wind = match craft {
            Craft::Sailplane => 6.7,
            Craft::HangGlider => 4.5,
            Craft::Paraglider => 3.5,
            Craft::Wingsuit | Craft::Canopy => 2.0,
        };
        let mut air = Air::new(&self.terrain, self.sun, wind);
        self.course = match craft {
            Craft::Sailplane => Course::home_valley(&self.terrain, &mut air),
            Craft::HangGlider => Course::slope(&self.terrain, &mut air, true),
            Craft::Paraglider => Course::slope(&self.terrain, &mut air, false),
            _ if line != Line::Gorge => lines::course(line, &self.terrain, &air),
            Craft::Wingsuit | Craft::Canopy => Course::wingsuit(&self.terrain, &air),
        };
        self.air = air;
        self.club = None;
        self.menu = None;
        self.open = false;
        self.tally = Tally::default();
        let (pos, yaw) = self.course.start;
        self.glider = Glider::new(craft, pos, yaw);
        self.time = 0.0;
        self.course_start = 0.0;
        self.finished = None;
        self.leg = 0;
        self.score = Score::default();
        self.run = Ghost::default();
        self.ghost = self.progress.ghost_path(self.flight()).and_then(|p| Ghost::load(&p));
        self.sfx.clear();
        self.outcome = None;
        self.ended = None;
        self.last_ring_at = 0.0;
        self.paused = false;
        self.held.clear();
        self.renderer.reset();
        self.settle_camera();
        info!("start {craft:?}");
        let s = match craft {
            Craft::Sailplane => "Sailplane: off tow at 850 m over the club. Fly through the gold ring.",
            Craft::HangGlider => "Hang glider: off the hill into the wind, then along the face.",
            Craft::Paraglider => "Paraglider: off the hill into the wind, then along the face.",
            _ if line == Line::Needles => "The Needles: roll with z c or the bumpers, flip with f e or the triggers.",
            _ if line == Line::Steps => "The Steps: flip with f e or the triggers, roll with z c or the bumpers.",
            Craft::Wingsuit | Craft::Canopy => "Wingsuit: exit! Dive for speed, follow the rings, pull with p.",
        };
        self.say(s, 6.0);
    }

    /// Chase camera offset for the craft: behind and a little above.
    fn chase_offset(&self) -> Vec3 {
        let (back, up) = match self.glider.craft {
            Craft::Sailplane => (19.0, 4.5),
            Craft::HangGlider => (14.0, 5.0),
            Craft::Paraglider => (13.0, 2.0),
            // (further off in a trick, to see it)
            Craft::Wingsuit if self.glider.trick.is_some() => (10.0, 2.2),
            Craft::Wingsuit => (7.0, 1.6),
            Craft::Canopy => (12.0, 2.0),
        };
        self.glider.nose() * -back + Vec3::new(0.0, up, 0.0)
    }

    fn say(&mut self, s: &str, secs: f64) {
        debug!("message: {s}");
        self.msg = s.to_string();
        self.msg_until = Instant::now() + Duration::from_secs_f64(secs);
    }

    fn act_of(&self, code: KeyCode) -> Option<Act> {
        let (fast, slow) = if self.invert { (Act::Slower, Act::Faster) } else { (Act::Faster, Act::Slower) };
        match code {
            KeyCode::Left | KeyCode::Char('a') | KeyCode::Char('A') => Some(Act::RollLeft),
            KeyCode::Right | KeyCode::Char('d') | KeyCode::Char('D') => Some(Act::RollRight),
            KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('W') => Some(fast),
            KeyCode::Down | KeyCode::Char('s') | KeyCode::Char('S') => Some(slow),
            KeyCode::Char('b') | KeyCode::Char('B') => Some(Act::Brakes),
            _ => None,
        }
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        debug!("key {:?} {:?} {:?}", key.code, key.kind, key.modifiers);
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.quit = true;
            return;
        }
        if self.menu.is_some() || self.help {
            if key.kind != KeyEventKind::Release {
                self.menu_key(key.code);
            }
            return;
        }
        if self.club.is_some() {
            if key.kind != KeyEventKind::Release {
                self.club_key(key.code);
            }
            return;
        }
        if let Some(act) = self.act_of(key.code) {
            let now = Instant::now();
            match key.kind {
                KeyEventKind::Release => {
                    self.held.remove(&act);
                }
                _ if self.releases => {
                    self.held.insert(act, now + Duration::from_secs(3600));
                }
                _ => {
                    // no release events: a press holds for a moment, and
                    // the terminal's key repeat keeps it held
                    let hold = if self.held.contains_key(&act) { 0.12 } else { 0.32 };
                    self.held.insert(act, now + Duration::from_secs_f64(hold));
                }
            }
            return;
        }
        if key.kind == KeyEventKind::Release {
            return;
        }
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.open_menu(MenuKind::Pause),
            KeyCode::Char('h') | KeyCode::Char('?') | KeyCode::F(1) => self.help = !self.help,
            KeyCode::Char(' ') => {
                self.paused = !self.paused;
                info!("paused {}", self.paused);
            }
            KeyCode::Char('v') => self.toggle_view(),
            KeyCode::Char('n') => self.next_drawing(),
            KeyCode::Char('l') => {
                self.toggle_level();
                let s = if self.auto_level { "Easy steering: the stick is how far you lean, let go to fly level." } else { "The bank stays where you leave it, as in a real glider." };
                self.say(s, 3.0);
            }
            KeyCode::Char('i') => {
                self.toggle_invert();
                let s = if self.invert { "Up arrow: nose up, slower." } else { "Up arrow: nose down, faster (as a stick)." };
                self.say(s, 3.0);
            }
            KeyCode::Char('r') => self.restart(),
            KeyCode::Char('1') => self.start(Craft::Sailplane),
            KeyCode::Char('2') => self.start(Craft::HangGlider),
            KeyCode::Char('3') => self.start(Craft::Paraglider),
            KeyCode::Char('4') => self.start(Craft::Wingsuit),
            KeyCode::Char('5') => self.start(Line::Needles),
            KeyCode::Char('6') => self.start(Line::Steps),
            KeyCode::Char('z') | KeyCode::Char('Z') => self.trick(Trick::RollLeft),
            KeyCode::Char('c') | KeyCode::Char('C') => self.trick(Trick::RollRight),
            KeyCode::Char('f') | KeyCode::Char('F') => self.trick(Trick::Front),
            KeyCode::Char('e') | KeyCode::Char('E') => self.trick(Trick::Back),
            KeyCode::Char('p') | KeyCode::Char('P') => self.pull(),
            KeyCode::Char('m') | KeyCode::Char('M') => self.toggle_map(),
            KeyCode::Char('x') | KeyCode::Char('X') => {
                self.next_sound();
                let s = format!("Sound: {}.", self.sound_name());
                self.say(&s, 2.0);
            }
            KeyCode::Char('g') | KeyCode::Char('G') => {
                self.toggle_ghost();
                let s = match (self.show_ghost, self.ghost.is_some()) {
                    (false, _) => "Ghost off.",
                    (true, true) => "Ghost on: your best run flies with you.",
                    (true, false) => "Ghost on: finish a flight, and it flies with you on the next.",
                };
                self.say(s, 3.0);
            }
            _ => {}
        }
    }

    /// How close the rock is: the height above the ground, or the
    /// distance to a wall either side, whichever is nearer.
    pub fn clearance(&self) -> f64 {
        let g = &self.glider;
        let t = &self.terrain;
        let right = Vec3::new(g.yaw.cos(), 0.0, -g.yaw.sin());
        let mut c = g.agl(t);
        for side in [-1.0, 1.0] {
            for d in [6.0, 12.0, 20.0, 30.0, 45.0, 60.0] {
                let p = g.pos + right * (side * d);
                if t.height(p.x, p.z) > g.pos.y - 3.0 {
                    c = c.min(d);
                    break;
                }
            }
        }
        c
    }

    /// Score the flight that just ended, and file it.
    fn end_flight(&mut self) {
        let g = &self.glider;
        let wingsuit = self.chosen() == Craft::Wingsuit;
        let crashed = match g.state {
            State::Crashed(why) => Some(why),
            _ => None,
        };
        let from_mark = self.course.mark.map_or(0.0, |m| (wrap_delta(m.x, g.pos.x).powi(2) + wrap_delta(m.z, g.pos.z).powi(2)).sqrt());
        let e = Ending {
            flight: self.flight(),
            gates_of: self.course.gates.iter().flatten().count(),
            rings: self.course.next,
            of: self.course.rings.len(),
            missed: self.course.missed,
            bonus_of: self.course.bonus.len(),
            time: if wingsuit { self.last_ring_at } else { self.time - self.course_start },
            crashed,
            on_strip: g.on_airfield(),
            from_mark,
            sink: g.touchdown,
        };
        let flown = Flown { tally: self.tally, craft: self.chosen(), safe: crashed.is_none(), on_strip: e.on_strip, from_mark, streak: self.score.best_streak, proximity: self.score.proximity };
        let mut o = if self.open {
            let n = self.progress.flights(self.chosen()) + 1;
            self.progress.set(&format!("{}.flights", score::key(self.chosen())), n);
            score::open_outcome(self.tally.up, self.tally.gain, self.tally.far, &e)
        } else {
            let mut o = score::outcome(&self.score, &e);
            self.progress.record(self.flight(), &mut o);
            o
        };
        o.medals = board::enter(&mut self.progress, &flown);
        // the best run becomes the ghost for the next one
        self.run.record(self.time, &self.glider, true);
        self.run.total = o.total;
        if !self.open && !self.run.rings.is_empty() && self.ghost.as_ref().is_none_or(|b| o.total > b.total) {
            if let Some(p) = self.progress.ghost_path(self.flight()) {
                self.run.save(&p);
            }
        }
        info!("flight over: {} points, {} stars, new best {}", o.total, o.stars, o.new_best);
        self.outcome = Some(o);
        self.ended = Some(Instant::now());
    }

    /// Settings from the saved file, if there are any.
    pub fn load_settings(&mut self) {
        let p = &self.progress;
        if let Some(v) = p.get("set.invert") {
            self.invert = v == "1";
        }
        if let Some(v) = p.get("set.level") {
            self.auto_level = v == "1";
        }
        if let Some(v) = p.get("set.view") {
            self.view = if v == "cockpit" { View::Cockpit } else { View::Chase };
        }
        if let Some(v) = p.get("set.map") {
            self.map = v == "1";
        }
        if let Some(v) = p.get("set.sound") {
            self.sound = match v {
                "off" => Sound::Off,
                "novario" => Sound::NoVario,
                _ => Sound::All,
            };
        }
        if let Some(v) = p.get("set.ghost") {
            self.show_ghost = v == "1";
        }
        if let Some(b) = p.get("set.drawing").and_then(Blitter::parse) {
            self.renderer.blitter = b;
        }
    }

    fn save_settings(&mut self) {
        let b = |v: bool| if v { "1" } else { "0" };
        self.progress.set("set.invert", b(self.invert));
        self.progress.set("set.level", b(self.auto_level));
        self.progress.set("set.view", if self.view == View::Cockpit { "cockpit" } else { "chase" });
        self.progress.set("set.drawing", self.renderer.blitter.short());
        self.progress.set("set.map", b(self.map));
        self.progress.set("set.ghost", b(self.show_ghost));
        let s = match self.sound {
            Sound::All => "all",
            Sound::NoVario => "novario",
            Sound::Off => "off",
        };
        self.progress.set("set.sound", s);
        self.progress.save();
    }

    /// Do a trick, or line it up behind the one under way.
    pub fn trick(&mut self, k: Trick) {
        if self.paused {
            return;
        }
        if !self.glider.start_trick(k) {
            if self.glider.trick.is_some_and(|(_, p)| p > 0.4) {
                self.next_trick = Some(k);
            }
            return;
        }
        debug!("trick {k:?}");
        self.sfx.push(Sfx::Whoosh);
        if self.owed.is_some_and(|(ask, until)| ask == k.kind() && self.time <= until) {
            self.gate_done();
        }
    }

    /// A trick gate flown as it asks: points, and a push.
    fn gate_done(&mut self) {
        self.owed = None;
        self.score.gate();
        self.glider.push = 16.0;
        self.sfx.push(Sfx::Bonus);
    }

    /// After each step of a flight: tricks finished, and stone flown into.
    pub fn after_step(&mut self) {
        if let Some(k) = self.glider.done.take() {
            self.tricked = Some((k, self.time));
            let c = self.clearance();
            self.score.trick(k, c);
            if let Some(n) = self.next_trick.take() {
                self.trick(n);
            }
        }
        if self.glider.state == State::Flying && self.course.arches.iter().any(|a| a.hits(self.glider.pos)) {
            self.glider.state = State::Crashed("Into the arch. It has stood there longer than you.");
        }
    }

    /// Ring `i` just flown: if it asks for a trick, is it being done, or was
    /// it a moment ago?
    pub fn at_gate(&mut self, i: usize) {
        let Some(ask) = self.course.gate(i) else { return };
        let now = self.glider.trick.map(|(k, _)| k).or(self.tricked.filter(|(_, t)| self.time - t < 1.2).map(|(k, _)| k));
        if now.is_some_and(|k| k.kind() == ask) {
            self.gate_done();
        } else {
            self.owed = Some((ask, self.time + 0.8));
        }
    }

    fn pull(&mut self) {
        if self.glider.deploy() {
            info!("canopy open");
            self.sfx.push(Sfx::Canopy);
            self.say("Canopy open. Steer for a flat spot and land.", 5.0);
        }
    }

    fn next_sound(&mut self) {
        self.sound = match self.sound {
            Sound::All => Sound::NoVario,
            Sound::NoVario => Sound::Off,
            Sound::Off => Sound::All,
        };
        self.save_settings();
    }

    fn sound_name(&self) -> &'static str {
        match self.sound {
            _ if !self.sound_ok => "none here",
            Sound::All => "on",
            Sound::NoVario => "on, no vario",
            Sound::Off => "off",
        }
    }

    fn toggle_ghost(&mut self) {
        self.show_ghost = !self.show_ghost;
        self.save_settings();
    }

    /// The best run's craft at this moment of the flight.
    fn ghost_now(&self) -> Option<Glider> {
        if !self.show_ghost {
            return None;
        }
        self.ghost.as_ref()?.at(self.time, self.chosen())
    }

    /// What the air and the craft sound like now.
    pub fn sounding(&self) -> Live {
        let g = &self.glider;
        if self.sound == Sound::Off || self.paused || self.help {
            return Live::default();
        }
        if self.club.is_some() {
            // a breeze through the clubhouse door
            return Live { wind: 0.07, bright: 0.05, ..Live::default() };
        }
        if self.menu.is_some() {
            return Live::default();
        }
        match g.state {
            State::Crashed(_) => return Live::default(),
            State::Landed => return Live { rolling: (g.v / 20.0).min(1.0) as f32, ..Live::default() },
            State::Flying => {}
        }
        // the speeds the wind grows over, and how much of it the pilot
        // hears: a sailplane's is behind glass, a wingsuit's all round
        let (lo, hi, gain) = match g.craft {
            Craft::Sailplane => (15.0, 60.0, 0.55),
            Craft::HangGlider => (6.0, 26.0, 0.7),
            Craft::Paraglider => (5.0, 18.0, 0.55),
            Craft::Wingsuit => (25.0, 80.0, 1.0),
            Craft::Canopy => (4.0, 18.0, 0.6),
        };
        let x = ((g.v - lo) / (hi - lo)).clamp(0.0, 1.0);
        // falling is all a wingsuit and its canopy do: no vario on them.
        // Nor a sink tone for sink the brakes were asked for.
        let vario = (self.sound == Sound::All && !matches!(g.craft, Craft::Wingsuit | Craft::Canopy)).then_some(if g.brakes { g.vario.max(-1.0) } else { g.vario } as f32);
        Live {
            vario,
            wind: (gain * (0.12 + 0.88 * x.powf(1.4))) as f32,
            bright: x as f32,
            rough: g.shake as f32,
            brakes: g.brakes && g.craft == Craft::Sailplane,
            stalled: g.stalled,
            rolling: 0.0,
        }
    }

    /// The effects since the last time.
    pub fn take_sfx(&mut self) -> Vec<Sfx> {
        let v = std::mem::take(&mut self.sfx);
        if self.sound == Sound::Off {
            Vec::new()
        } else {
            v
        }
    }

    fn toggle_view(&mut self) {
        self.view = if self.view == View::Chase { View::Cockpit } else { View::Chase };
        info!("view {:?}", self.view);
        self.save_settings();
    }

    fn next_drawing(&mut self) {
        self.renderer.blitter = self.renderer.blitter.next();
        let name = self.renderer.blitter.name();
        info!("blitter {name}");
        self.save_settings();
        if self.menu.is_none() {
            self.say(&format!("Drawn in {name}."), 2.0);
        }
    }

    fn toggle_level(&mut self) {
        self.auto_level = !self.auto_level;
        self.save_settings();
    }

    fn toggle_invert(&mut self) {
        self.invert = !self.invert;
        self.held.clear();
        self.save_settings();
    }

    pub fn open_menu(&mut self, kind: MenuKind) {
        info!("menu {kind:?}");
        self.held.clear();
        self.menu = Some(Menu { kind, sel: 0 });
    }

    fn club_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Left | KeyCode::Char('a') | KeyCode::BackTab => self.club_turn(-1),
            KeyCode::Right | KeyCode::Char('d') | KeyCode::Tab => self.club_turn(1),
            KeyCode::Up | KeyCode::Char('w') => self.club_up_down(-1),
            KeyCode::Down | KeyCode::Char('s') => self.club_up_down(1),
            KeyCode::Enter | KeyCode::Char(' ') => self.club_act(),
            KeyCode::Esc | KeyCode::Backspace => self.club_back(),
            KeyCode::Char('q') => {
                if self.club.as_ref().is_some_and(|c| c.close) {
                    self.club_back();
                } else {
                    self.quit = true;
                }
            }
            KeyCode::Char('h') | KeyCode::Char('?') | KeyCode::F(1) => self.help = true,
            KeyCode::Char('n') => self.next_drawing(),
            KeyCode::Char('x') => self.next_sound(),
            KeyCode::Char(c @ '1'..='6') => self.start(Flight::ALL[c as usize - '1' as usize]),
            _ => {}
        }
    }

    /// Turn to the next thing in the room.
    fn club_turn(&mut self, d: i32) {
        let Some(c) = self.club.as_mut() else { return };
        c.at = (c.at as i32 + d).rem_euclid(PLACES.len() as i32) as usize;
        c.close = false;
        c.page = 0;
        self.sfx.push(Sfx::Click);
    }

    /// Up and down: along the board's challenges, or closer and back.
    fn club_up_down(&mut self, d: i32) {
        let Some(c) = self.club.as_mut() else { return };
        if c.close && c.place() == Place::Board {
            c.page = (c.page as i32 + d).rem_euclid(board::ALL.len() as i32) as usize;
            self.sfx.push(Sfx::Click);
        } else if d < 0 && !c.close {
            self.club_act();
        } else if d > 0 {
            self.club_back();
        }
    }

    fn club_back(&mut self) {
        let Some(c) = self.club.as_mut() else { return };
        if c.close {
            c.close = false;
            c.page = 0;
            self.sfx.push(Sfx::Click);
        } else {
            self.open_menu(MenuKind::Title);
        }
    }

    /// Talk to who is there, read what is there, or go through the door.
    fn club_act(&mut self) {
        let Some(c) = self.club.as_mut() else { return };
        let at = c.place();
        self.sfx.push(Sfx::Click);
        if !c.close {
            c.page = 0;
            c.said = 0.0;
            if at == Place::Door {
                self.open_menu(MenuKind::Title);
            } else {
                c.close = true;
            }
            return;
        }
        if at.talks() {
            c.page += 1;
            c.said = 0.0;
            if c.page >= club::lines(at, &self.progress).len() {
                c.close = false;
                c.page = 0;
            }
        } else if at == Place::Board {
            match board::ALL[c.page].how {
                Try::Open(craft) => self.start_open(craft),
                Try::Rings(craft) => self.start(craft),
                Try::Choose => self.open_menu(MenuKind::Title),
            }
        } else {
            c.close = false;
        }
    }

    /// Turn to a place in the club by name and go up to it, for pictures.
    pub fn look_at(&mut self, name: &str) {
        if self.club.is_none() {
            self.enter_club();
        }
        let c = self.club.as_mut().unwrap();
        c.t = 7.3;
        if let Some(i) = PLACES.iter().position(|p| format!("{p:?}").eq_ignore_ascii_case(name)) {
            c.at = i;
            c.close = true;
            c.said = 1.1;
        }
        c.settle();
    }

    /// A key in a menu, or with the help showing.
    fn menu_key(&mut self, code: KeyCode) {
        if self.help {
            if matches!(code, KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('h') | KeyCode::Char('?') | KeyCode::Enter | KeyCode::Char(' ') | KeyCode::F(1)) {
                self.help = false;
            }
            return;
        }
        match code {
            KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('k') => self.menu_move(-1),
            KeyCode::Down | KeyCode::Char('s') | KeyCode::Char('j') => self.menu_move(1),
            KeyCode::Left | KeyCode::Right | KeyCode::Char('a') | KeyCode::Char('d') => self.menu_change(),
            KeyCode::Enter | KeyCode::Char(' ') => self.menu_choose(),
            KeyCode::Esc | KeyCode::Char('q') => self.menu_back(),
            KeyCode::Char('h') | KeyCode::Char('?') | KeyCode::F(1) => self.help = true,
            KeyCode::Char('1') => self.fly(Craft::Sailplane),
            KeyCode::Char('2') => self.fly(Craft::HangGlider),
            KeyCode::Char('3') => self.fly(Craft::Paraglider),
            KeyCode::Char('4') => self.fly(Craft::Wingsuit),
            KeyCode::Char('5') => self.fly(Line::Needles),
            KeyCode::Char('6') => self.fly(Line::Steps),
            _ => {}
        }
    }

    fn menu_move(&mut self, d: i32) {
        if let Some(m) = self.menu.as_mut() {
            let n = m.items().len() as i32;
            m.sel = (m.sel as i32 + d).rem_euclid(n) as usize;
            self.sfx.push(Sfx::Click);
        }
    }

    fn menu_item(&self) -> Option<Item> {
        self.menu.as_ref().map(|m| m.items()[m.sel])
    }

    /// Left or right on a setting: change it.
    fn menu_change(&mut self) {
        match self.menu_item() {
            Some(Item::Invert) => self.toggle_invert(),
            Some(Item::Level) => self.toggle_level(),
            Some(Item::ViewItem) => self.toggle_view(),
            Some(Item::Drawing) => self.next_drawing(),
            Some(Item::MapItem) => self.toggle_map(),
            Some(Item::SoundItem) => self.next_sound(),
            Some(Item::GhostItem) => self.toggle_ghost(),
            _ => {}
        }
    }

    fn toggle_map(&mut self) {
        self.map = !self.map;
        self.save_settings();
    }

    fn menu_choose(&mut self) {
        match self.menu_item() {
            Some(Item::Resume) => self.menu = None,
            Some(Item::Again) => {
                self.menu = None;
                self.restart();
            }
            Some(Item::Fly(c)) => self.fly(c),
            Some(Item::Choose) => self.enter_club(),
            Some(Item::Help) => self.help = true,
            Some(Item::Quit) => self.quit = true,
            Some(_) => self.menu_change(),
            None => {}
        }
    }

    fn menu_back(&mut self) {
        match self.menu.as_ref().map(|m| m.kind) {
            Some(MenuKind::Pause) => self.menu = None,
            Some(MenuKind::Results) => self.enter_club(),
            Some(MenuKind::Title) => self.menu = None,
            None => {}
        }
    }

    /// Leave the menu for a new flight in this craft.
    fn fly(&mut self, flight: impl Into<Flight>) {
        self.start(flight);
    }

    /// The pads, once a frame: menu moves and button presses here, the
    /// stick and held buttons in update.
    pub fn on_pad(&mut self, st: PadState) {
        let pressed = st.pressed.clone();
        let (st_x, y) = (st.x, st.y);
        self.pad = st;
        if self.help {
            if pressed.iter().any(|b| matches!(b, Button::South | Button::East | Button::Select | Button::Start)) {
                self.help = false;
            }
            return;
        }
        if self.menu.is_some() {
            // the stick moves the selection, repeating while held
            let dir = if y < -0.6 { -1 } else if y > 0.6 { 1 } else { 0 };
            let now = Instant::now();
            match self.nav {
                _ if dir == 0 => self.nav = None,
                Some((d, at)) if d == dir => {
                    if now >= at {
                        self.menu_move(dir);
                        self.nav = Some((dir, now + Duration::from_millis(140)));
                    }
                }
                _ => {
                    self.menu_move(dir);
                    self.nav = Some((dir, now + Duration::from_millis(380)));
                }
            }
            for b in pressed {
                match b {
                    Button::Left | Button::Right => self.menu_change(),
                    Button::South => self.menu_choose(),
                    Button::East | Button::Start => self.menu_back(),
                    Button::Select => self.help = true,
                    _ => {}
                }
                if self.menu.is_none() || self.help {
                    break;
                }
            }
            return;
        }
        if self.club.is_some() {
            // (the d-pad is in the stick's x and y)
            let (dx, dy) = (st_x, y);
            let dir = if dx < -0.6 { -1 } else if dx > 0.6 { 1 } else if dy < -0.6 { -2 } else if dy > 0.6 { 2 } else { 0 };
            let now = Instant::now();
            let go = match self.nav {
                _ if dir == 0 => {
                    self.nav = None;
                    false
                }
                Some((d, at)) if d == dir => {
                    let due = now >= at;
                    if due {
                        self.nav = Some((dir, now + Duration::from_millis(220)));
                    }
                    due
                }
                _ => {
                    self.nav = Some((dir, now + Duration::from_millis(420)));
                    true
                }
            };
            if go {
                if dir.abs() == 1 {
                    self.club_turn(dir);
                } else if self.club.as_ref().is_some_and(|c| c.close && c.place() == Place::Board) {
                    self.club_up_down(dir.signum());
                }
            }
            for b in pressed {
                match b {
                    Button::South => self.club_act(),
                    Button::East => self.club_back(),
                    Button::Start => self.open_menu(MenuKind::Title),
                    Button::Select => self.help = true,
                    _ => {}
                }
                if self.menu.is_some() || self.help || self.club.is_none() {
                    break;
                }
            }
            return;
        }
        for b in pressed {
            match b {
                Button::Start => self.open_menu(MenuKind::Pause),
                Button::Select => self.help = true,
                Button::North => self.toggle_view(),
                Button::BumperL => self.trick(Trick::RollLeft),
                Button::BumperR => self.trick(Trick::RollRight),
                Button::TriggerL => self.trick(Trick::Back),
                Button::TriggerR => self.trick(Trick::Front),
                Button::West => self.restart(),
                Button::South => {
                    if self.glider.state == State::Flying {
                        self.pull();
                    } else {
                        self.restart();
                    }
                }
                _ => {}
            }
        }
    }

    pub fn update(&mut self, dt: f64) {
        let now = Instant::now();
        self.held.retain(|_, until| *until > now);
        if let Some(c) = self.club.as_mut() {
            // (the club goes on behind the menu)
            c.update(dt);
            return;
        }
        if self.menu.is_none() && self.ended.is_some_and(|t| t.elapsed() > Duration::from_millis(2500)) {
            self.ended = None;
            self.open_menu(MenuKind::Results);
        }
        if self.paused || self.help || self.menu.is_some() {
            return;
        }
        let on = |a: Act| if self.held.contains_key(&a) { 1.0 } else { 0.0 };
        // the stick forward is nose down, as in a real glider, unless swapped
        let stick = if self.invert { self.pad.y } else { -self.pad.y };
        // a key is all or nothing: let it build, so a tap is a small lean
        let ease = |now: f64, want: f64| {
            let rate = if want == 0.0 || want * now < 0.0 { 4.0 } else { 1.8 };
            now + (want - now).clamp(-rate * dt, rate * dt)
        };
        self.keys = (ease(self.keys.0, on(Act::RollRight) - on(Act::RollLeft)), ease(self.keys.1, on(Act::Faster) - on(Act::Slower)));
        let c = Controls {
            roll: (self.keys.0 + self.pad.x).clamp(-1.0, 1.0),
            pitch: self.keys.1,
            stick,
            auto_level: self.auto_level,
            brakes: on(Act::Brakes) > 0.0 || self.pad.holds(Button::Shoulder),
        };
        let before = self.glider.state;
        let steps = (dt / (1.0 / 120.0)).ceil().max(1.0) as usize;
        let h = dt / steps as f64;
        for _ in 0..steps {
            let p0 = self.glider.pos;
            self.glider.update(h, &c, &self.air, &self.terrain, self.time);
            self.time += h;
            self.after_step();
            if self.glider.state == State::Flying {
                self.tally.fly(self.glider.pos, h);
                if let Some(why) = field::hits(self.glider.pos) {
                    self.glider.state = State::Crashed(why);
                }
            }
            if self.course.check_bonus(p0, self.glider.pos) {
                self.score.bonus_ring();
                self.sfx.push(Sfx::Bonus);
            }
            if self.glider.craft == Craft::Wingsuit && self.glider.state == State::Flying {
                let c = self.clearance();
                self.score.near(c, h);
            }
            let missed = self.course.missed;
            if self.course.check(p0, self.glider.pos) {
                let skipped = self.course.missed - missed;
                self.score.ring(skipped);
                self.sfx.push(if skipped > 0 { Sfx::Missed } else { Sfx::Ring(self.score.streak) });
                self.last_ring_at = self.time;
                let n = self.course.next;
                self.run.ring(n - 1, self.time);
                self.at_gate(n - 1);
                // ahead of the best run, or behind it
                if let (true, Some(Some(t))) = (self.show_ghost, self.ghost.as_ref().and_then(|b| b.rings.get(n - 1))) {
                    let d = t - self.time;
                    if let Some((s, _)) = self.score.popup.as_mut() {
                        s.push_str(&format!("  {:.1} s {}", d.abs(), if d >= 0.0 { "ahead" } else { "behind" }));
                    }
                }
                info!("ring {} of {} at {:.1} s", n, self.course.rings.len(), self.time - self.course_start);
                if let Some(r) = self.course.rings.get(n) {
                    if r.leg != self.leg {
                        self.leg = r.leg;
                        let s = self.course.legs[r.leg];
                        self.say(s, 7.0);
                    }
                } else {
                    self.say("Last ring! Now land on the strip.", 6.0);
                }
            }
        }
        if self.glider.state == State::Flying {
            self.run.record(self.time, &self.glider, false);
        }
        if self.glider.state != before {
            self.sfx.push(match self.glider.state {
                State::Crashed(why) if why.contains("lake") => Sfx::Splash,
                State::Crashed(_) => Sfx::Crashed,
                _ => Sfx::Landed,
            });
            info!("glider {:?}", self.glider.state);
            match self.glider.state {
                State::Landed => {
                    if !self.open && self.course.done() && self.glider.on_airfield() {
                        let t = self.time - self.course_start;
                        self.finished = Some(t);
                        let n = self.course.rings.len();
                        let got = n - self.course.missed;
                        let s = if got == n { format!("Home! Every ring, and a landing on the strip, in {}. r to fly again.", clock(t)) } else { format!("Home! {got} of {n} rings and a landing on the strip, in {}. r to fly again.", clock(t)) };
                        self.say(&s, 30.0);
                    } else if self.glider.on_airfield() {
                        self.say("Landed back at the club. r to fly again.", 30.0);
                    } else {
                        self.say("Landed out in a paddock. The club will come with the trailer. r to fly again.", 30.0);
                    }
                }
                State::Crashed(why) => self.say(&format!("{why} r to fly again."), 30.0),
                State::Flying => {}
            }
            if self.glider.state != State::Flying {
                self.end_flight();
            }
        }
        // the chase camera swings behind, a little late
        let target = self.chase_offset();
        let k = 1.0 - (-dt * if self.glider.craft == Craft::Wingsuit { 5.0 } else { 2.5 }).exp();
        self.cam_offset = self.cam_offset + (target - self.cam_offset) * k;
    }

    /// Put the chase camera straight behind, as after a steady stretch.
    pub fn settle_camera(&mut self) {
        self.cam_offset = self.chase_offset();
    }

    pub fn camera(&self) -> Camera {
        if let Some(c) = &self.club {
            return c.world();
        }
        let g = &self.glider;
        let f = g.forward();
        let shake = if self.paused { 0.0 } else { g.shake * 0.2 * ((self.time * 11.0).sin() + (self.time * 7.3).cos()) };
        match self.view {
            View::Chase => {
                let mut pos = g.pos + self.cam_offset;
                let ground = self.terrain.height(pos.x, pos.z);
                if pos.y < ground + 3.0 {
                    pos.y = ground + 3.0;
                }
                // look past the craft along its nose, so pitch shows
                let look = g.pos + g.nose() * 22.0 + Vec3::new(0.0, 1.0 + shake, 0.0);
                let dir = Vec3::new(wrap_delta(pos.x, look.x), look.y - pos.y, wrap_delta(pos.z, look.z));
                // wider the faster, in the wingsuit, to feel it
                let fov = if g.craft == Craft::Wingsuit { 70.0 + 0.45 * (g.v + 1.5 * g.push - 45.0).clamp(0.0, 40.0) } else { 62.0 };
                Camera::new(pos, dir, g.bank * 0.55, fov)
            }
            View::Cockpit => {
                let _ = f;
                let dir = g.nose() + Vec3::new(0.0, 0.02 * shake, 0.0);
                Camera::new(g.pos + Vec3::new(0.0, 0.9, 0.0), dir, g.bank + g.spin, if g.craft == Craft::Wingsuit { 80.0 } else { 70.0 })
            }
        }
    }

    #[cfg(test)]
    pub fn pad_x(&self) -> f64 {
        self.pad.x
    }

    pub fn moving(&self) -> bool {
        self.menu.is_some()
            || self.club.is_some()
            || !self.paused && !self.help && !matches!(self.glider.state, State::Crashed(_)) && !(self.glider.state == State::Landed && self.glider.v <= 0.0)
    }

    /// Call `f` with the renderer and all there is to draw now.
    fn with_view<T>(&mut self, f: impl FnOnce(&mut Renderer, &Scene, &Camera, &Overlay) -> T) -> T {
        let cam = self.camera();
        if let Some(c) = &self.club {
            let room = self.room.get_or_insert_with(|| Room::new(&self.field, &self.progress));
            let (mesh, shadow) = room.scene(c);
            let scene = Scene::new(&self.terrain, &self.air, self.sun, c.t);
            let ov = Overlay { course: None, glider: None, ghost: None, field: Some((&self.field, self.air.wind_at(c.t))), room: Some(Inside { room, mesh: &mesh, shadow: &shadow, cam: c.camera() }) };
            return f(&mut self.renderer, &scene, &cam, &ov);
        }
        let ghost = self.ghost_now();
        let scene = Scene::new(&self.terrain, &self.air, self.sun, self.time);
        let ov = Overlay { course: Some(&self.course), glider: (self.view == View::Chase).then_some(&self.glider), ghost: ghost.as_ref(), field: Some((&self.field, self.air.wind_at(self.time))), room: None };
        f(&mut self.renderer, &scene, &cam, &ov)
    }

    pub fn draw(&mut self, buf: &mut Buffer, area: Rect) {
        self.with_view(|r, scene, cam, ov| r.draw(buf, area, scene, cam, ov));
        if self.club.is_none() {
            if self.map {
                self.minimap(buf, area);
            }
            self.hud(buf, area);
        } else if self.menu.is_none() && !self.help {
            self.draw_club(buf, area);
        }
        if self.menu.is_some() && !self.help {
            self.draw_menu(buf, area);
        }
        if self.help {
            help(buf, area);
        }
    }

    /// Over the clubhouse: what is turned to, what they say, and the board
    /// or the logbook when it is read.
    fn draw_club(&self, buf: &mut Buffer, area: Rect) {
        let Some(c) = &self.club else { return };
        if area.width < 20 || area.height < 6 {
            return;
        }
        let at = c.place();
        let st = Style::default().bg(Color::Rgb(10, 18, 28)).fg(Color::Rgb(205, 215, 225));
        let dim = st.fg(Color::Rgb(130, 145, 160));
        let gold = st.fg(Color::Rgb(255, 210, 120)).add_modifier(Modifier::BOLD);
        let bar = Style::default().bg(Color::Rgb(8, 14, 22)).fg(Color::Rgb(120, 135, 150));
        let centre = |buf: &mut Buffer, y: u16, s: &str, style: Style| {
            let n = (s.chars().count() as u16).min(area.width);
            buf.set_stringn(area.x + (area.width - n) / 2, y, s, n as usize, style);
        };
        let hint = match (c.close, at) {
            (true, Place::Board) => " ↑↓ choose  Enter or A fly for it  Esc back ",
            (true, Place::Logbook) => " Esc back ",
            (true, _) => " Enter or A go on  Esc back ",
            _ => " ←→ look round  Enter or A choose  1-6 fly  h help  q quit ",
        };
        centre(buf, area.bottom() - 1, hint, bar);
        if !c.close {
            // a marker over what is turned to
            let mut cam = c.camera();
            cam.aspect = area.width as f64 / (area.height as f64 * crate::render::CELL_ASPECT);
            if let Some((x, y, _)) = cam.project_rel(at.mark() - cam.pos) {
                let (x, y) = ((x + 1.0) * 0.5 * area.width as f64, (1.0 - y) * 0.5 * area.height as f64);
                if x >= 0.0 && y >= 0.0 && x < area.width as f64 && y < area.height as f64 - 4.0 {
                    if let Some(cell) = buf.cell_mut(Position::new(area.x + x as u16, area.y + y as u16)) {
                        cell.set_char('▼').set_style(gold.bg(Color::Rgb(30, 34, 40)));
                    }
                }
            }
            centre(buf, area.y, " S O A R I N G ", gold);
            let y = area.bottom().saturating_sub(3);
            centre(buf, y, &format!(" ◀ {} ▶ ", at.name()), gold);
            centre(buf, y + 1, &format!(" {}  (Enter: {}) ", at.about(), at.act()), st);
            return;
        }
        let panel = |buf: &mut Buffer, w: u16, h: u16, low: bool| {
            let (w, h) = (w.min(area.width), h.min(area.height - 1));
            let x0 = area.x + (area.width - w) / 2;
            let y0 = if low { area.bottom() - 1 - h } else { area.y + (area.height - 1 - h) / 2 };
            for y in y0..y0 + h {
                for x in x0..x0 + w {
                    if let Some(c) = buf.cell_mut(Position::new(x, y)) {
                        c.set_char(' ').set_style(st);
                    }
                }
            }
            Rect::new(x0, y0, w, h)
        };
        // text inside a panel, cut to it
        let put = |buf: &mut Buffer, r: Rect, x: u16, y: u16, s: &str, style: Style| {
            if y < r.height && x < r.width {
                buf.set_stringn(r.x + x, r.y + y, s, (r.width - x) as usize, style);
            }
        };
        match at {
            Place::Board => {
                let p = &self.progress;
                let r = panel(buf, 74, board::ALL.len() as u16 + 8, false);
                put(buf, r, 3, 1, "THE CHALLENGE BOARD", gold);
                let sum = match board::badge(p) {
                    Some(b) => format!("{} of 24   your badge: {b}", board::count(p)),
                    None => format!("{} of 24", board::count(p)),
                };
                put(buf, r, r.width.saturating_sub(sum.chars().count() as u16 + 3), 1, &sum, dim);
                let colours = [Color::Rgb(200, 205, 215), Color::Rgb(255, 195, 70), Color::Rgb(120, 215, 255)];
                for (i, ch) in board::ALL.iter().enumerate() {
                    let y = 3 + i as u16;
                    let on = i == c.page;
                    let row = if on { st.bg(Color::Rgb(40, 70, 100)).fg(Color::White).add_modifier(Modifier::BOLD) } else { st };
                    if on {
                        put(buf, r, 2, y, &" ".repeat(r.width.saturating_sub(4) as usize), row);
                    }
                    put(buf, r, 3, y, &format!("{} {}", if on { '▶' } else { ' ' }, ch.name), row);
                    let won = ch.won(p);
                    for (j, m) in ch.marks.iter().enumerate() {
                        let x = 24 + 11 * j as u16;
                        let has = j < won;
                        put(buf, r, x, y, if has { "●" } else { "○" }, row.fg(if has { colours[j] } else { Color::Rgb(110, 125, 140) }));
                        put(buf, r, x + 2, y, &format!("{m:.0} {}", if ch.unit == "points" { "pts" } else { ch.unit }), if has || on { row } else { dim });
                    }
                    if let Some(b) = ch.best(p) {
                        put(buf, r, 58, y, &ch.show(b), row);
                    }
                }
                let ch = &board::ALL[c.page.min(board::ALL.len() - 1)];
                put(buf, r, 3, 12, ch.does, st.fg(Color::Rgb(255, 225, 140)));
                let how = match ch.how {
                    Try::Open(_) => "Enter: an open flight for it, with no rings. Any flight counts.",
                    Try::Rings(Craft::Wingsuit) => "Enter: jump the gorge.",
                    Try::Rings(_) => "Enter: fly the sailplane's rings. Any flight counts.",
                    Try::Choose => "Enter: choose one of the four.",
                };
                put(buf, r, 3, 13, how, dim);
            }
            Place::Logbook => {
                let p = &self.progress;
                let r = panel(buf, 69, 16, false);
                put(buf, r, 3, 1, "THE LOGBOOK", gold);
                for (x, s) in [(3, "flight"), (21, "flown"), (29, "stars"), (37, "your best"), (49, "the club's best")] {
                    put(buf, r, x, 3, s, dim);
                }
                for (i, (craft, name)) in Flight::ALL.into_iter().map(|f| (f, f.name())).enumerate() {
                    let y = 5 + i as u16;
                    let (who, club) = club::club_best(craft);
                    put(buf, r, 3, y, name, st);
                    put(buf, r, 21, y, &format!("{:>5}", p.flights(craft)), st);
                    let n = p.stars(craft) as usize;
                    put(buf, r, 29, y, &("★".repeat(n) + &"☆".repeat(3 - n)), st.fg(Color::Rgb(255, 210, 120)));
                    let best = p.best(craft);
                    put(buf, r, 37, y, &format!("{:>9}", best.map_or("-".into(), thousands)), st);
                    // the best on the page, theirs or the player's
                    match best {
                        Some(b) if b > club => put(buf, r, 49, y, &format!("{:>7}  you!", thousands(b)), gold),
                        _ => put(buf, r, 49, y, &format!("{:>7}  {who}", thousands(club)), st),
                    }
                }
                let quote = match board::badge(p) {
                    None => "\"Go and fly them once.\"  Written inside the cover, long ago.".to_string(),
                    Some(b) => format!("A {b} badge is pinned inside the cover. It is yours."),
                };
                put(buf, r, 3, 13, &quote, st.fg(Color::Rgb(255, 225, 140)));
            }
            _ => {
                let lines = club::lines(at, &self.progress);
                let Some(text) = lines.get(c.page) else { return };
                let w = 70.min(area.width);
                let rows = wrap(text, w.saturating_sub(6) as usize);
                let r = panel(buf, w, rows.len() as u16 + 4, true);
                put(buf, r, 3, 1, at.name(), gold);
                let n = at.name().chars().count() as u16;
                put(buf, r, 3 + n + 2, 1, at.about(), dim);
                let of = format!("{}/{}", c.page + 1, lines.len());
                put(buf, r, r.width.saturating_sub(of.len() as u16 + 3), 1, &of, dim);
                // the words come as they are said
                let mut left = (c.said * 60.0) as usize;
                for (i, l) in rows.iter().enumerate() {
                    let s: String = l.chars().take(left).collect();
                    left = left.saturating_sub(l.chars().count());
                    put(buf, r, 3, 2 + i as u16, &s, st);
                }
            }
        }
    }

    /// Write the view as a PPM picture, w x h pixels.
    pub fn screenshot(&mut self, path: &str, w: usize, h: usize) -> std::io::Result<()> {
        let img = self.with_view(|r, scene, cam, ov| r.picture(scene, cam, ov, w, h));
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        for c in img {
            out.extend_from_slice(&c);
        }
        std::fs::write(path, out)
    }

    /// Fly for a while with fixed controls, for screenshots and tests.
    pub fn autofly(&mut self, secs: f64, roll: f64, pitch: f64) {
        let c = Controls { roll, pitch, stick: 0.0, auto_level: self.auto_level, brakes: false };
        let steps = (secs * 120.0) as usize;
        for _ in 0..steps {
            let p0 = self.glider.pos;
            self.glider.update(1.0 / 120.0, &c, &self.air, &self.terrain, self.time);
            self.time += 1.0 / 120.0;
            self.course.check(p0, self.glider.pos);
        }
    }

    pub fn snapshot(&self) {
        let g = &self.glider;
        debug!(
            "snapshot pos=({:.0},{:.0},{:.0}) agl={:.0} yaw={:.0} bank={:.0} v={:.1} vario={:.2} state={:?} ring={}/{} view={:?} paused={} render={:.1}ms",
            g.pos.x,
            g.pos.y,
            g.pos.z,
            g.agl(&self.terrain),
            g.yaw.to_degrees(),
            g.bank.to_degrees(),
            g.v,
            g.vario,
            g.state,
            self.course.next,
            self.course.rings.len(),
            self.view,
            self.paused,
            self.renderer.last_ms
        );
    }

    /// A small north-up map in the bottom left corner: the land shaded by
    /// height, the strip, the next rings and bonus rings, and the craft.
    fn minimap(&self, buf: &mut Buffer, area: Rect) {
        use crate::terrain::{SNOW, WATER};
        if area.width < 50 || area.height < 16 {
            return;
        }
        let g = &self.glider;
        let w = (area.width / 4).clamp(18, 32);
        let h = (w * 10 / 24).max(7);
        let x0 = area.x;
        let y0 = area.bottom().saturating_sub(h + 1);
        // metres a pixel: 4 km across, the wingsuit's gorge closer in
        let across = if self.chosen() == Craft::Wingsuit { 2400.0 } else { 4000.0 };
        let s = across / w as f64;
        let t = &self.terrain;
        let sun = self.sun;
        let colour = |px: f64, pz: f64| -> (u8, u8, u8) {
            let (x, z) = (g.pos.x + px, g.pos.z + pz);
            let ht = t.height(x, z);
            if ht < WATER + 0.5 {
                return (40, 85, 140);
            }
            if crate::terrain::on_strip(x, z, 0.0) {
                return (200, 205, 190);
            }
            let base: (f64, f64, f64) = if ht > SNOW {
                (235.0, 240.0, 245.0)
            } else if ht > 1500.0 {
                (130.0, 125.0, 120.0)
            } else if ht > 900.0 {
                (165.0, 150.0, 95.0)
            } else {
                (95.0, 140.0, 70.0)
            };
            let light = (t.normal(x, z).dot(sun) * 0.8 + 0.35).clamp(0.3, 1.2);
            ((base.0 * light).min(255.0) as u8, (base.1 * light).min(255.0) as u8, (base.2 * light).min(255.0) as u8)
        };
        // two pixels a cell, upper and lower half
        let px_of = |i: u16| (i as f64 + 0.5 - w as f64 / 2.0) * s;
        let rows = 2 * h;
        let pz_row = |r: u16| ((rows as f64) / 2.0 - (r as f64 + 0.5)) * s;
        for j in 0..h {
            for i in 0..w {
                let px = px_of(i);
                let up = colour(px, pz_row(2 * j));
                let dn = colour(px, pz_row(2 * j + 1));
                if let Some(c) = buf.cell_mut(Position::new(x0 + i, y0 + j)) {
                    c.set_char('▀').set_style(Style::default().fg(Color::Rgb(up.0, up.1, up.2)).bg(Color::Rgb(dn.0, dn.1, dn.2)));
                }
            }
        }
        // a mark on the map: world point to cell, if it is on it
        // (pinned to the edge, toward it, when `pin` and it is off the map)
        let cell = |p: Vec3, pin: bool| -> Option<(u16, u16)> {
            let (mut ex, mut ez) = (wrap_delta(g.pos.x, p.x) / s, -wrap_delta(g.pos.z, p.z) / s);
            let (hw, hh) = (w as f64 / 2.0 - 0.5, rows as f64 / 2.0 - 1.0);
            let k = (ex.abs() / hw).max(ez.abs() / hh);
            if k > 1.0 {
                if !pin {
                    return None;
                }
                ex /= k;
                ez /= k;
            }
            Some((x0 + (ex + w as f64 / 2.0) as u16, y0 + ((ez + rows as f64 / 2.0) / 2.0) as u16))
        };
        let put = |buf: &mut Buffer, p: Vec3, ch: char, col: Color| {
            if let Some((x, y)) = cell(p, ch == '◆') {
                if let Some(c) = buf.cell_mut(Position::new(x, y)) {
                    c.set_char(ch).set_style(Style::default().fg(col).bg(Color::Rgb(20, 28, 36)).add_modifier(Modifier::BOLD));
                }
            }
        };
        for (j, r) in self.course.bonus.iter().enumerate() {
            if !self.course.bonus_got[j] {
                put(buf, r.c, '•', Color::Rgb(90, 190, 255));
            }
        }
        for (k, r) in self.course.rings.iter().enumerate().skip(self.course.next).take(6).rev() {
            if k == self.course.next {
                put(buf, r.c, '◆', Color::Rgb(255, 200, 60));
            } else {
                put(buf, r.c, '·', Color::Rgb(235, 235, 235));
            }
        }
        if let (true, Some(m)) = (self.course.done(), self.course.mark) {
            put(buf, m, '✚', Color::Rgb(255, 90, 70));
        }
        if let Some(b) = self.ghost_now() {
            put(buf, b.pos, arrow8(b.yaw), Color::Rgb(130, 190, 255));
        }
        put(buf, g.pos, arrow8(g.yaw), Color::Rgb(255, 255, 255));
        buf.set_string(x0, y0, "N", Style::default().fg(Color::White).bg(Color::Rgb(20, 28, 36)).add_modifier(Modifier::BOLD));
    }

    fn hud(&self, buf: &mut Buffer, area: Rect) {
        let g = &self.glider;
        let bar = Style::default().bg(Color::Rgb(8, 14, 22)).fg(Color::Rgb(200, 210, 220));
        let dim = bar.fg(Color::Rgb(120, 135, 150));
        let bright = bar.fg(Color::White).add_modifier(Modifier::BOLD);
        for x in area.x..area.right() {
            if let Some(c) = buf.cell_mut(Position::new(x, area.y)) {
                c.set_char(' ').set_style(bar);
            }
        }
        let vcol = if g.vario > 0.3 {
            Color::Rgb(90, 230, 120)
        } else if g.vario < -1.5 {
            Color::Rgb(255, 110, 90)
        } else {
            Color::Rgb(230, 220, 140)
        };
        let arrow = if g.vario > 0.3 { '▲' } else if g.vario < -0.3 { '▼' } else { '•' };
        let mut x = area.x + 1;
        let mut put = |buf: &mut Buffer, s: &str, st: Style| {
            buf.set_string(x, area.y, s, st);
            x += s.chars().count() as u16;
        };
        put(buf, "ALT ", dim);
        put(buf, &format!("{:>4.0} m  ", g.pos.y), bright);
        put(buf, "AGL ", dim);
        put(buf, &format!("{:>4.0} m  ", g.agl(&self.terrain).max(0.0)), bright);
        put(buf, "SPEED ", dim);
        put(buf, &format!("{:>3.0} km/h  ", g.v * 3.6), bright);
        put(buf, &format!("{arrow} {:+.1} m/s  ", g.vario), bar.fg(vcol).add_modifier(Modifier::BOLD));
        if g.brakes && g.state == State::Flying {
            put(buf, " BRAKES ", Style::default().bg(Color::Rgb(160, 110, 20)).fg(Color::Black).add_modifier(Modifier::BOLD));
            put(buf, " ", bar);
        }
        if g.craft == Craft::Wingsuit && g.state == State::Flying && self.clearance() < 60.0 {
            put(buf, " PROXIMITY ", Style::default().bg(Color::Rgb(200, 60, 160)).fg(Color::White).add_modifier(Modifier::BOLD));
            put(buf, " ", bar);
        }
        if g.stalled && g.state == State::Flying {
            put(buf, " STALL ", Style::default().bg(Color::Red).fg(Color::White).add_modifier(Modifier::BOLD));
        }
        let elapsed = self.finished.unwrap_or(self.time - self.course_start);
        let got = self.course.next.min(self.course.rings.len()) - self.course.missed;
        let missed = if self.course.missed > 0 { format!(" ({} missed)", self.course.missed) } else { String::new() };
        let streak = if self.score.streak >= 2 { format!(" x{:.1}", self.score.mult()) } else { String::new() };
        let right = if self.open { format!("{}  +{:.0} m  {:.1} km ", clock(self.tally.up), self.tally.gain, self.tally.far / 1000.0) } else { format!("{:.0}{streak}  Rings {}/{}{}  {}  ", self.score.total(), got, self.course.rings.len(), missed, clock(elapsed)) };
        let rx = area.right().saturating_sub(right.chars().count() as u16);
        buf.set_string(rx, area.y, &right, bright);

        // the next ring's direction, and the wind
        if area.height > 4 {
            let y = area.bottom() - 1;
            let mut line = String::new();
            if let Some(r) = self.course.rings.get(self.course.next) {
                let dx = wrap_delta(g.pos.x, r.c.x);
                let dz = wrap_delta(g.pos.z, r.c.z);
                let dist = (dx * dx + dz * dz).sqrt();
                let bearing = dx.atan2(dz) - g.yaw;
                line.push_str(&format!(" Next ring {} {:.0} m {:+.0} m ", arrow8(bearing), dist, r.c.y - g.pos.y));
            } else if self.finished.is_none() && g.state == State::Flying {
                let dx = wrap_delta(g.pos.x, crate::terrain::AIRFIELD.0 * crate::terrain::SIZE);
                let dz = wrap_delta(g.pos.z, crate::terrain::AIRFIELD.1 * crate::terrain::SIZE);
                line.push_str(&format!(" Strip {} {:.0} m ", arrow8(dx.atan2(dz) - g.yaw), (dx * dx + dz * dz).sqrt()));
            }
            let w = self.air.wind_at(self.time);
            let from = (-w.x).atan2(-w.z) - g.yaw;
            line.push_str(&format!("  Wind {:.0} km/h from {} ", w.mag() * 3.6, arrow8(from)));
            buf.set_string(area.x, y, &line, bar);
            let keys = match g.craft {
                Craft::Sailplane => " ←→ bank  ↑↓ speed  b brakes  v view  Esc menu ",
                Craft::Wingsuit => " ←→ bank  ↑↓ speed  z c roll  f e flip  p parachute ",
                _ => " ←→ bank  ↑↓ speed  v view  Esc menu ",
            };
            let kx = area.right().saturating_sub(keys.chars().count() as u16);
            if kx > area.x + line.chars().count() as u16 {
                buf.set_string(kx, y, keys, dim);
            }
        }

        // the message line
        if Instant::now() < self.msg_until && area.height > 6 {
            let s = format!(" {} ", self.msg);
            let w = s.chars().count() as u16;
            let x = area.x + area.width.saturating_sub(w) / 2;
            buf.set_string(x, area.y + 2, &s, Style::default().bg(Color::Rgb(10, 20, 30)).fg(Color::Rgb(255, 225, 140)).add_modifier(Modifier::BOLD));
        }
        // the trick the next ring asks for, as it comes up
        if let (Some(ask), Some(r), State::Flying) = (self.course.gate(self.course.next), self.course.rings.get(self.course.next), g.state) {
            let far = (wrap_delta(g.pos.x, r.c.x).powi(2) + wrap_delta(g.pos.z, r.c.z).powi(2)).sqrt();
            if far < 170.0 && area.height > 10 {
                let (s, col) = match ask {
                    Kind::Roll => (" ROLL! ", Color::Rgb(150, 60, 220)),
                    Kind::Flip => (" FLIP! ", Color::Rgb(30, 140, 60)),
                };
                buf.set_string(area.x + area.width.saturating_sub(7) / 2, area.y + 6, s, Style::default().bg(col).fg(Color::White).add_modifier(Modifier::BOLD));
            }
        }
        // points as they come, under the message line
        if let Some((s, until)) = &self.score.popup {
            if Instant::now() < *until && area.height > 8 {
                let s = format!(" {s} ");
                let w = s.chars().count() as u16;
                let x = area.x + area.width.saturating_sub(w) / 2;
                buf.set_string(x, area.y + 4, &s, Style::default().bg(Color::Rgb(10, 30, 16)).fg(Color::Rgb(130, 255, 150)).add_modifier(Modifier::BOLD));
            }
        }
        if self.paused && !self.help && self.menu.is_none() {
            let s = " PAUSED: space to fly on ";
            let x = area.x + area.width.saturating_sub(s.len() as u16) / 2;
            buf.set_string(x, area.y + area.height / 2, s, Style::default().bg(Color::Rgb(10, 20, 30)).fg(Color::White).add_modifier(Modifier::BOLD));
        }

        // a vario tape on the right edge: green up, red down
        if area.height > 12 {
            let mid = area.y + area.height / 2;
            let x = area.right() - 2;
            for i in 0..9i32 {
                let y = (mid as i32 + i - 4) as u16;
                let level = (4 - i) as f64; // +4 at the top
                let lit = if g.vario >= 0.0 { level > 0.0 && level <= g.vario.ceil() } else { level < 0.0 && level >= g.vario.floor() };
                let col = if level > 0.0 { Color::Rgb(60, 220, 100) } else if level < 0.0 { Color::Rgb(240, 90, 70) } else { Color::Rgb(200, 200, 200) };
                let ch = if level == 0.0 { '─' } else if lit { '█' } else { '·' };
                if let Some(c) = buf.cell_mut(Position::new(x, y)) {
                    c.set_char(ch).set_style(Style::default().fg(col).bg(Color::Rgb(8, 14, 22)));
                }
            }
        }
    }

    /// A flight's line in the title menu: its name, the stars won, and
    /// the best score.
    fn fly_label(&self, f: Flight) -> String {
        let name = f.name();
        let n = self.progress.stars(f) as usize;
        let stars: String = "★".repeat(n) + &"☆".repeat(3 - n);
        let best = self.progress.best(f).map_or(String::new(), |b| format!("  best {b}"));
        format!("{name:<18}{stars}{best}")
    }

    /// The scored flight: what each thing earned, the stars and what they
    /// ask, and what next.
    fn draw_results(&self, buf: &mut Buffer, area: Rect, m: &Menu) {
        let Some(o) = self.outcome.as_ref() else { return };
        let st = Style::default().bg(Color::Rgb(10, 18, 28)).fg(Color::Rgb(205, 215, 225));
        let dim = st.fg(Color::Rgb(130, 145, 160));
        let gold = st.fg(Color::Rgb(255, 210, 120)).add_modifier(Modifier::BOLD);
        let green = st.fg(Color::Rgb(110, 230, 130));
        let items = m.items();
        let w: u16 = 62.min(area.width);
        let h: u16 = (o.lines.len() + o.asks.len() + o.medals.len() + items.len() + 11 + !o.medals.is_empty() as usize) as u16;
        let h = h.min(area.height);
        let x0 = area.x + area.width.saturating_sub(w) / 2;
        let y0 = area.y + area.height.saturating_sub(h) / 2;
        for y in y0..(y0 + h).min(area.bottom()) {
            for x in x0..(x0 + w).min(area.right()) {
                if let Some(c) = buf.cell_mut(Position::new(x, y)) {
                    c.set_char(' ').set_style(st);
                }
            }
        }
        let centre = |buf: &mut Buffer, y: u16, s: &str, style: Style| {
            if y < area.bottom() {
                let n = s.chars().count() as u16;
                buf.set_string(x0 + w.saturating_sub(n) / 2, y, s, style);
            }
        };
        centre(buf, y0 + 1, o.title, gold);
        let n = o.stars as usize;
        let stars: String = ["★"; 3].iter().enumerate().map(|(i, _)| if i < n { "★ " } else { "☆ " }).collect();
        centre(buf, y0 + 2, if o.open { "an open flight" } else { stars.trim_end() }, if o.open { dim } else { gold });
        let mut y = y0 + 4;
        for (label, pts) in &o.lines {
            if y >= area.bottom() {
                break;
            }
            buf.set_string(x0 + 3, y, label, st);
            if let Some(pts) = pts {
                let p = format!("{pts:>6}");
                buf.set_string((x0 + w).saturating_sub(3 + p.len() as u16), y, &p, st);
            }
            y += 1;
        }
        if y < area.bottom() && !o.open {
            buf.set_string(x0 + 3, y, "Total", gold);
            let p = format!("{:>6}", o.total);
            buf.set_string(x0 + w - 3 - p.len() as u16, y, &p, gold);
        }
        y += 1;
        let best = if o.open { String::new() } else if o.new_best { "New best!".to_string() } else { o.best.map_or(String::new(), |b| format!("Best {b}")) };
        centre(buf, y, &best, if o.new_best { green.add_modifier(Modifier::BOLD) } else { dim });
        y += 2;
        for (i, (ask, ok)) in o.asks.iter().enumerate() {
            if y >= area.bottom() {
                break;
            }
            let mark = if *ok { '★' } else { '☆' };
            buf.set_string(x0 + 3, y, format!("{mark} {}. {ask}", i + 1), if *ok { green } else { dim });
            y += 1;
        }
        for (i, (name, mark)) in o.medals.iter().enumerate() {
            y += (i == 0 && !o.asks.is_empty()) as u16;
            if y >= area.bottom() {
                break;
            }
            buf.set_string(x0 + 3, y, format!("● On the board: {name}, {mark}"), gold);
            y += 1;
        }
        y += 1;
        for (i, it) in items.iter().enumerate() {
            if y >= area.bottom() {
                break;
            }
            let (l, _) = self.label(*it);
            let selected = i == m.sel;
            let style = if selected { st.bg(Color::Rgb(40, 70, 100)).fg(Color::White).add_modifier(Modifier::BOLD) } else { st };
            if selected {
                for x in x0 + 2..x0 + w - 2 {
                    if let Some(c) = buf.cell_mut(Position::new(x, y)) {
                        c.set_char(' ').set_style(style);
                    }
                }
            }
            buf.set_string(x0 + 3, y, format!("{} {l}", if selected { '▶' } else { ' ' }), style);
            y += 1;
        }
    }

    fn label(&self, it: Item) -> (String, &'static str) {
        let on_off = |b: bool, a: &str, z: &str| if b { a.to_string() } else { z.to_string() };
        match it {
            Item::Resume => ("Fly on".into(), "Back to the flight."),
            Item::Again => ("Fly again".into(), "This flight again, from the start."),
            Item::Choose => ("The clubhouse".into(), "Back to the club: the board, the logbook, and another flight."),
            Item::Fly(f) => (
                self.fly_label(f),
                match (f.craft, f.line) {
                    (Craft::Sailplane, _) => "Off tow over the club: ridge, thermals and the glide home to the strip.",
                    (Craft::HangGlider | Craft::Paraglider, _) => "Off the hill into the wind, along the face, up in a thermal, home.",
                    (_, Line::Gorge) => "Jump from the summit down the slot canyon at 200 km/h, then pull.",
                    (_, Line::Needles) => "A slalom through rock spires and under arches, rolling and flipping.",
                    (_, Line::Steps) => "Down a stair of cliffs, turning over at every edge.",
                },
            ),
            Item::Invert => (format!("Up on the stick   {}", on_off(self.invert, "nose up", "nose down")), "Up (arrow, w or stick) pushes the nose down and speeds up, as a real stick. Or the other way."),
            Item::Level => (format!("Steering          {}", on_off(self.auto_level, "easy", "as in a real glider")), "Easy: the stick is how far you lean, let go and it flies level. Or the bank stays where you left it."),
            Item::ViewItem => (format!("View              {}", if self.view == View::Chase { "chase" } else { "cockpit" }), "From behind the craft, or from its seat."),
            Item::MapItem => (format!("Map               {}", if self.map { "on" } else { "off" }), "A small map in the corner: the land, the strip, the next rings and you (m in flight)."),
            Item::SoundItem => (format!("Sound             {}", self.sound_name()), "The vario beeps in rising air, faster and higher the better the climb (x in flight)."),
            Item::GhostItem => (format!("Ghost             {}", on_off(self.show_ghost, "on", "off")), "Your best run of the flight, in blue, to race (g in flight)."),
            Item::Drawing => (format!("Drawing           {}", self.renderer.blitter.name()), "The characters the picture is drawn in. The best your terminal shows is picked at the start."),
            Item::Help => ("Keys and pad".into(), "How to fly, on the keys and on a game pad."),
            Item::Quit => ("Quit".into(), "Back to the terminal."),
        }
    }

    fn draw_menu(&self, buf: &mut Buffer, area: Rect) {
        let Some(m) = self.menu.as_ref() else { return };
        if area.height < 6 || area.width < 20 {
            return;
        }
        if m.kind == MenuKind::Results {
            self.draw_results(buf, area, m);
            return;
        }
        let items = m.items();
        let labels: Vec<(String, &str)> = items.iter().map(|&it| self.label(it)).collect();
        let w = (labels.iter().map(|(l, _)| l.chars().count()).max().unwrap_or(0) as u16 + 10).max(40).min(area.width);
        // a gap before the settings, and before help and quit
        let gaps = |i: usize| -> u16 {
            let first_setting = items.iter().position(|it| *it == Item::Invert).unwrap_or(0);
            let help = items.iter().position(|it| *it == Item::Help).unwrap_or(items.len());
            (i >= first_setting) as u16 + (i >= help) as u16
        };
        let h = (items.len() as u16 + gaps(items.len()) + 5).min(area.height);
        let x0 = area.x + area.width.saturating_sub(w) / 2;
        let y0 = area.y + area.height.saturating_sub(h) / 2;
        let st = Style::default().bg(Color::Rgb(10, 18, 28)).fg(Color::Rgb(205, 215, 225));
        for y in y0..(y0 + h).min(area.bottom()) {
            for x in x0..(x0 + w).min(area.right()) {
                if let Some(c) = buf.cell_mut(Position::new(x, y)) {
                    c.set_char(' ').set_style(st);
                }
            }
        }
        let heading = match m.kind {
            MenuKind::Title => "GO FLYING",
            MenuKind::Pause => "PAUSED",
            MenuKind::Results => "",
        };
        let gold = st.fg(Color::Rgb(255, 210, 120)).add_modifier(Modifier::BOLD);
        buf.set_string(x0 + (w.saturating_sub(heading.len() as u16)) / 2, y0 + 1, heading, gold);
        if m.kind == MenuKind::Title {
            let sub = "No engine: only height, and the air.";
            buf.set_string(x0 + (w.saturating_sub(sub.len() as u16)) / 2, y0 + 2, sub, st.fg(Color::Rgb(140, 160, 180)));
        }
        let top = y0 + 4;
        for (i, (l, _)) in labels.iter().enumerate() {
            let y = top + i as u16 + gaps(i);
            if y >= area.bottom().saturating_sub(1) {
                break;
            }
            let selected = i == m.sel;
            let line = format!("{} {}", if selected { '▶' } else { ' ' }, l);
            let style = if selected { st.bg(Color::Rgb(40, 70, 100)).fg(Color::White).add_modifier(Modifier::BOLD) } else { st };
            if selected {
                for x in x0 + 2..x0 + w - 2 {
                    if let Some(c) = buf.cell_mut(Position::new(x, y)) {
                        c.set_char(' ').set_style(style);
                    }
                }
            }
            buf.set_string(x0 + 3, y, &line, style);
        }
        // what the chosen line does, under the panel
        let desc = labels[m.sel].1;
        let dy = y0 + h;
        if dy + 1 < area.bottom() {
            let s = format!(" {desc} ");
            let dw = s.chars().count() as u16;
            let dx = area.x + area.width.saturating_sub(dw) / 2;
            // on a small screen, right under the panel, clear of the hint
            let dy = (dy + 1).min(area.bottom() - 2);
            buf.set_string(dx.max(area.x), dy, &s, Style::default().bg(Color::Rgb(10, 20, 30)).fg(Color::Rgb(255, 225, 140)));
        }
        let hint = " ↑↓ choose  Enter or A go  ←→ change  Esc back ";
        if area.height > 3 {
            let hx = area.x + area.width.saturating_sub(hint.chars().count() as u16) / 2;
            buf.set_string(hx, area.bottom() - 1, hint, Style::default().bg(Color::Rgb(8, 14, 22)).fg(Color::Rgb(120, 135, 150)));
        }
    }
}

/// Text in lines no wider than `w`, broken between words.
fn wrap(s: &str, w: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![String::new()];
    for word in s.split_whitespace() {
        let line = out.last_mut().unwrap();
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > w {
            out.push(word.to_string());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    out
}

fn clock(t: f64) -> String {
    let s = t.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// An arrow for a direction relative to the heading.
fn arrow8(rel: f64) -> char {
    let a = rel.rem_euclid(std::f64::consts::TAU);
    let i = ((a / (std::f64::consts::TAU / 8.0)) + 0.5).floor() as usize % 8;
    ['↑', '↗', '→', '↘', '↓', '↙', '←', '↖'][i]
}

fn help(buf: &mut Buffer, area: Rect) {
    // no more than 23 lines of 76, to fit an 80x24 terminal
    let lines = [
        "SOARING",
        "Keys        Game pad",
        "← → or A D  stick or d-pad       bank and turn",
        "↑ ↓ or W S  stick or d-pad       nose down, faster; nose up, slower",
        "b (hold)    shoulders, triggers  airbrakes (sailplane)",
        "z c  f e    bumpers; triggers    roll left, right; flip on, back (wingsuit)",
        "p           A, the bottom one    pull the parachute (wingsuit)",
        "v           Y, the top one       chase view or cockpit",
        "r           X, the left one      fly again",
        "Esc or q    Start                the menu",
        "h           Select               this help",
        "i   l                            swap up and down; wings level or not",
        "m   n                            the map; how the picture is drawn",
        "x   g                            sound; the ghost of your best run",
        "1 to 6                           fly another flight",
        "space                            pause",
        "",
        "Rising air is under the cumulus clouds (circle in it) and where the wind",
        "meets a slope (fly along the face). Behind a ridge it sinks and is rough.",
        "The vario beeps faster and higher the better the climb; the tape on the",
        "right shows it too. Land on the club's strip, wings level, gently.",
    ];
    let w = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as u16 + 4;
    let h = lines.len() as u16 + 2;
    let x0 = area.x + area.width.saturating_sub(w) / 2;
    let y0 = area.y + area.height.saturating_sub(h) / 2;
    let st = Style::default().bg(Color::Rgb(10, 18, 28)).fg(Color::Rgb(215, 225, 235));
    for y in y0..(y0 + h).min(area.bottom()) {
        for x in x0..(x0 + w).min(area.right()) {
            if let Some(c) = buf.cell_mut(Position::new(x, y)) {
                c.set_char(' ').set_style(st);
            }
        }
    }
    for (i, l) in lines.iter().enumerate() {
        let st = if i == 0 { st.fg(Color::Rgb(255, 210, 120)).add_modifier(Modifier::BOLD) } else { st };
        let y = y0 + 1 + i as u16;
        if y < area.bottom() {
            buf.set_string(x0 + 2, y, l, st);
        }
    }
}

#[cfg(test)]
mod pad_menu {
    use super::*;

    fn press(app: &mut App, b: Option<Button>) {
        let mut st = PadState::default();
        if let Some(b) = b {
            st.held = vec![b];
            st.pressed = vec![b];
            match b {
                Button::Up => st.y = -1.0,
                Button::Down => st.y = 1.0,
                _ => {}
            }
        }
        app.on_pad(st);
    }

    #[test]
    fn the_d_pad_moves_the_menu_on_each_press() {
        let mut app = App::new(crate::blit::Blitter::Half, false);
        app.open_menu(MenuKind::Title);
        let sel = |a: &App| a.menu.as_ref().unwrap().sel;
        for _ in 0..3 {
            press(&mut app, Some(Button::Down));
            press(&mut app, None);
        }
        assert_eq!(sel(&app), 3, "three taps down");
        press(&mut app, Some(Button::Up));
        press(&mut app, None);
        assert_eq!(sel(&app), 2, "one tap up");
        // right on a setting changes it (the first is after the six flights)
        for _ in 0..4 {
            press(&mut app, Some(Button::Down));
            press(&mut app, None);
        }
        let inv = app.invert;
        press(&mut app, Some(Button::Right));
        assert_ne!(app.invert, inv, "right swaps the stick setting");
        // A on a flight starts it
        app.menu.as_mut().unwrap().sel = 1;
        press(&mut app, Some(Button::South));
        assert!(app.menu.is_none());
        assert_eq!(app.glider.craft, Craft::HangGlider);
    }
}

#[cfg(test)]
mod screens {
    use super::*;

    /// Every screen, at sizes down to nothing much: none may draw outside
    /// the terminal.
    #[test]
    fn every_screen_fits_small_terminals() {
        let mut app = App::new(crate::blit::Blitter::Half, false);
        app.start(Craft::Wingsuit);
        app.menu = None;
        app.update(0.1);
        app.end_flight();
        app.ended = None;
        for (w, h) in [(80, 24), (100, 30), (60, 17), (40, 12), (20, 6), (8, 3), (2, 2), (1, 1)] {
            let area = Rect::new(0, 0, w, h);
            for kind in [None, Some(MenuKind::Title), Some(MenuKind::Pause), Some(MenuKind::Results)] {
                for help in [false, true] {
                    let n = kind.map_or(1, |kind| Menu { kind, sel: 0 }.items().len());
                    for sel in 0..n {
                        app.menu = kind.map(|kind| Menu { kind, sel });
                        app.help = help;
                        app.draw(&mut Buffer::empty(area), area);
                    }
                }
            }
        }
    }

    /// The clubhouse too, wide and close to everything in it, with a board
    /// full of medals.
    #[test]
    fn the_clubhouse_fits_small_terminals() {
        let mut app = App::new(crate::blit::Blitter::Half, false);
        for c in &board::ALL {
            app.progress.set(&format!("board.{}", c.key), if c.near { 1.0 } else { 9999.0 });
        }
        for (w, h) in [(80, 24), (60, 17), (30, 9), (20, 6), (8, 3), (1, 1)] {
            let area = Rect::new(0, 0, w, h);
            for p in PLACES {
                app.look_at(&format!("{p:?}"));
                for close in [false, true] {
                    app.club.as_mut().unwrap().close = close;
                    app.draw(&mut Buffer::empty(area), area);
                }
            }
        }
    }

    /// In at the door, round the room, a talk to its end, and out to fly;
    /// then an open flight, onto the board, and home again.
    /// The front wall went dark and light as the eye came in: the building's
    /// shadow on the grass fell on it too.
    #[test]
    fn the_club_walls_keep_their_light() {
        let mut app = App::new(Blitter::Half, false);
        app.enter_club();
        let area = Rect::new(0, 0, 100, 30);
        let mut seen = Vec::new();
        for i in 0..36 {
            app.update(0.1);
            if i % 6 == 0 {
                let mut buf = Buffer::empty(area);
                app.draw(&mut buf, area);
                // (a patch of the wall, so that its boards even out)
                let sum: u32 = (14..26).flat_map(|x| (3..9).map(move |y| (x, y))).map(|at| if let Color::Rgb(r, ..) = buf[at].fg { r as u32 } else { 0 }).sum();
                seen.push(sum / 72);
            }
        }
        let (lo, hi) = (seen.iter().min().unwrap(), seen.iter().max().unwrap());
        assert!(hi - lo < 25, "{seen:?}");
    }

    #[test]
    fn a_visit_to_the_club() {
        let mut app = App::new(crate::blit::Blitter::Half, false);
        let key = |app: &mut App, c: KeyCode| app.on_key(KeyEvent::new(c, KeyModifiers::NONE));
        let at = |app: &App| app.club.as_ref().map(|c| (c.place(), c.close));
        assert_eq!(at(&app), Some((Place::Door, false)));
        key(&mut app, KeyCode::Left);
        assert_eq!(at(&app), Some((Place::Kit, false)));
        let pages = club::lines(Place::Kit, &app.progress).len();
        for _ in 0..pages {
            key(&mut app, KeyCode::Enter);
            assert_eq!(at(&app), Some((Place::Kit, true)));
        }
        key(&mut app, KeyCode::Enter);
        assert_eq!(at(&app), Some((Place::Kit, false)), "the talk never ends");
        key(&mut app, KeyCode::Right);
        key(&mut app, KeyCode::Enter);
        assert!(app.menu.is_some());
        key(&mut app, KeyCode::Esc);
        assert!(app.menu.is_none() && app.club.is_some() && !app.quit, "Esc left the club");
        // to the board, and off for "Stay up"
        while at(&app).unwrap().0 != Place::Board {
            key(&mut app, KeyCode::Left);
        }
        key(&mut app, KeyCode::Enter);
        for _ in 0..4 {
            key(&mut app, KeyCode::Down);
        }
        key(&mut app, KeyCode::Enter);
        assert!(app.club.is_none() && app.open && app.course.rings.is_empty());
        for _ in 0..60 {
            app.update(1.0 / 60.0);
        }
        assert!((app.tally.up - 1.0).abs() < 0.01 && app.tally.far > 10.0, "{:?}", app.tally);
        app.tally.up = 700.0;
        app.glider.state = State::Landed;
        app.end_flight();
        let o = app.outcome.as_ref().unwrap();
        assert!(o.open && o.medals == [("Stay up", "silver")], "{:?}", o.medals);
        assert_eq!(app.progress.best(Craft::Sailplane), None, "an open flight has a score");
        app.open_menu(MenuKind::Results);
        key(&mut app, KeyCode::Esc);
        assert_eq!(at(&app), Some((Place::Door, false)));
    }

    /// All of the help shows on 80x24.
    #[test]
    fn the_help_fits_80_by_24() {
        let area = Rect::new(0, 0, 80, 24);
        let mut buf = Buffer::empty(area);
        help(&mut buf, area);
        let text: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(text.contains("SOARING") && text.contains("wings level, gently."));
    }
}

#[cfg(test)]
mod sound_and_ghost {
    use super::*;

    #[test]
    fn it_sounds_only_in_flight_and_as_set() {
        let mut app = App::new(crate::blit::Blitter::Half, false);
        app.start(Craft::Sailplane);
        app.menu = None;
        app.update(0.1);
        assert!(app.sounding().vario.is_some() && app.sounding().wind > 0.0);
        app.glider.vario = -5.0;
        assert_eq!(app.sounding().vario, Some(-5.0));
        app.glider.brakes = true;
        assert_eq!(app.sounding().vario, Some(-1.0), "the brakes set off the sink tone");
        app.next_sound();
        assert!(app.sounding().vario.is_none() && app.sounding().wind > 0.0);
        app.next_sound();
        assert_eq!(app.sounding(), Live::default());
        app.sound = Sound::All;
        app.paused = true;
        assert_eq!(app.sounding(), Live::default());
        app.start(Craft::Wingsuit);
        assert!(app.sounding().vario.is_none());
    }

    /// `GHOST=file.ppm cargo test --release ghost_picture` draws the ghost
    /// ahead of the craft, for looking at.
    #[test]
    fn ghost_picture() {
        let Ok(path) = std::env::var("GHOST") else { return };
        let mut app = App::new(crate::blit::Blitter::Half, false);
        app.start(Craft::Sailplane);
        app.menu = None;
        let mut run = Ghost::default();
        for i in 0..240 {
            let g = &app.glider;
            let mut ahead = Glider::new(Craft::Sailplane, g.pos + g.forward() * 45.0 + Vec3::new(9.0, 3.0, 0.0), g.yaw);
            ahead.bank = 0.4;
            run.record(app.time, &ahead, i == 239);
            app.update(1.0 / 60.0);
        }
        app.time -= 0.5;
        app.ghost = Some(run);
        app.screenshot(&path, 640, 360).unwrap();
    }

    /// `FIELD=dir cargo test --release field_pictures` draws the airfield
    /// from the air: abeam it, on the way in, and about to touch down.
    #[test]
    fn field_pictures() {
        let Ok(dir) = std::env::var("FIELD") else { return };
        let mut app = App::new(crate::blit::Blitter::Half, false);
        app.renderer.use_gpu(&app.terrain);
        app.start_open(Craft::Sailplane);
        let mark = app.course.mark.unwrap();
        let south = std::f64::consts::PI;
        for (name, x, up, z, yaw) in [("abeam", 330.0, 90.0, 40.0, 4.3), ("final", 0.0, 45.0, 620.0, south), ("flare", 0.0, 5.0, 90.0, south)] {
            app.glider.pos = mark + Vec3::new(x, up, z);
            app.glider.yaw = yaw;
            app.settle_camera();
            app.screenshot(&format!("{dir}/{name}.ppm"), 640, 360).unwrap();
        }
        app.view = View::Cockpit;
        for (name, at) in [("front", Vec3::new(4.0, 5.0, 75.0)), ("side", Vec3::new(80.0, 25.0, 60.0))] {
            app.glider.pos = field::origin() + field::to_world(at);
            let to = field::to_world(Vec3::new(8.0, 0.0, 0.0) - at);
            app.glider.yaw = to.x.atan2(to.z);
            app.glider.pitch = (-at.y / 90.0).atan();
            app.screenshot(&format!("{dir}/{name}.ppm"), 640, 360).unwrap();
        }
    }

    /// `TIMES=1 cargo test --release club_times -- --nocapture`: where a
    /// frame of the clubhouse goes.
    #[test]
    fn club_times() {
        if std::env::var("TIMES").is_err() {
            return;
        }
        let mut app = App::new(crate::blit::Blitter::Octant, false);
        app.renderer.use_gpu(&app.terrain);
        app.look_at("wide");
        let room = Room::new(&app.field, &app.progress);
        let mut own = Club::default();
        own.t = 7.3;
        let c = &own;
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        for _ in 0..20 {
            std::hint::black_box(room.scene(c));
        }
        println!("the scene and its shadows {:.1} ms", ms(t) / 20.0);
        let (mesh, shadow) = room.scene(c);
        println!("{} triangles in the room, {} outside", mesh.t.len(), app.field.yard.t.len());
        let from = c.camera().pos;
        for (w, h) in [(160, 96), (320, 192), (640, 360)] {
            let mut cam = c.camera();
            cam.aspect = w as f64 / h as f64;
            let (mut img, mut depth) = (vec![[0f32; 3]; w * h], vec![f32::INFINITY; w * h]);
            let mut time = |what: &str, soft: Option<f64>, light: &(dyn Fn(&crate::mesh::Spot) -> [f32; 3] + Sync)| {
                let t = Instant::now();
                for _ in 0..10 {
                    depth.fill(f32::INFINITY);
                    let mut cv = crate::mesh::Canvas { img: &mut img, depth: &mut depth, w, h, threads: 8 };
                    crate::mesh::draw(&mut cv, &cam, cam.pos, &mesh, soft, light);
                }
                println!("{w}x{h} {what} {:.1} ms", ms(t) / 10.0);
            };
            time("shapes alone", None, &|s| s.c);
            time("and corners", Some(0.28), &|s| s.c);
            time("and light", Some(0.28), &|s| room.light(s, &shadow, cam.pos));
            let t = Instant::now();
            for _ in 0..10 {
                let mut cv = crate::mesh::Canvas { img: &mut img, depth: &mut depth, w, h, threads: 8 };
                crate::mesh::draw(&mut cv, &cam, from, &app.field.yard, None, &|s| s.c);
            }
            println!("{w}x{h} the yard behind it {:.1} ms", ms(t) / 10.0);
        }
        for (w, h) in [(80, 24), (160, 48), (320, 90)] {
            let area = Rect::new(0, 0, w, h);
            let mut buf = Buffer::empty(area);
            for i in 0..50 {
                if i == 20 {
                    println!("{w}x{h} cells, the whole frame:");
                }
                let t = Instant::now();
                app.draw(&mut buf, area);
                if i >= 20 && i % 10 == 0 {
                    println!("  {:.1} ms", ms(t));
                }
            }
        }
    }

    /// The second time round, the first run's recording is where the craft
    /// was, moment by moment.
    #[test]
    fn a_recorded_run_flies_again() {
        let mut app = App::new(crate::blit::Blitter::Half, false);
        app.start(Craft::Wingsuit);
        app.menu = None;
        let mut track = Vec::new();
        for _ in 0..300 {
            app.update(1.0 / 60.0);
            if app.glider.state != State::Flying {
                break;
            }
            track.push((app.time, app.glider.pos));
        }
        assert!(track.len() > 60, "flew only {} frames", track.len());
        let run = app.run.clone();
        app.start(Craft::Wingsuit);
        assert!(app.ghost_now().is_none(), "a ghost with no file");
        app.ghost = Some(run);
        for (t, p) in &track[..track.len() - 20] {
            app.time = *t;
            let g = app.ghost_now().unwrap();
            assert!((g.pos - *p).mag() < 1.0, "{:?} against {p:?}", g.pos);
        }
    }
}

#[cfg(test)]
mod pad_flying {
    use super::*;

    /// A pad held in a steep turn with a little back pressure, then the
    /// turn reversed, then the stick pulled right back: no stall, and
    /// nothing jumps from one frame to the next.
    #[test]
    fn a_pad_turn_does_not_stall_or_jerk() {
        let mut app = App::new(crate::blit::Blitter::Half, false);
        for craft in [Craft::Sailplane, Craft::HangGlider, Craft::Paraglider, Craft::Wingsuit] {
            app.start(craft);
            app.menu = None;
            let dt = 1.0 / 60.0;
            let (mut bank0, mut pitch0) = (app.glider.bank, app.glider.pitch);
            let mut worst: (f64, f64) = (0.0, 0.0);
            for i in 0..(30.0 / dt) as usize {
                let t = i as f64 * dt;
                let (x, y) = if t < 10.0 { (1.0, 0.25) } else if t < 20.0 { (-1.0, 0.25) } else { (0.0, 1.0) };
                app.on_pad(PadState { x, y, held: vec![], pressed: vec![] });
                app.update(dt);
                let g = &app.glider;
                if g.state != State::Flying {
                    break;
                }
                assert!(!g.stalled, "{craft:?} stalled at {t:.1} s, v {:.1}, bank {:.0}", g.v, g.bank.to_degrees());
                worst.0 = worst.0.max((g.bank - bank0).abs().to_degrees());
                worst.1 = worst.1.max((g.pitch - pitch0).abs().to_degrees());
                bank0 = g.bank;
                pitch0 = g.pitch;
            }
            println!("{craft:?}: biggest change in a frame: bank {:.2} deg, nose {:.2} deg", worst.0, worst.1);
            assert!(worst.0 < 2.5 && worst.1 < 1.5, "{craft:?} jerks: {worst:?}");
        }
    }
}
