//! The catalog's preview (hub/RECORDING.md): `CAST=file.cast cargo test
//! --release preview` plays the game through its own pad input, in real time,
//! and writes what the terminal would show as an asciicast v3, 100x30.
//! Quadrant blocks, which every font has; colours rounded to keep it small.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use std::fmt::Write;
use std::time::{Duration, Instant};

use crate::air::wrap_delta;
use crate::app::App;
use crate::blit::Blitter;
use crate::glider::{Craft, Kind, State};
use crate::lines::Line;
use crate::pad::{Button, PadState};
use crate::score::Flight;

const W: u16 = 100;
const H: u16 = 30;
const FPS: u32 = 10;

struct Cast {
    out: String,
    shown: Buffer,
    first: bool,
}

/// A colour in steps of 16, as a colour code.
fn code(c: Color, base: u8) -> String {
    let near = |v: u8| (((v as u32 + 8) / 16) * 16).min(255);
    match c {
        Color::Rgb(r, g, b) => format!("{};2;{};{};{}", base + 8, near(r), near(g), near(b)),
        _ => format!("{}", base + 9),
    }
}

impl Cast {
    fn frame(&mut self, buf: &Buffer) {
        let mut s = String::from(if self.first { "\x1b[?1049h\x1b[?25l\x1b[2J" } else { "" });
        let (mut pen, mut at) = ((String::new(), String::new()), None);
        for y in 0..H {
            for x in 0..W {
                let (c, o) = (&buf[(x, y)], &self.shown[(x, y)]);
                let look = (code(c.fg, 30), code(c.bg, 40));
                if !self.first && c.symbol() == o.symbol() && look == (code(o.fg, 30), code(o.bg, 40)) {
                    continue;
                }
                if at != Some((x, y)) {
                    write!(s, "\x1b[{};{}H", y + 1, x + 1).unwrap();
                }
                match (look.0 != pen.0, look.1 != pen.1) {
                    (true, true) => write!(s, "\x1b[{};{}m", look.0, look.1).unwrap(),
                    (true, false) => write!(s, "\x1b[{}m", look.0).unwrap(),
                    (false, true) => write!(s, "\x1b[{}m", look.1).unwrap(),
                    _ => {}
                }
                pen = look;
                s.push_str(c.symbol());
                at = Some((x + 1, y));
            }
        }
        self.event(if self.first { 0.05 } else { 1.0 / FPS as f64 }, &s);
        self.shown = buf.clone();
        self.first = false;
    }

    fn event(&mut self, dt: f64, s: &str) {
        let s = s.replace('\\', "\\\\").replace('"', "\\\"").replace('\x1b', "\\u001b");
        writeln!(self.out, "[{dt:.3}, \"o\", \"{s}\"]").unwrap();
    }
}

/// Where a pilot would hold the stick for the next ring, and the trick it asks for.
fn pilot(app: &App) -> PadState {
    let mut p = PadState::default();
    let g = &app.glider;
    if g.state != State::Flying {
        return p;
    }
    let suit = g.craft == Craft::Wingsuit;
    let rings = &app.course.rings[app.course.next..];
    // (no turning back for a ring in a wingsuit: the first one ahead)
    let ahead = |r: &&crate::course::Ring| !suit || wrap_delta(g.pos.x, r.c.x) * g.yaw.sin() + wrap_delta(g.pos.z, r.c.z) * g.yaw.cos() > 0.0;
    let Some(i) = rings.iter().position(|r| ahead(&r)) else { return p };
    let r = &rings[i];
    let far = (wrap_delta(g.pos.x, r.c.x).powi(2) + wrap_delta(g.pos.z, r.c.z).powi(2)).sqrt();
    // close to one, begin the turn for the next
    let next = rings.get(i + 1).map_or(r.c, |q| q.c);
    let aim = if suit && far < 60.0 { r.c + (next - r.c) * ((60.0 - far) / 240.0) } else if suit || far < 140.0 { r.c } else { r.c - r.n * 70.0 };
    let err = wrap_delta(g.pos.x, aim.x).atan2(wrap_delta(g.pos.z, aim.z)) - g.yaw;
    let err = (err + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    let bank = g.bank_for(err, if suit { 3.0 } else { 1.6 }, 0.75);
    p.x = (g.bank_of(g.roll_for(bank)) / g.craft.lean()).clamp(-1.0, 1.0);
    if suit {
        // over the way to the ring: faster, so steeper; under it, slower
        let high = g.pos.y - r.c.y - far / 3.05;
        p.y = -(high * 0.013).clamp(-0.3, 0.5);
        if let Some(ask) = app.course.gate(app.course.next).filter(|_| far < 35.0 && g.trick.is_none()) {
            p.pressed.push(match (ask, app.course.next / 2 % 2) {
                (Kind::Roll, 0) => Button::BumperL,
                (Kind::Roll, _) => Button::BumperR,
                (Kind::Flip, 0) => Button::TriggerL,
                _ => Button::TriggerR,
            });
        }
    }
    p
}

#[test]
fn preview() {
    let Ok(path) = std::env::var("CAST") else { return };
    let mut app = App::new(Blitter::Quadrant, false);
    app.renderer.use_gpu(&app.terrain);
    let area = Rect::new(0, 0, W, H);
    let mut cast = Cast { out: String::new(), shown: Buffer::empty(area), first: true };
    cast.out = format!("{{\"version\":3,\"term\":{{\"cols\":{W},\"rows\":{H},\"type\":\"xterm-256color\"}},\"title\":\"Soaring\",\"env\":{{\"TERM\":\"xterm-256color\",\"COLORTERM\":\"truecolor\",\"LANG\":\"C.UTF-8\"}}}}\n");
    // (what is flown, seconds flown before the scene, seconds shown)
    let scenes: [(Option<Flight>, f64, f64); 4] = [
        (Some(Line::Needles.into()), 4.0, 14.0),
        (Some(Craft::Sailplane.into()), 12.0, 6.0),
        (Some(Line::Steps.into()), 5.0, 13.0),
        (None, 0.0, 5.0),
    ];
    for (flight, before, secs) in scenes {
        match flight {
            Some(f) => app.start(f),
            None => app.enter_club(),
        }
        for _ in 0..(before * 60.0) as u32 {
            let pad = pilot(&app);
            app.on_pad(pad);
            app.update(1.0 / 60.0);
        }
        let t0 = Instant::now();
        for i in 0..(secs * FPS as f64) as u32 {
            let mut pad = if flight.is_some() { pilot(&app) } else { PadState::default() };
            // a look round the room
            if flight.is_none() && [2, 4].iter().any(|s| i / (FPS / 2) == s * 2) {
                pad.x = -1.0;
            }
            for _ in 0..6 {
                app.on_pad(pad);
                app.update(1.0 / (6 * FPS) as f64);
                pad = if flight.is_some() { pilot(&app) } else { PadState { x: app.pad_x(), ..Default::default() } };
            }
            let mut buf = Buffer::empty(area);
            app.draw(&mut buf, area);
            cast.frame(&buf);
            std::thread::sleep((Duration::from_secs(1) * (i + 1) / FPS).saturating_sub(t0.elapsed()));
        }
        println!("{:?}: ring {} of {}, {} missed, {} gates, {:?}", flight.map(|f| f.name()), app.course.next, app.course.rings.len(), app.course.missed, app.score.gates, app.glider.state);
    }
    cast.event(0.1, "\x1b[0m\x1b[?25h\x1b[?1049l");
    std::fs::write(path, cast.out).unwrap();
}
