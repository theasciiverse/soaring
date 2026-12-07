//! The glider. Arcade controls over honest physics: the sink rate comes
//! from a sailplane's polar (minimum sink 0.55 m/s at 76 km/h, best glide
//! about 1:43 at 108 km/h), banking costs height, speed and height trade
//! through total energy, and too slow for the bank stalls it.

use crate::air::Air;
use crate::math::Vec3;
use crate::terrain::{self, Terrain, SIZE, WATER};

pub const G: f64 = 9.81;
/// Polar: sink = A v^3 + B n^2 / v (parasitic and induced drag), with the
/// minimum sink 0.55 m/s at 21 m/s.
const A: f64 = 1.4847e-5;
const B: f64 = 8.662;
/// Stall speed level, m/s.
const V_STALL: f64 = 17.5;
const V_MAX: f64 = 70.0;
/// Speed the glider is trimmed to at the start.
pub const V_TRIM: f64 = 24.0;
const MAX_BANK: f64 = 60.0 * std::f64::consts::PI / 180.0;
const ROLL_RATE: f64 = 50.0 * std::f64::consts::PI / 180.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Flying,
    Landed,
    Crashed(&'static str),
}

pub struct Controls {
    /// -1 roll left, +1 roll right.
    pub roll: f64,
    /// +1 nose down (faster), -1 nose up (slower).
    pub pitch: f64,
    /// Roll back to level when the roll key is let go.
    pub auto_level: bool,
    /// Airbrakes out: much more sink, for losing height and landing.
    pub brakes: bool,
}

pub struct Glider {
    pub pos: Vec3,
    /// Heading, radians, 0 north (+z), growing to the east.
    pub yaw: f64,
    pub bank: f64,
    /// Airspeed, m/s.
    pub v: f64,
    target_v: f64,
    /// Climb rate of the air plus the glider's own sink: what a total
    /// energy variometer shows.
    pub vario: f64,
    /// Flight path angle (for the view), radians.
    pub gamma: f64,
    pub stalled: bool,
    pub state: State,
    /// Ground track speed, m/s.
    pub ground_speed: f64,
    /// Metres flown over the ground.
    pub distance: f64,
    /// A small shake from rough air, for the view.
    pub shake: f64,
    pub brakes: bool,
}

impl Glider {
    pub fn new(pos: Vec3, yaw: f64) -> Glider {
        Glider { pos, yaw, bank: 0.0, v: V_TRIM, target_v: V_TRIM, vario: 0.0, gamma: 0.0, stalled: false, state: State::Flying, ground_speed: V_TRIM, distance: 0.0, shake: 0.0, brakes: false }
    }

    pub fn forward(&self) -> Vec3 {
        Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos())
    }

    pub fn sink(v: f64, bank: f64) -> f64 {
        let n = 1.0 / bank.cos().max(0.2);
        A * v * v * v + B * n * n / v
    }

    pub fn stall_speed(bank: f64) -> f64 {
        V_STALL * (1.0 / bank.cos().max(0.2)).sqrt()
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

        // roll
        if c.roll != 0.0 {
            self.bank = (self.bank + c.roll * ROLL_RATE * dt).clamp(-MAX_BANK, MAX_BANK);
        } else if c.auto_level {
            self.bank *= (-dt * 1.4).exp();
        }

        // pitch sets the speed to fly; speed and height trade on the way
        if c.pitch != 0.0 {
            self.target_v = (self.target_v + c.pitch * 14.0 * dt).clamp(V_STALL * 0.85, V_MAX);
        }
        let stall = Self::stall_speed(self.bank);
        self.stalled = self.v < stall;
        if self.stalled {
            // the nose drops and the wing unloads: speed comes back
            self.target_v = self.target_v.max(stall * 1.25);
            self.bank *= (-dt * 0.8).exp();
        }
        let dv = (self.target_v - self.v).clamp(-4.0 * dt, 4.0 * dt);
        let v0 = self.v;
        self.v += dv;
        let energy_dh = -(v0 + 0.5 * dv) * dv / G;

        let (w, rough) = air.lift(t, self.pos, time);
        let mut sink = Self::sink(self.v, self.bank);
        if self.stalled {
            sink += 3.5;
        }
        if c.brakes {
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
        let ground = f * self.v + wind;
        self.ground_speed = ground.mag();
        self.distance += self.ground_speed * dt;
        let dy = climb * dt + energy_dh;
        self.gamma = (dy / dt.max(1e-6)).atan2(self.v);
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
            if sink_now > 4.2 || self.v > 38.0 {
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
