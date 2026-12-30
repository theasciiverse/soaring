mod air;
mod app;
mod audio;
mod blit;
mod board;
mod camera;
mod club;
mod course;
mod field;
mod ghost;
mod glider;
mod glyphs;
mod gpu;
mod math;
mod lines;
mod mesh;
mod octants;
mod pad;
mod people;
#[cfg(test)]
mod preview;
mod render;
mod score;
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
      --cpu             draw on the processor, not the graphics card
      --bench           time the drawing on both, at three sizes
      --shot FILE       write the start view as a PPM picture and exit
      --cockpit         start in the cockpit view
      --club PLACE      (with --shot) the clubhouse: wide, board, hazel, kea,
                        kit, door, logbook, ines or arlo
      --fly SECS,ROLL,PITCH
                        (with --shot) fly that long first, controls -1..1
  -c, --craft NAME      fly straight away, without the menu: sailplane,
                        hang, para, wingsuit, needles or steps (1 to 6)
      --mute            no sound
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
    let mut blitter_given = false;
    let mut bench = false;
    let mut shot: Option<String> = None;
    let mut cockpit = false;
    let mut mute = false;
    let mut cpu = false;
    let mut craft: score::Flight = glider::Craft::Sailplane.into();
    let mut craft_given = false;
    let mut fly: Vec<f64> = Vec::new();
    let mut club: Option<String> = None;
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
                    Some(b) => {
                        blitter = b;
                        blitter_given = true;
                    }
                    None => {
                        eprintln!("soaring: unknown renderer {v:?}\n\n{USAGE}");
                        std::process::exit(2);
                    }
                }
            }
            "--bench" => bench = true,
            "--shot" => shot = args.next(),
            "--cockpit" => cockpit = true,
            "--club" => club = args.next(),
            "--mute" => mute = true,
            "--cpu" => cpu = true,
            "-c" | "--craft" => {
                craft_given = true;
                craft = match args.next().as_deref() {
                    Some("sailplane") | Some("1") => glider::Craft::Sailplane.into(),
                    Some("hang") | Some("hangglider") | Some("2") => glider::Craft::HangGlider.into(),
                    Some("para") | Some("paraglider") | Some("3") => glider::Craft::Paraglider.into(),
                    Some("wingsuit") | Some("4") => glider::Craft::Wingsuit.into(),
                    Some("needles") | Some("5") => lines::Line::Needles.into(),
                    Some("steps") | Some("6") => lines::Line::Steps.into(),
                    other => {
                        eprintln!("soaring: unknown craft {other:?}\n\n{USAGE}");
                        std::process::exit(2);
                    }
                }
            }
            "--fly" => fly = args.next().unwrap_or_default().split(',').filter_map(|x| x.trim().parse().ok()).collect(),
            s => {
                eprintln!("soaring: unknown option {s}\n\n{USAGE}");
                std::process::exit(2);
            }
        }
    }
    if bench {
        return run_bench(blitter, cpu);
    }
    if let Some(path) = shot {
        let mut app = App::new(blitter, false);
        if !cpu {
            app.renderer.use_gpu(&app.terrain);
        }
        if let Some(at) = club {
            app.look_at(&at);
            return app.screenshot(&path, 640, 360);
        }
        app.start(craft);
        if cockpit {
            app.view = app::View::Cockpit;
        }
        for chunk in fly.chunks(3) {
            if let [s, r, p] = *chunk {
                app.autofly(s, r, p);
            }
        }
        app.settle_camera();
        let g = &app.glider;
        eprintln!("v {:.1} m/s, flight path {:.1} deg, nose {:.1} deg, agl {:.0} m", g.v, g.gamma.to_degrees(), g.pitch.to_degrees(), g.agl(&app.terrain));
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
    if !cpu {
        app.renderer.use_gpu(&app.terrain);
    }
    app.progress = score::Progress::load();
    app.load_settings();
    if blitter_given {
        app.renderer.blitter = blitter;
    }
    if craft_given {
        app.start(craft);
    }
    if cockpit {
        app.view = app::View::Cockpit;
    }
    let audio = audio::Audio::new(mute);
    app.sound_ok = audio.available();
    let result = run(&mut terminal, &mut app, &audio);
    restore();
    info!("soaring exiting");
    result
}

fn run(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, app: &mut App, audio: &audio::Audio) -> io::Result<()> {
    let mut last = Instant::now();
    let mut last_snap = Instant::now();
    let mut pads = pad::Pads::new();
    info!("pads connected {}", pads.connected());
    while !app.quit {
        let now = Instant::now();
        let dt = (now - last).as_secs_f64().min(0.1);
        last = now;
        app.on_pad(pads.poll());
        if app.quit {
            break;
        }
        app.update(dt);
        audio.set(app.sounding(), app.take_sfx());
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

/// Frame times on the processor and on the graphics card, in flight and in the
/// clubhouse, at three sizes of terminal: a second of settling in, then a second and a half of
/// measuring.
fn run_bench(blitter: Blitter, cpu: bool) -> io::Result<()> {
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    let t0 = Instant::now();
    let mut app = App::new(blitter, false);
    app.start(glider::Craft::Sailplane);
    println!("terrain and air: {:.0} ms; {}", t0.elapsed().as_secs_f64() * 1000.0, blitter.name());
    for gpu in [false, true] {
        if gpu {
            let t = Instant::now();
            if cpu {
                break;
            }
            app.renderer.use_gpu(&app.terrain);
            println!("graphics card: {:.0} ms to set up", t.elapsed().as_secs_f64() * 1000.0);
        }
        println!("on {}:", app.renderer.device());
        for (w, h, club) in [(80, 24, false), (160, 48, false), (320, 90, false), (80, 24, true), (160, 48, true), (320, 90, true)] {
            let area = Rect::new(0, 0, w, h);
            let mut buf = Buffer::empty(area);
            if club {
                // (come to rest, as it mostly is)
                app.enter_club();
                app.look_at("wide");
            } else {
                app.start(glider::Craft::Sailplane);
            }
            let mut times = Vec::new();
            let t = Instant::now();
            while t.elapsed().as_secs_f64() < 2.5 {
                app.update(1.0 / 60.0);
                let f = Instant::now();
                app.draw(&mut buf, area);
                if t.elapsed().as_secs_f64() > 1.0 {
                    times.push(f.elapsed().as_secs_f64() * 1000.0);
                }
            }
            times.sort_by(f64::total_cmp);
            let (spp, div) = app.renderer.detail();
            println!("  {w}x{h}{}: {:.1} ms a frame, slowest twentieth {:.1} ms; resolution 1/{div}, {spp} samples", if club { " clubhouse" } else { "" }, times[times.len() / 2], times[times.len() * 19 / 20]);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn clouds_exist() {
        let t = crate::terrain::Terrain::generate();
        let sun = crate::math::Vec3::new(-0.42, 0.62, 0.66).normalize();
        let air = crate::air::Air::new(&t, sun, 6.7);
        assert!(air.thermals.len() > 200, "thermals {}", air.thermals.len());
        let clouds = crate::air::CloudMap::new(&air, 0.0);
        let mut hits = 0;
        let mut maxc: f64 = 0.0;
        for th in air.thermals.iter().take(50) {
            let (cx, cz) = air.core_at(th, crate::air::CLOUD_BASE);
            let c = clouds.cover(cx, cz);
            maxc = maxc.max(c);
            if c > 0.0 { hits += 1; }
        }
        assert!(hits > 40 && maxc > 0.5, "cloud at core: {hits} of 50, max {maxc}");
    }
}

#[cfg(test)]
mod fly_course {
    use crate::lines::Line;
    use crate::score::Flight;
    use crate::air::wrap_delta;
    use crate::glider::{Controls, Craft, Kind, State, Trick};
    use std::f64::consts::{PI, TAU};

    fn wrap_pi(a: f64) -> f64 {
        (a + PI).rem_euclid(TAU) - PI
    }

    /// Steer for each ring in turn, as a pilot would, and return (rings
    /// flown, rings missed, touched down on the strip, final state).
    fn fly(flight: impl Into<Flight>) -> (usize, usize, usize, Option<bool>, State) {
        fly_as(flight, false)
    }

    /// The same, or as a player does: the easy steering, a fifth of a second
    /// late.
    fn fly_as(flight: impl Into<Flight>, player: bool) -> (usize, usize, usize, Option<bool>, State) {
        let mut app = crate::app::App::new(crate::blit::Blitter::Half, false);
        let flight = flight.into();
        let craft = flight.craft;
        app.start(flight);
        let mut turn = 0;
        let mut late = std::collections::VecDeque::from(vec![0.0; 12]);
        // speeds: circling, cruising, diving to lose height
        let (circle, cruise, fast) = match craft {
            Craft::Sailplane => (22.0, 23.0, 34.0),
            Craft::HangGlider => (11.5, 12.5, 18.0),
            Craft::Paraglider => (10.0, 10.5, 13.5),
            _ => (44.0, 46.0, 60.0),
        };
        let dt = 1.0 / 60.0;
        let mut t: f64 = 0.0;
        let mut touchdown = None;
        let mut last_ring = 0;
        let mut last_ring_t = 0.0;
        let mut landed_t = 0.0;
        while t < 1800.0 && matches!(app.glider.state, State::Flying) {
            let g = &app.glider;
            // a wingsuit cannot turn back for a ring: aim at the first one ahead
            let mut aim_i = app.course.next;
            if craft == Craft::Wingsuit {
                while let Some(r) = app.course.rings.get(aim_i) {
                    let ahead = wrap_delta(g.pos.x, r.c.x) * g.yaw.sin() + wrap_delta(g.pos.z, r.c.z) * g.yaw.cos();
                    if ahead > 0.0 || aim_i >= app.course.next + 2 {
                        break;
                    }
                    aim_i += 1;
                }
            }
            let (roll, pitch, brakes) = if let Some(r) = app.course.rings.get(aim_i) {
                let to_ring = (wrap_delta(g.pos.x, r.c.x).powi(2) + wrap_delta(g.pos.z, r.c.z).powi(2)).sqrt();
                let rel = crate::math::Vec3::new(wrap_delta(r.c.x, g.pos.x), 0.0, wrap_delta(r.c.z, g.pos.z));
                let circling = r.leg == app.course.legs.len() - 3 + 1 && craft != Craft::Wingsuit && craft != Craft::Sailplane || (craft == Craft::Sailplane && r.leg == 2);
                let past = !circling && to_ring < 250.0 && rel.dot(r.n) > 15.0;
                let lead = if craft == Craft::Wingsuit { 120.0 } else { 70.0 };
                // lead the turn: close to a ring, aim between it and the next
                let next = app.course.rings.get(aim_i + 1).map_or(r.c, |q| q.c);
                let aim = if craft == Craft::Wingsuit { if to_ring < 60.0 { r.c + (next - r.c) * ((60.0 - to_ring) / 60.0 * 0.25) } else { r.c } } else if past { r.c - r.n * 300.0 } else if to_ring < 140.0 { r.c } else { r.c - r.n * lead };
                let dx = wrap_delta(g.pos.x, aim.x);
                let dz = wrap_delta(g.pos.z, aim.z);
                let err = wrap_pi(dx.atan2(dz) - g.yaw);
                // above the ring in a climb: push out of the core, fast, as a pilot would
                let high = circling && craft != Craft::Sailplane && r.c.y - g.pos.y < -8.0;
                let lim = if high && to_ring > 30.0 { 0.35 } else { 0.75 };
                let want_bank = g.bank_for(err, if craft == Craft::Wingsuit { 3.0 } else { 1.6 }, lim);
                let roll = g.roll_for(want_bank);
                let dist = (dx * dx + dz * dz).sqrt().max(1.0);
                let slope = (r.c.y - g.pos.y) / dist;
                let glide = match craft { Craft::Sailplane => 0.045, Craft::HangGlider => 0.09, Craft::Paraglider => 0.11, _ => 0.33 };
                let ridge = r.leg == 0 && matches!(craft, Craft::HangGlider | Craft::Paraglider);
                // (on the trick lines, by whether it is over or under the way there)
                let high_by = g.pos.y - r.c.y - to_ring / 3.05;
                let want_v = if !app.course.gates.is_empty() { 58.0 + (high_by * 0.35).clamp(-8.0, 14.0) } else if craft == Craft::Wingsuit { 58.0 } else if high { fast } else if ridge { craft.spec().v_trim } else if circling { circle } else if slope < -glide * 1.6 { fast } else if slope > -glide * 0.7 { circle } else { cruise };
                (roll, g.pitch_for(want_v), craft == Craft::Sailplane && slope < -0.09 && r.c.y - g.pos.y < -15.0)
            } else {
                if craft == Craft::Wingsuit {
                    app.glider.deploy();
                }
                let g = &app.glider;
                let ax = crate::terrain::AIRFIELD.0 * crate::terrain::SIZE;
                let az = crate::terrain::AIRFIELD.1 * crate::terrain::SIZE - crate::terrain::STRIP.1;
                // (the canopy flies on straight: the club is beyond the lake)
                let err = if g.craft == Craft::Canopy { 0.0 } else { wrap_pi(wrap_delta(g.pos.x, ax).atan2(wrap_delta(g.pos.z, az)) - g.yaw) };
                let want_bank = g.bank_for(err, 1.2, 0.3);
                let lowish = g.agl(&app.terrain) < 60.0;
                (g.roll_for(want_bank), g.pitch_for(if lowish { circle } else { cruise }), craft == Craft::Sailplane && g.agl(&app.terrain) > 30.0)
            };
            let c = Controls { roll, pitch: if pitch.abs() < 0.05 { 0.0 } else { pitch }, stick: 0.0, auto_level: false, brakes };
            // (the roll that gives a bank, back to the bank asked for)
            let c = if player {
                let s = app.glider.craft.lean();
                late.push_back((app.glider.bank_of(c.roll) / s).clamp(-1.0, 1.0));
                Controls { roll: late.pop_front().unwrap(), auto_level: true, ..c }
            } else {
                c
            };
            let p0 = app.glider.pos;
            app.glider.update(dt, &c, &app.air, &app.terrain, app.time);
            app.time += dt;
            app.after_step();
            // a trick at each gate that asks, and one more after it
            let i = app.course.next;
            let far = app.course.rings.get(i).map_or(1e9, |r| (wrap_delta(app.glider.pos.x, r.c.x).powi(2) + wrap_delta(app.glider.pos.z, r.c.z).powi(2)).sqrt());
            if let Some(ask) = app.course.gate(i).filter(|_| far < 35.0 && app.glider.trick.is_none()) {
                turn += 1;
                app.trick(match (ask, turn % 2) {
                    (Kind::Roll, 0) => Trick::RollLeft,
                    (Kind::Roll, _) => Trick::RollRight,
                    (Kind::Flip, 0) => Trick::Front,
                    _ => Trick::Back,
                });
            }
            let missed = app.course.missed;
            if app.course.check(p0, app.glider.pos) {
                app.score.ring(app.course.missed - missed);
                app.at_gate(app.course.next - 1);
            }
            if app.glider.craft == Craft::Wingsuit && app.glider.state == State::Flying {
                app.score.near(app.clearance(), dt);
            }
            if touchdown.is_none() && app.glider.state != State::Flying {
                touchdown = Some(app.glider.on_airfield());
                landed_t = t;
            }
            if app.course.next != last_ring {
                last_ring = app.course.next;
                last_ring_t = t;
                let g = &app.glider;
                println!("{craft:?} t={t:6.1} ring {last_ring:2}/{} alt {:5.0} agl {:4.0} {:4.0} km/h", app.course.rings.len(), g.pos.y, g.agl(&app.terrain), g.v * 3.6);
            }
            t += dt;
        }
        let g = &app.glider;
        println!("{craft:?} end t={t:.0}: {}/{} rings, {} missed, state {:?}, on strip {:?}, agl {:.0}", app.course.next, app.course.rings.len(), app.course.missed, g.state, touchdown, g.agl(&app.terrain));
        // the par times must be within a good pilot's reach
        let flown = if craft == Craft::Wingsuit { last_ring_t } else { landed_t };
        println!("{craft:?}: {:.0} s against par {:.0}, {} bonus rings", flown, crate::score::par(flight), app.course.bonus.len());
        // for judging the club's bests by: they should be a good flight
        // away, not out of reach
        let s = &app.score;
        let (who, best) = crate::club::club_best(flight);
        println!("{}: {:.0} points before the landing, {:.0} of them proximity, {:.0} for {} tricks and {} gates of {}; {who} has {best}", flight.name(), s.total(), s.proximity, s.tricks, s.trick_n, s.gates, app.course.gates.iter().flatten().count());
        assert!(flown > 0.0 && flown <= crate::score::par(flight), "{craft:?} took {flown:.0} s, par {}", crate::score::par(flight));
        assert!(!app.course.bonus.is_empty() || !app.course.gates.is_empty(), "{craft:?} has no bonus rings");
        assert!(s.gates * 10 >= app.course.gates.iter().flatten().count() * 8, "trick gates missed");
        (app.course.next, app.course.rings.len(), app.course.missed, touchdown, g.state)
    }

    #[test]
    fn sailplane() {
        let (n, total, missed, strip, state) = fly(Craft::Sailplane);
        assert_eq!(n, total, "course not finished");
        assert!(missed <= 2, "{missed} missed");
        assert_eq!(state, State::Landed);
        assert_eq!(strip, Some(true), "landed off the strip");
    }

    #[test]
    fn hang_glider() {
        let (n, total, missed, _, state) = fly(Craft::HangGlider);
        assert_eq!(n, total, "course not finished");
        assert!(missed <= 3, "{missed} missed");
        assert_eq!(state, State::Landed);
    }

    #[test]
    fn paraglider() {
        let (n, total, missed, _, state) = fly(Craft::Paraglider);
        assert_eq!(n, total, "course not finished");
        assert!(missed <= 3, "{missed} missed");
        assert_eq!(state, State::Landed);
    }

    #[test]
    fn needles() {
        trick_line(Line::Needles);
    }

    #[test]
    fn steps() {
        trick_line(Line::Steps);
    }

    fn trick_line(line: Line) {
        for player in [false, true] {
        let (n, total, missed, _, state) = fly_as(line, player);
        assert!(total >= 12, "a line of only {total} rings");
        assert_eq!(n, total, "line not finished");
        assert!(missed <= 1, "{missed} missed");
        assert_eq!(state, State::Landed);
        }
    }

    #[test]
    fn wingsuit() {
        let (n, total, missed, _, state) = fly(Craft::Wingsuit);
        assert!(total >= 8, "a line of only {total} rings");
        assert_eq!(n, total, "line not finished");
        assert!(missed <= 2, "{missed} missed");
        assert_eq!(state, State::Landed);
    }
}

#[cfg(test)]
mod probe {
    /// `JUMP=dir cargo test --release jump_pictures` draws the trick lines
    /// from a little before every ring, with a trick under way at each gate.
    #[test]
    fn jump_pictures() {
        use crate::glider::{Kind, Trick};
        let Ok(dir) = std::env::var("JUMP") else { return };
        let mut app = crate::app::App::new(crate::blit::Blitter::Half, false);
        app.renderer.use_gpu(&app.terrain);
        for l in [crate::lines::Line::Needles, crate::lines::Line::Steps] {
            app.start(l);
            app.settle_camera();
            app.screenshot(&format!("{dir}/{l:?}-start.ppm"), 640, 360).unwrap();
            for i in 0..app.course.rings.len() {
                let r = app.course.rings[i];
                println!("{l:?} {i:2} at {:.0} {:.0} {:.0}, {:.0} m up, {:?}", r.c.x, r.c.y, r.c.z, r.c.y - app.terrain.height(r.c.x, r.c.z), app.course.gate(i));
                app.course.next = i;
                app.glider.pos = r.c - r.n * 75.0 + crate::math::Vec3::new(0.0, 22.0, 0.0);
                app.glider.yaw = r.n.x.atan2(r.n.z);
                app.glider.pitch = -0.2;
                (app.glider.trick, app.glider.spin, app.glider.flip) = match app.course.gate(i) {
                    Some(Kind::Roll) => (Some((Trick::RollRight, 0.4)), 2.2, 0.0),
                    Some(Kind::Flip) => (Some((Trick::Back, 0.35)), 0.0, 1.8),
                    None => (None, 0.0, 0.0),
                };
                app.settle_camera();
                app.screenshot(&format!("{dir}/{l:?}-{i:02}.ppm"), 640, 360).unwrap();
            }
        }
    }

    /// A hillshade map of the range round the club, for looking at.
    #[test]
    fn map() {
        let Ok(path) = std::env::var("MAP") else { return };
        let app = crate::app::App::new(crate::blit::Blitter::Half, false);
        let t = &app.terrain;
        let (x0, z0, w, h, m) = (3000.0, 4000.0, 770usize, 1000usize, 12.0);
        let mut out = format!("P6 {w} {h} 255\n").into_bytes();
        for j in 0..h {
            for i in 0..w {
                let (x, z) = (x0 + i as f64 * m, z0 + (h - 1 - j) as f64 * m);
                let y = t.height(x, z);
                let n = t.normal(x, z);
                let l = (n.x * -0.6 + n.y * 0.6 + n.z * 0.5).max(0.0);
                let band = if (y / 250.0).fract() < 0.04 { 0.6 } else { 1.0 };
                let c = |a: f64| (a * l * band * 255.0).clamp(0.0, 255.0) as u8;
                let (r, g, b) = if y < 431.0 { (0.2, 0.4, 0.8) } else if y < 1000.0 { (0.5, 0.8, 0.4) } else if y < 1900.0 { (0.8, 0.7, 0.5) } else { (1.0, 1.0, 1.0) };
                out.extend([c(r), c(g), c(b)]);
            }
        }
        std::fs::write(path, out).unwrap();
    }
}
