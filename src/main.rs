mod air;
mod app;
mod blit;
mod camera;
mod course;
mod glider;
mod glyphs;
mod math;
mod octants;
mod render;
mod terrain;

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::{execute, ExecutableCommand};
use log::{debug, info};
use ratatui::backend::CrosstermBackend;
use ratatui::style::{Color, Style};
use ratatui::Terminal;

use app::App;
use blit::Blitter;

const FRAME: Duration = Duration::from_millis(16);
const SNAPSHOT: Duration = Duration::from_millis(500);

const USAGE: &str = "\
Usage: soaring [options]

Gliding over a mountain valley: no engine, only height and the air.

  -r, --renderer NAME   ascii, octant, sextant, quadrant, half or braille;
                        the default picks the best blocks the terminal shows
      --bench           draw 200 frames at 100x30 and print the time
      --shot FILE       write the start view as a PPM picture and exit
      --cockpit         start in the cockpit view
      --fly SECS,ROLL,PITCH
                        (with --shot) fly that long first, controls -1..1
  -h, --help            this text
  -V, --version         the version
";

fn restore() {
    let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags);
    let _ = disable_raw_mode();
    let _ = io::stdout().execute(LeaveAlternateScreen);
}

fn main() -> io::Result<()> {
    env_logger::init();
    let mut blitter = blit::best_for_terminal();
    let mut bench = false;
    let mut shot: Option<String> = None;
    let mut cockpit = false;
    let mut fly: Vec<f64> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(());
            }
            "-V" | "--version" => {
                println!("soaring {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "-r" | "--renderer" => {
                let v = args.next().unwrap_or_default();
                match Blitter::parse(&v) {
                    Some(b) => blitter = b,
                    None => {
                        eprintln!("soaring: unknown renderer {v:?}\n\n{USAGE}");
                        std::process::exit(2);
                    }
                }
            }
            "--bench" => bench = true,
            "--shot" => shot = args.next(),
            "--cockpit" => cockpit = true,
            "--fly" => fly = args.next().unwrap_or_default().split(',').filter_map(|x| x.trim().parse().ok()).collect(),
            s => {
                eprintln!("soaring: unknown option {s}\n\n{USAGE}");
                std::process::exit(2);
            }
        }
    }
    if bench {
        return run_bench(blitter);
    }
    if let Some(path) = shot {
        let mut app = App::new(blitter, false);
        if cockpit {
            app.view = app::View::Cockpit;
        }
        for chunk in fly.chunks(3) {
            if let [s, r, p] = *chunk {
                app.autofly(s, r, p);
            }
        }
        app.settle_camera();
        return app.screenshot(&path, 640, 360);
    }

    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore();
        hook(info);
    }));

    enable_raw_mode()?;
    io::stdout().execute(EnterAlternateScreen)?;
    let releases = crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false);
    if releases {
        let _ = execute!(io::stdout(), PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::REPORT_EVENT_TYPES | KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES));
    }
    info!("soaring starting, key releases {releases}");
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    terminal.draw(|f| {
        let a = f.area();
        let s = "Raising the mountains...";
        f.buffer_mut().set_string(a.x + a.width.saturating_sub(s.len() as u16) / 2, a.y + a.height / 2, s, Style::default().fg(Color::Rgb(200, 220, 240)));
    })?;
    let mut app = App::new(blitter, releases);
    if cockpit {
        app.view = app::View::Cockpit;
    }
    let result = run(&mut terminal, &mut app);
    restore();
    info!("soaring exiting");
    result
}

fn run(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, app: &mut App) -> io::Result<()> {
    let mut last = Instant::now();
    let mut last_snap = Instant::now();
    while !app.quit {
        let now = Instant::now();
        let dt = (now - last).as_secs_f64().min(0.1);
        last = now;
        app.update(dt);
        if app.moving() || app.renderer.settling() || app.help {
            terminal.draw(|f| {
                let area = f.area();
                app.draw(f.buffer_mut(), area);
            })?;
        }
        if last_snap.elapsed() >= SNAPSHOT {
            app.snapshot();
            last_snap = Instant::now();
        }
        let deadline = now + FRAME;
        loop {
            let wait = deadline.saturating_duration_since(Instant::now());
            if !event::poll(wait)? {
                break;
            }
            match event::read()? {
                Event::Key(k) => app.on_key(k),
                Event::Resize(w, h) => debug!("resize {w}x{h}"),
                _ => {}
            }
            if app.quit {
                break;
            }
        }
    }
    Ok(())
}

fn run_bench(blitter: Blitter) -> io::Result<()> {
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    let t0 = Instant::now();
    let mut app = App::new(blitter, false);
    println!("terrain and air: {:.0} ms", t0.elapsed().as_secs_f64() * 1000.0);
    let area = Rect::new(0, 0, 100, 30);
    let mut buf = Buffer::empty(area);
    let t1 = Instant::now();
    let mut worst: f64 = 0.0;
    for _ in 0..200 {
        app.update(1.0 / 30.0);
        let f = Instant::now();
        app.draw(&mut buf, area);
        worst = worst.max(f.elapsed().as_secs_f64() * 1000.0);
    }
    let avg = t1.elapsed().as_secs_f64() * 1000.0 / 200.0;
    println!("{} at 100x30: {avg:.1} ms a frame on average, worst {worst:.1} ms", blitter.name());
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn clouds_exist() {
        let t = crate::terrain::Terrain::generate();
        let sun = crate::math::Vec3::new(-0.42, 0.62, 0.66).normalize();
        let air = crate::air::Air::new(&t, sun);
        assert!(air.thermals.len() > 200, "thermals {}", air.thermals.len());
        let mut hits = 0;
        let mut maxc: f64 = 0.0;
        for th in air.thermals.iter().take(50) {
            let (cx, cz) = air.core_at(th, crate::air::CLOUD_BASE);
            let c = air.cloud(cx, cz, 0.0);
            maxc = maxc.max(c);
            if c > 0.0 { hits += 1; }
        }
        assert!(hits > 40 && maxc > 0.5, "cloud at core: {hits} of 50, max {maxc}");
    }
}

#[cfg(test)]
mod fly_course {
    use crate::air::wrap_delta;
    use crate::glider::{Controls, State};

    /// Steer for each ring in turn, as a player would, and report how far
    /// the course gets.
    #[test]
    fn autopilot() {
        let mut app = crate::app::App::new(crate::blit::Blitter::Half, false);
        let dt = 1.0 / 60.0;
        let mut t: f64 = 0.0;
        let mut last_ring = 0;
        let mut touchdown_on_strip = None;
        while t < 1500.0 && app.glider.state == State::Flying {
            let g = &app.glider;
            let (roll, pitch, brakes) = if let Some(r) = app.course.rings.get(app.course.next) {
                // aim at a point before the ring along its direction, then
                // at the ring itself
                let to_ring = (wrap_delta(g.pos.x, r.c.x).powi(2) + wrap_delta(g.pos.z, r.c.z).powi(2)).sqrt();
                // past the ring's plane without going through: come round
                let rel = crate::math::Vec3::new(wrap_delta(r.c.x, g.pos.x), 0.0, wrap_delta(r.c.z, g.pos.z));
                let past = r.leg != 2 && to_ring < 250.0 && rel.dot(r.n) > 15.0;
                let aim = if past { r.c - r.n * 300.0 } else if to_ring < 140.0 { r.c } else { r.c - r.n * 70.0 };
                let dx = wrap_delta(g.pos.x, aim.x);
                let dz = wrap_delta(g.pos.z, aim.z);
                let mut err = dx.atan2(dz) - g.yaw;
                err = (err + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
                let want_bank = (err * 1.6).clamp(-0.75, 0.75);
                let roll = ((want_bank - g.bank) * 4.0).clamp(-1.0, 1.0);
                let dist = (dx * dx + dz * dz).sqrt().max(1.0);
                let dh = r.c.y - g.pos.y;
                // steer the glide: brakes and speed when high, slow when low
                let slope = dh / dist;
                // circle slowly in the thermal, as a pilot does
                let want_v = if r.leg == 2 { 22.0 } else if slope < -0.08 { 34.0 } else if slope > -0.03 { 21.5 } else { 26.0 };
                (roll, ((want_v - g.v) * 0.5).clamp(-1.0, 1.0), slope < -0.09 && dh < -15.0)
            } else {
                let lowish = g.agl(&app.terrain) < 60.0;
                // down the strip's centre line, toward its far end
                let ax = crate::terrain::AIRFIELD.0 * crate::terrain::SIZE;
                let az = crate::terrain::AIRFIELD.1 * crate::terrain::SIZE - crate::terrain::STRIP.1;
                let mut err = wrap_delta(g.pos.x, ax).atan2(wrap_delta(g.pos.z, az)) - g.yaw;
                err = (err + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
                let want_bank = (err * 1.2).clamp(-0.3, 0.3);
                (((want_bank - g.bank) * 4.0).clamp(-1.0, 1.0), ((if lowish { 22.0 } else { 26.0 } - g.v) * 0.5).clamp(-1.0, 1.0), g.agl(&app.terrain) > 30.0)
            };
            let c = Controls { roll: if roll.abs() < 0.05 { 0.0 } else { roll }, pitch: if pitch.abs() < 0.05 { 0.0 } else { pitch }, auto_level: false, brakes };
            let p0 = app.glider.pos;
            app.glider.update(dt, &c, &app.air, &app.terrain, app.time);
            app.time += dt;
            app.course.check(p0, app.glider.pos);
            if touchdown_on_strip.is_none() && app.glider.state != State::Flying {
                touchdown_on_strip = Some(app.glider.on_airfield());
                let g = &app.glider;
                let ax = crate::terrain::AIRFIELD.0 * crate::terrain::SIZE;
                let az = crate::terrain::AIRFIELD.1 * crate::terrain::SIZE;
                println!("touchdown {:?} at {:+.0} m east, {:+.0} m north of the strip's middle, {:.0} km/h, heading {:.0}", g.state, wrap_delta(ax, g.pos.x), wrap_delta(az, g.pos.z), g.v * 3.6, g.yaw.to_degrees());
            }
            if app.course.next != last_ring {
                let r = &app.course.rings[app.course.next - 1];
                println!("t={:6.1} ring {:2} leg {} alt {:5.0} agl {:4.0} v {:4.1} vario {:+.1}", t, app.course.next, r.leg, app.glider.pos.y, app.glider.agl(&app.terrain), app.glider.v * 3.6, app.glider.vario);
                last_ring = app.course.next;
            }
            t += dt;
        }
        println!("missed {}", app.course.missed);
        println!("end t={:.0} rings {}/{} state {:?} alt {:.0} agl {:.0}", t, app.course.next, app.course.rings.len(), app.glider.state, app.glider.pos.y, app.glider.agl(&app.terrain));
        assert!(app.course.done(), "the course was not finished: {}/{} rings", app.course.next, app.course.rings.len());
        assert!(app.course.missed <= 2, "{} rings missed", app.course.missed);
        assert_eq!(app.glider.state, State::Landed);
        assert_eq!(touchdown_on_strip, Some(true), "landed off the strip");
    }
}

