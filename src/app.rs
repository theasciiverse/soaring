//! The game: the glider, the air, the course, the views and the HUD.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use log::{debug, info};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};

use crate::air::{wrap_delta, Air};
use crate::blit::Blitter;
use crate::camera::Camera;
use crate::course::Course;
use crate::glider::{Controls, Craft, Glider, State};
use crate::math::Vec3;
use crate::render::{Overlay, Renderer, Scene};
use crate::terrain::Terrain;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Act {
    RollLeft,
    RollRight,
    Faster,
    Slower,
    Brakes,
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
    pub quit: bool,
    releases: bool,
    held: HashMap<Act, Instant>,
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
        let mut app = App {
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
            quit: false,
            releases,
            held: HashMap::new(),
            msg: String::new(),
            msg_until: Instant::now(),
            course_start: 0.0,
            finished: None,
            cam_offset: Vec3::new(0.0, 4.5, -19.0),
            leg: 0,
        };
        app.say("Off tow at 850 m over the club. Fly through the gold ring.", 6.0);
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

    pub fn restart(&mut self) {
        self.start(self.chosen());
    }

    /// A new flight in this craft.
    pub fn start(&mut self, craft: Craft) {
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
            Craft::Wingsuit | Craft::Canopy => Course::wingsuit(&self.terrain, &air),
        };
        self.air = air;
        let (pos, yaw) = self.course.start;
        self.glider = Glider::new(craft, pos, yaw);
        self.time = 0.0;
        self.course_start = 0.0;
        self.finished = None;
        self.leg = 0;
        self.paused = false;
        self.held.clear();
        self.renderer = Renderer::new(self.renderer.blitter);
        self.settle_camera();
        info!("start {craft:?}");
        let s = match craft {
            Craft::Sailplane => "Sailplane: off tow at 850 m over the club. Fly through the gold ring.",
            Craft::HangGlider => "Hang glider: off the hill into the wind, then along the face.",
            Craft::Paraglider => "Paraglider: off the hill into the wind, then along the face.",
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
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => self.quit = true,
            KeyCode::Char('q') | KeyCode::Esc => {
                if self.help {
                    self.help = false;
                } else {
                    self.quit = true;
                }
            }
            KeyCode::Char('h') | KeyCode::Char('?') | KeyCode::F(1) => self.help = !self.help,
            KeyCode::Char(' ') => {
                self.paused = !self.paused;
                info!("paused {}", self.paused);
            }
            KeyCode::Char('v') => {
                self.view = if self.view == View::Chase { View::Cockpit } else { View::Chase };
                info!("view {:?}", self.view);
            }
            KeyCode::Char('n') => {
                self.renderer.blitter = self.renderer.blitter.next();
                let name = self.renderer.blitter.name();
                info!("blitter {name}");
                self.say(&format!("Drawn in {name}."), 2.0);
            }
            KeyCode::Char('l') => {
                self.auto_level = !self.auto_level;
                let s = if self.auto_level { "Wings level themselves when you let go." } else { "The bank stays where you leave it, as in a real glider." };
                self.say(s, 3.0);
            }
            KeyCode::Char('i') => {
                self.invert = !self.invert;
                self.held.clear();
                let s = if self.invert { "Up arrow: nose up, slower." } else { "Up arrow: nose down, faster (as a stick)." };
                self.say(s, 3.0);
            }
            KeyCode::Char('r') => self.restart(),
            KeyCode::Char('1') => self.start(Craft::Sailplane),
            KeyCode::Char('2') => self.start(Craft::HangGlider),
            KeyCode::Char('3') => self.start(Craft::Paraglider),
            KeyCode::Char('4') => self.start(Craft::Wingsuit),
            KeyCode::Char('p') | KeyCode::Char('P') => {
                if self.glider.deploy() {
                    info!("canopy open");
                    self.say("Canopy open. Steer for a flat spot and land.", 5.0);
                }
            }
            _ => {}
        }
    }

    pub fn update(&mut self, dt: f64) {
        let now = Instant::now();
        self.held.retain(|_, until| *until > now);
        if self.paused || self.help {
            return;
        }
        let on = |a: Act| if self.held.contains_key(&a) { 1.0 } else { 0.0 };
        let c = Controls { roll: on(Act::RollRight) - on(Act::RollLeft), pitch: on(Act::Faster) - on(Act::Slower), auto_level: self.auto_level, brakes: on(Act::Brakes) > 0.0 };
        let before = self.glider.state;
        let steps = (dt / (1.0 / 120.0)).ceil().max(1.0) as usize;
        let h = dt / steps as f64;
        for _ in 0..steps {
            let p0 = self.glider.pos;
            self.glider.update(h, &c, &self.air, &self.terrain, self.time);
            self.time += h;
            if self.course.check(p0, self.glider.pos) {
                let n = self.course.next;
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
        if self.glider.state != before {
            info!("glider {:?}", self.glider.state);
            match self.glider.state {
                State::Landed => {
                    if self.course.done() && self.glider.on_airfield() {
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
        let g = &self.glider;
        let f = g.forward();
        let shake = if self.paused { 0.0 } else { g.shake * 0.35 * ((self.time * 23.0).sin() + (self.time * 17.0).cos()) };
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
                let fov = if g.craft == Craft::Wingsuit { 74.0 } else { 62.0 };
                Camera::new(pos, dir, g.bank * 0.55, fov)
            }
            View::Cockpit => {
                let _ = f;
                let dir = g.nose() + Vec3::new(0.0, 0.02 * shake, 0.0);
                Camera::new(g.pos + Vec3::new(0.0, 0.9, 0.0), dir, g.bank, if g.craft == Craft::Wingsuit { 80.0 } else { 70.0 })
            }
        }
    }

    pub fn moving(&self) -> bool {
        !self.paused && !self.help && !matches!(self.glider.state, State::Crashed(_)) && !(self.glider.state == State::Landed && self.glider.v <= 0.0)
    }

    pub fn draw(&mut self, buf: &mut Buffer, area: Rect) {
        let cam = self.camera();
        let scene = Scene { terrain: &self.terrain, air: &self.air, sun: self.sun, time: self.time };
        let ov = Overlay { course: Some(&self.course), glider: (self.view == View::Chase).then_some(&self.glider) };
        self.renderer.draw(buf, area, &scene, &cam, &ov);
        self.hud(buf, area);
        if self.help {
            help(buf, area);
        }
    }

    /// Write the view as a PPM picture, w x h pixels.
    pub fn screenshot(&self, path: &str, w: usize, h: usize) -> std::io::Result<()> {
        let cam = self.camera();
        let scene = Scene { terrain: &self.terrain, air: &self.air, sun: self.sun, time: self.time };
        let ov = Overlay { course: Some(&self.course), glider: (self.view == View::Chase).then_some(&self.glider) };
        let img = self.renderer.picture(&scene, &cam, &ov, w, h);
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        for c in img {
            out.extend_from_slice(&c);
        }
        std::fs::write(path, out)
    }

    /// Fly for a while with fixed controls, for screenshots and tests.
    pub fn autofly(&mut self, secs: f64, roll: f64, pitch: f64) {
        let c = Controls { roll, pitch, auto_level: self.auto_level, brakes: false };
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
        if g.stalled && g.state == State::Flying {
            put(buf, " STALL ", Style::default().bg(Color::Red).fg(Color::White).add_modifier(Modifier::BOLD));
        }
        let elapsed = self.finished.unwrap_or(self.time - self.course_start);
        let got = self.course.next.min(self.course.rings.len()) - self.course.missed;
        let missed = if self.course.missed > 0 { format!(" ({} missed)", self.course.missed) } else { String::new() };
        let right = format!("Rings {}/{}{}  {}  ", got, self.course.rings.len(), missed, clock(elapsed));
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
            let keys = " ←→ bank  ↑↓ speed  b brakes  v view  h help ";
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
        if self.paused && !self.help {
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
    let lines = [
        "SOARING",
        "",
        "No engine: only height, and the air. Find rising air,",
        "climb in it, and spend the height to get somewhere.",
        "",
        "  ← → or A D   bank and turn",
        "  ↑ ↓ or W S   nose down (faster) / nose up (slower)",
        "  b (hold)     airbrakes (sailplane): lose height, and land",
        "  i            swap ↑ and ↓",
        "  l            wings level by themselves, or stay banked",
        "  v            chase view or cockpit",
        "  n            ASCII, octants, sextants, quadrants, half blocks, braille",
        "  p            pull the parachute (wingsuit)",
        "  1 2 3 4      sailplane, hang glider, paraglider, wingsuit",
        "  space        pause",
        "  r            fly again",
        "  q or Esc     quit",
        "",
        "Rising air: under the cumulus clouds (thermals; circle",
        "in them), and where the wind meets a slope (fly along",
        "the face). Behind a ridge the air sinks and is rough.",
        "The tape on the right shows climb (green) and sink (red).",
        "Land on the club's strip, wings level, gently.",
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
        buf.set_string(x0 + 2, y0 + 1 + i as u16, l, st);
    }
}
