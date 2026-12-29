//! The flyer: a sailplane, a wingsuit, or the wingsuit's canopy. Arcade
//! controls over honest physics: the sink rate comes from each craft's
//! polar, banking costs height, speed and height trade through total
//! energy, and too slow for the bank stalls it.

use crate::air::Air;
use crate::math::Vec3;
use crate::terrain::{self, Terrain, SIZE, WATER};

pub const G: f64 = 9.81;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Craft {
    Sailplane,
    HangGlider,
    Paraglider,
    Wingsuit,
    Canopy,
}

/// A craft's figures. Polar: sink = a v^3 + b n^2 / v (parasitic and
/// induced drag); its minimum sink s at speed v comes from a = s / (4 v^3)
/// and b = 3 a v^4.
pub struct Spec {
    a: f64,
    b: f64,
    v_stall: f64,
    v_max: f64,
    pub v_trim: f64,
    max_bank: f64,
    roll_rate: f64,
    /// How fast the pitch keys change the speed to fly, m/s per second.
    pitch_rate: f64,
    /// How fast the speed follows, m/s per second.
    accel: f64,
    /// Inertia: how long the roll rate takes to build or die away, and the
    /// change of speed (so the nose), in seconds.
    roll_lag: f64,
    pitch_lag: f64,
}

impl Craft {
    /// How far a full stick leans it when steering the easy way, radians.
    pub fn lean(self) -> f64 {
        match self {
            Craft::Sailplane | Craft::HangGlider => 45f64,
            Craft::Paraglider => 40.0,
            Craft::Wingsuit => 58.0,
            Craft::Canopy => 32.0,
        }
        .to_radians()
    }

    pub fn spec(self) -> Spec {
        let deg = std::f64::consts::PI / 180.0;
        match self {
            // minimum sink 0.55 m/s at 76 km/h, best glide about 1:43 at 108 km/h
            Craft::Sailplane => Spec { a: 1.4847e-5, b: 8.662, v_stall: 17.5, v_max: 70.0, v_trim: 24.0, max_bank: 60.0 * deg, roll_rate: 50.0 * deg, pitch_rate: 14.0, accel: 4.0, roll_lag: 0.45, pitch_lag: 0.55 },
            // a flex wing: minimum sink about 0.9 m/s at 36 km/h, best glide
            // about 13:1 at 45 km/h, 100 km/h at most
            Craft::HangGlider => Spec { a: 2.25e-4, b: 6.75, v_stall: 8.5, v_max: 28.0, v_trim: 11.5, max_bank: 55.0 * deg, roll_rate: 40.0 * deg, pitch_rate: 8.0, accel: 3.0, roll_lag: 0.6, pitch_lag: 0.6 },
            // minimum sink about 1.05 m/s at 34 km/h, trim 38 km/h, best glide
            // about 10:1, 56 km/h on the speed bar
            Craft::Paraglider => Spec { a: 3.06e-4, b: 7.48, v_stall: 7.0, v_max: 15.5, v_trim: 10.5, max_bank: 50.0 * deg, roll_rate: 45.0 * deg, pitch_rate: 5.0, accel: 2.0, roll_lag: 0.85, pitch_lag: 0.8 },
            // minimum sink about 14 m/s at 144 km/h, best glide about 3.3:1
            // near 180 km/h, as a big competition suit
            Craft::Wingsuit => Spec { a: 5.47e-5, b: 420.0, v_stall: 30.0, v_max: 85.0, v_trim: 46.0, max_bank: 70.0 * deg, roll_rate: 110.0 * deg, pitch_rate: 22.0, accel: 9.0, roll_lag: 0.28, pitch_lag: 0.35 },
            // a ram-air canopy: about 40 km/h forward, 4.5 m/s down
            Craft::Canopy => Spec { a: 0.0, b: 0.0, v_stall: 0.0, v_max: 12.0, v_trim: 11.0, max_bank: 35.0 * deg, roll_rate: 60.0 * deg, pitch_rate: 0.0, accel: 3.0, roll_lag: 0.7, pitch_lag: 0.6 },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Flying,
    Landed,
    Crashed(&'static str),
}

/// The wingsuit's tricks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trick {
    RollLeft,
    RollRight,
    Front,
    Back,
}

/// What a trick gate asks for: either way round will do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Roll,
    Flip,
}

impl Trick {
    pub fn kind(self) -> Kind {
        match self {
            Trick::RollLeft | Trick::RollRight => Kind::Roll,
            Trick::Front | Trick::Back => Kind::Flip,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Trick::RollLeft => "left roll",
            Trick::RollRight => "right roll",
            Trick::Front => "front flip",
            Trick::Back => "back flip",
        }
    }

    /// Seconds from start to finish.
    fn secs(self) -> f64 {
        if self.kind() == Kind::Roll { 0.9 } else { 1.15 }
    }
}

pub struct Controls {
    /// -1 roll left, +1 roll right.
    pub roll: f64,
    /// +1 nose down (faster), -1 nose up (slower): moves the trimmed
    /// speed, and it stays where it is left (the keys).
    pub pitch: f64,
    /// A stick held forward (+1) or back (-1) from the trimmed speed:
    /// forward toward the top speed, back toward minimum sink, and let go
    /// it flies the trimmed speed again (a game pad's stick).
    pub stick: f64,
    /// The easy way to steer: `roll` is how far to lean, not how fast to
    /// roll, so a stick held still is a steady turn and one let go flies
    /// level; and the nose answers a light push lightly. Off, `roll` is a
    /// rate and the bank stays where it is left.
    pub auto_level: bool,
    /// Airbrakes out: much more sink, for losing height and landing.
    pub brakes: bool,
}

#[derive(Clone)]
pub struct Glider {
    pub craft: Craft,
    pub pos: Vec3,
    /// Heading, radians, 0 north (+z), growing to the east.
    pub yaw: f64,
    pub bank: f64,
    /// Airspeed, m/s.
    pub v: f64,
    target_v: f64,
    /// Roll rate now, rad/s, and the change of speed now, m/s per second:
    /// both build up and die away rather than jump.
    roll_vel: f64,
    acc: f64,
    /// Climb rate of the air plus the glider's own sink: what a total
    /// energy variometer shows.
    pub vario: f64,
    /// Flight path angle, radians, smoothed.
    pub gamma: f64,
    /// Where the nose points above the horizon, radians: the flight path
    /// plus the angle of attack, which grows as the speed falls. The view
    /// and the model follow it, so pushing over shows the ground and
    /// pulling up shows the sky.
    pub pitch: f64,
    pub stalled: bool,
    /// How deep in the stall, 0 to 1, eased so it cannot flicker.
    stall_depth: f64,
    pub state: State,
    /// Ground track speed, m/s.
    pub ground_speed: f64,
    /// Metres flown over the ground.
    pub distance: f64,
    /// A small shake from rough air, for the view.
    pub shake: f64,
    pub brakes: bool,
    /// How fast it was coming down when it touched, m/s.
    pub touchdown: f64,
    /// The trick under way, and how far through it is, 0 to 1.
    pub trick: Option<(Trick, f64)>,
    /// One just finished, for the score to take.
    pub done: Option<Trick>,
    /// How far round a roll and a flip have turned the body, radians. Only
    /// the body: the flight goes on beneath it.
    pub spin: f64,
    pub flip: f64,
    /// A push along from a trick, m/s over the ground, dying away: not
    /// airspeed, which would turn into height.
    pub push: f64,
}

impl Glider {
    pub fn new(craft: Craft, pos: Vec3, yaw: f64) -> Glider {
        let v = craft.spec().v_trim;
        // a wingsuit exit starts slow and dives for speed
        let (v, target_v) = if craft == Craft::Wingsuit { (32.0, 58.0) } else { (v, v) };
        let mut g = Glider { craft, pos, yaw, bank: 0.0, v, target_v, roll_vel: 0.0, acc: 0.0, vario: 0.0, gamma: 0.0, pitch: 0.0, stalled: false, stall_depth: 0.0, state: State::Flying, ground_speed: v, distance: 0.0, shake: 0.0, brakes: false, touchdown: 0.0, trick: None, done: None, spin: 0.0, flip: 0.0, push: 0.0 };
        g.pitch = g.alpha();
        g
    }

    /// The angle of attack: the craft's trim angle, growing as the speed
    /// falls.
    fn alpha(&self) -> f64 {
        let trim: f64 = match self.craft {
            Craft::Sailplane => 4.0,
            Craft::HangGlider => 6.0,
            Craft::Wingsuit => 10.0,
            Craft::Paraglider | Craft::Canopy => 0.0,
        };
        (trim.to_radians() * (self.craft.spec().v_trim / self.v.max(5.0)).powi(2)).min(0.4)
    }

    pub fn forward(&self) -> Vec3 {
        Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos())
    }

    /// Where the nose points, pitch included.
    pub fn nose(&self) -> Vec3 {
        Vec3::new(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), self.yaw.cos() * self.pitch.cos())
    }

    pub fn sink(&self, v: f64, bank: f64) -> f64 {
        if self.craft == Craft::Canopy {
            return 4.5 / bank.cos().max(0.3);
        }
        let s = self.craft.spec();
        let n = 1.0 / bank.cos().max(0.2);
        s.a * v * v * v + s.b * n * n / v
    }

    /// The roll input that brings the bank to `want` smoothly, for the
    /// planner and the autopilot: aim for a roll rate that closes the gap
    /// over three of the craft's roll lags, which the lag cannot overshoot.
    pub fn roll_for(&self, want: f64) -> f64 {
        let s = self.craft.spec();
        let rate = (want - self.bank) / (2.5 * s.roll_lag);
        let u = (rate / s.roll_rate).clamp(-1.0, 1.0);
        if u.abs() < 0.02 {
            0.0
        } else {
            u
        }
    }

    /// The bank `roll_for` was asked for, from the roll it gave (short of
    /// its limits).
    #[cfg(test)]
    pub fn bank_of(&self, roll: f64) -> f64 {
        let s = self.craft.spec();
        self.bank + roll * s.roll_rate * 2.5 * s.roll_lag
    }

    /// The bank to fly for a heading error, for the planner and the
    /// autopilot: `k` per radian of error, damped by the turn already
    /// going, so the roll lag does not set it swinging.
    pub fn bank_for(&self, err: f64, k: f64, lim: f64) -> f64 {
        let v = self.v.max(5.0);
        let lag = 2.5 * self.craft.spec().roll_lag;
        let turn = G * self.bank.tan() / v;
        let d = ((1.4 * (G * k * lag / v).sqrt() - 1.0) * v / G).max(0.0);
        (err * k - turn * d).clamp(-lim, lim)
    }

    /// The pitch input that sets the speed to fly to `want` (for the
    /// autopilot in the tests).
    #[cfg(test)]
    pub fn pitch_for(&self, want: f64) -> f64 {
        let s = self.craft.spec();
        if s.pitch_rate <= 0.0 {
            return 0.0;
        }
        let u = ((want - self.target_v) / (0.25 * s.pitch_rate)).clamp(-1.0, 1.0);
        if u.abs() < 0.02 {
            0.0
        } else {
            u
        }
    }

    pub fn stall_speed(&self, bank: f64) -> f64 {
        self.craft.spec().v_stall * (1.0 / bank.cos().max(0.2)).sqrt()
    }

    /// Open the parachute (the wingsuit only).
    pub fn deploy(&mut self) -> bool {
        if self.craft != Craft::Wingsuit || self.state != State::Flying {
            return false;
        }
        self.craft = Craft::Canopy;
        (self.trick, self.spin, self.flip, self.push) = (None, 0.0, 0.0, 0.0);
        self.target_v = 11.0;
        self.bank = 0.0;
        true
    }

    /// Begin a trick (the wingsuit only, one at a time).
    pub fn start_trick(&mut self, k: Trick) -> bool {
        let ok = self.craft == Craft::Wingsuit && self.state == State::Flying && self.trick.is_none();
        if ok {
            self.trick = Some((k, 0.0));
        }
        ok
    }

    /// Carry a trick on. A roll slips to its side; a back flip pops up and
    /// holds back, a front flip drops and shoots on. Gives the push to the right
    /// and up, m/s.
    fn turn_over(&mut self, dt: f64) -> (f64, f64) {
        let Some((k, p)) = self.trick else { return (0.0, 0.0) };
        let p = p + dt / k.secs();
        if p >= 1.0 {
            (self.trick, self.done, self.spin, self.flip) = (None, Some(k), 0.0, 0.0);
            return (0.0, 0.0);
        }
        self.trick = Some((k, p));
        let round = std::f64::consts::TAU * p * p * (3.0 - 2.0 * p);
        let push = (std::f64::consts::PI * p).sin();
        match k {
            Trick::RollLeft => {
                self.spin = -round;
                (-22.0 * push, 0.0)
            }
            Trick::RollRight => {
                self.spin = round;
                (22.0 * push, 0.0)
            }
            Trick::Front => {
                self.flip = -round;
                self.push += 9.0 * dt;
                (0.0, -12.0 * push)
            }
            Trick::Back => {
                self.flip = round;
                self.push -= 7.0 * dt;
                (0.0, 14.0 * push)
            }
        }
    }

    pub fn update(&mut self, dt: f64, c: &Controls, air: &Air, t: &Terrain, time: f64) {
        match self.state {
            State::Flying => {}
            State::Landed => {
                // roll out to a stop
                let f = self.forward();
                self.v = (self.v - 3.0 * dt).max(0.0);
                self.pos = self.pos + f * (self.v * dt);
                self.pos.y = t.height(self.pos.x, self.pos.z) + 0.6;
                self.bank *= (-dt * 3.0).exp();
                self.vario = 0.0;
                return;
            }
            State::Crashed(_) => return,
        }

        let spec = self.craft.spec();
        // roll: the rate asked for, reached over the craft's roll lag
        let want = if c.auto_level {
            // over three roll lags, which hardly overshoots
            let lean = c.roll.clamp(-1.0, 1.0) * self.craft.lean();
            ((lean - self.bank) / (3.0 * spec.roll_lag)).clamp(-spec.roll_rate, spec.roll_rate)
        } else if c.roll != 0.0 {
            c.roll * spec.roll_rate
        } else if self.craft != Craft::Sailplane {
            -self.bank * if self.craft == Craft::Sailplane { 1.2 } else { 1.8 }
        } else {
            0.0
        };
        self.roll_vel += (want - self.roll_vel) * (1.0 - (-dt / spec.roll_lag).exp());
        self.bank += self.roll_vel * dt;
        // no steeper than the speed holds: the bank whose stall speed is
        // the speed now, less a margin (so a turn alone never stalls)
        let hold = if spec.v_stall > 0.0 { ((spec.v_stall / self.v.max(1.0)).powi(2) * 1.1).min(1.0).acos() } else { spec.max_bank };
        let lim = spec.max_bank.min(hold.max(10f64.to_radians()));
        if self.bank.abs() > lim {
            self.bank = self.bank.clamp(-lim, lim);
            if self.roll_vel * self.bank > 0.0 {
                self.roll_vel = 0.0;
            }
        }

        // pitch sets the speed to fly; speed and height trade on the way
        let slowest = spec.v_stall * 1.08;
        if c.pitch != 0.0 && spec.pitch_rate > 0.0 {
            self.target_v = (self.target_v + c.pitch * spec.pitch_rate * dt).clamp(slowest, spec.v_max);
        }
        let stall = self.stall_speed(self.bank);
        // the stick: forward and back from the trimmed speed
        let s = c.stick.clamp(-1.0, 1.0);
        let mut fly = if s >= 0.0 { self.target_v + s * (spec.v_max - self.target_v) } else { self.target_v + s * (self.target_v - slowest).max(0.0) };
        // in a turn, fly faster: never under 1.12 times the stall speed
        if spec.v_stall > 0.0 {
            fly = fly.max(stall * 1.12);
        }
        // a stall comes on below the stall speed and goes once well above
        // it, easing in and out
        self.stalled = if self.stalled { self.v < stall * 1.05 } else { self.v < stall * 0.97 };
        let depth = if self.stalled { 1.0 } else { 0.0 };
        self.stall_depth += (depth - self.stall_depth) * (1.0 - (-dt * 3.0).exp());
        if self.stalled {
            // the nose drops and the wing unloads: speed comes back
            fly = fly.max(stall * 1.25);
            self.bank *= (-dt * 0.8).exp();
        }
        // the speed eases toward the speed to fly, and the change itself
        // builds over the pitch lag, so the nose moves smoothly
        let (gain, most) = if c.auto_level && !self.stalled { (0.6, spec.accel * (0.5 + 0.5 * s.abs().max(c.pitch.abs()))) } else { (1.5, spec.accel) };
        let want = ((fly - self.v) * gain).clamp(-most, most);
        self.acc += (want - self.acc) * (1.0 - (-dt / spec.pitch_lag).exp());
        let dv = self.acc * dt;
        let v0 = self.v;
        self.v += dv;
        // a canopy opening brakes hard, without climbing
        let energy_dh = if self.craft == Craft::Canopy { 0.0 } else { -(v0 + 0.5 * dv) * dv / G };

        let (w, rough) = air.lift(t, self.pos, time);
        let mut sink = self.sink(self.v, self.bank);
        sink += 3.5 * self.stall_depth;
        if c.brakes && self.craft == Craft::Sailplane {
            sink += 2.6 + 0.04 * self.v;
        }
        self.brakes = c.brakes;
        // rough air: bumps
        let bump = rough * 1.6 * ((time * 7.3).sin() * (time * 3.1 + 1.0).sin());
        self.shake = rough;
        let climb = w - sink + bump;
        self.vario = self.vario + (climb - self.vario) * (1.0 - (-dt * 3.0).exp());

        // turn: coordinated, rate from bank and speed
        let rate = G * self.bank.tan() / self.v.max(5.0);
        self.yaw = (self.yaw + rate * dt).rem_euclid(std::f64::consts::TAU);

        let wind = air.wind_at(time);
        let f = self.forward();
        let (aside, up) = self.turn_over(dt);
        self.push *= (-dt / 1.4).exp();
        let ground = f * (self.v + self.push) + wind + Vec3::new(f.z, 0.0, -f.x) * aside;
        self.ground_speed = ground.mag();
        self.distance += self.ground_speed * dt;
        let dy = (climb + up) * dt + energy_dh;
        let gamma = (dy / dt.max(1e-6)).atan2(self.v);
        self.gamma += (gamma - self.gamma) * (1.0 - (-dt * 2.5).exp());
        self.pitch = self.gamma + self.alpha();
        self.pos = Vec3::new((self.pos.x + ground.x * dt).rem_euclid(SIZE), self.pos.y + dy, (self.pos.z + ground.z * dt).rem_euclid(SIZE));

        // the ground
        let gh = t.height(self.pos.x, self.pos.z);
        if self.pos.y < gh + 0.6 {
            self.pos.y = gh + 0.6;
            if gh < WATER + 0.5 {
                self.state = State::Crashed("Down in the lake.");
                return;
            }
            let n = t.normal(self.pos.x, self.pos.z);
            let sink_now = -(climb + energy_dh / dt.max(1e-6));
            self.touchdown = sink_now.max(0.0);
            if self.craft == Craft::Wingsuit {
                self.state = State::Crashed("Too close: the mountain won.");
            } else if self.craft == Craft::Paraglider || self.craft == Craft::HangGlider {
                self.state = if sink_now > 3.0 { State::Crashed("Too hard: flare before the ground.") } else if n.y < 0.75 { State::Crashed("Down on a slope too steep to stand on.") } else { State::Landed };
            } else if self.craft == Craft::Canopy {
                self.state = if n.y < 0.8 { State::Crashed("Down on a slope too steep to stand on.") } else { State::Landed };
            } else if sink_now > 4.2 || self.v > 38.0 {
                self.state = State::Crashed("Too hard: that was not a landing.");
            } else if n.y < 0.94 {
                self.state = State::Crashed("Too steep a slope to land on.");
            } else if self.bank.abs() > 0.35 {
                self.state = State::Crashed("A wingtip caught the ground.");
            } else {
                self.state = State::Landed;
            }
        }
    }

    pub fn agl(&self, t: &Terrain) -> f64 {
        self.pos.y - t.height(self.pos.x, self.pos.z)
    }

    pub fn on_airfield(&self) -> bool {
        terrain::on_strip(self.pos.x, self.pos.z, 30.0)
    }
}

#[cfg(test)]
mod steering {
    use super::*;

    /// A stick held still is a steady turn, a light touch a gentle one, and
    /// let go the craft comes level without weaving.
    #[test]
    fn the_easy_way_does_not_weave() {
        let t = Terrain::generate();
        let air = Air::new(&t, Vec3::new(-0.42, 0.62, 0.66).normalize(), 0.0);
        for craft in [Craft::Sailplane, Craft::HangGlider, Craft::Paraglider, Craft::Wingsuit] {
            for x in [0.2, 1.0] {
                let mut g = Glider::new(craft, Vec3::new(12000.0, 9000.0, 12000.0), 0.0);
                let mut fly = |x: f64, secs: f64| -> Vec<f64> {
                    (0..(secs * 120.0) as usize)
                        .map(|i| {
                            let c = Controls { roll: x, pitch: 0.0, stick: 0.0, auto_level: true, brakes: false };
                            g.update(1.0 / 120.0, &c, &air, &t, i as f64 / 120.0);
                            g.bank
                        })
                        .collect()
                };
                let turn = fly(x, 12.0);
                let lean = x * craft.lean();
                let most = turn.iter().cloned().fold(0.0, f64::max);
                let end = turn[turn.len() - 1];
                assert!(most < lean * 1.06 + 0.01, "{craft:?} at {x}: leans to {most:.2} for {lean:.2}");
                assert!(x > 0.5 || (end - lean).abs() < 0.02, "{craft:?} at {x}: holds {end:.2} for {lean:.2}");
                let over = fly(0.0, 12.0).into_iter().fold(0.0, f64::min);
                assert!(over > -0.06 * lean - 0.005, "{craft:?} at {x}: swings {over:.3} past level");
            }
        }
    }
}
