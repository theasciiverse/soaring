//! All sound is synthesised here; the game ships no audio files.
//!
//! One endless source plays everything: the variometer (beeps in rising
//! air, quicker and higher the faster the climb; a low falling tone in
//! strong sink), the wind over the craft, the airbrakes, rough air and the
//! stall's buffet, the roll-out, and the short effects. The game sets a
//! `Live` once a frame and the source eases toward it, so nothing clicks.
//!
//! Without an audio device, with `--mute`, or built without the `sound`
//! feature, every call does nothing.
#![cfg_attr(not(feature = "sound"), allow(dead_code))]

use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};

const SR: u32 = 44_100;
const SRF: f32 = SR as f32;

/// Climb the vario starts to beep at, m/s, and the lower one it stops at,
/// so it does not stutter on the edge.
const BEEP_ON: f32 = 0.3;
const BEEP_OFF: f32 = 0.15;
/// The same for the sink tone. A normal glide stays above it.
const SINK_ON: f32 = -2.4;
const SINK_OFF: f32 = -1.9;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sfx {
    /// A ring, by how long the streak is: the chime climbs with it.
    Ring(usize),
    Bonus,
    /// Cloth and air going round in a trick.
    Whoosh,
    Missed,
    Canopy,
    Landed,
    Crashed,
    Splash,
    Click,
}

/// What is sounding now.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Live {
    /// The climb the vario reads, m/s; none when it is switched off.
    pub vario: Option<f32>,
    /// The wind's loudness, 0 to 1, and how bright it is, 0 to 1.
    pub wind: f32,
    pub bright: f32,
    pub rough: f32,
    pub brakes: bool,
    pub stalled: bool,
    /// Rolling out on the ground, 0 to 1 by speed.
    pub rolling: f32,
}

#[derive(Default)]
struct Shared {
    live: Live,
    queue: Vec<Sfx>,
}

pub struct Audio {
    // the sink must outlive the source playing on its mixer
    #[cfg(feature = "sound")]
    sink: Option<rodio::MixerDeviceSink>,
    shared: Arc<Mutex<Shared>>,
}

impl Audio {
    #[cfg(feature = "sound")]
    pub fn new(muted: bool) -> Audio {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let sink = if muted {
            None
        } else {
            match rodio::DeviceSinkBuilder::open_default_sink() {
                Ok(mut s) => {
                    s.log_on_drop(false);
                    s.mixer().add(Synth::new(shared.clone()));
                    Some(s)
                }
                Err(e) => {
                    log::warn!("no audio: {e}");
                    None
                }
            }
        };
        Audio { sink, shared }
    }

    #[cfg(not(feature = "sound"))]
    pub fn new(_muted: bool) -> Audio {
        Audio { shared: Arc::default() }
    }

    pub fn available(&self) -> bool {
        #[cfg(feature = "sound")]
        return self.sink.is_some();
        #[cfg(not(feature = "sound"))]
        false
    }

    /// This frame's sound, and the effects that start in it.
    pub fn set(&self, live: Live, sfx: Vec<Sfx>) {
        if !self.available() {
            return;
        }
        if let Ok(mut s) = self.shared.lock() {
            s.live = live;
            s.queue.extend(sfx);
        }
    }
}

/// White noise, by xorshift.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// The vario's note for a climb, Hz: an octave every 5 m/s.
fn beep_hz(climb: f32) -> f32 {
    620.0 * 2f32.powf(climb.clamp(0.0, 7.0) / 5.0)
}

/// Beeps a second for a climb.
fn beep_rate(climb: f32) -> f32 {
    (1.6 + 1.25 * climb).clamp(1.6, 8.0)
}

fn sink_hz(climb: f32) -> f32 {
    400.0 * 2f32.powf(climb.clamp(-9.0, 0.0) / 6.0)
}

/// `dur` seconds of samples from `f(t, noise)`, faded at the very end.
fn synth(dur: f32, mut f: impl FnMut(f32, f32) -> f32) -> Vec<f32> {
    let mut n = Noise(0x1234_5678);
    (0..(dur * SRF) as usize)
        .map(|i| {
            let t = i as f32 / SRF;
            f(t, n.next()) * ((dur - t) / 0.02).min(1.0) * (t / 0.002).min(1.0)
        })
        .collect()
}

/// A soft bell, `hz` with two partials, ringing down at `decay` a second.
fn bell(t: f32, hz: f32, decay: f32) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    ((TAU * hz * t).sin() * 0.7 + (TAU * hz * 2.0 * t).sin() * 0.2 + (TAU * hz * 3.01 * t).sin() * 0.1 * (-t * 12.0).exp()) * (-t * decay).exp()
}

fn render(s: Sfx) -> Vec<f32> {
    match s {
        Sfx::Ring(streak) => {
            // up a major pentatonic scale with the streak, then stay on top
            const STEPS: [f32; 11] = [0.0, 2.0, 4.0, 7.0, 9.0, 12.0, 14.0, 16.0, 19.0, 21.0, 24.0];
            let n = STEPS[streak.saturating_sub(1).min(STEPS.len() - 1)];
            let hz = 392.0 * 2f32.powf(n / 12.0);
            synth(0.7, |t, _| 0.3 * bell(t, hz, 6.0) + 0.2 * bell(t - 0.07, hz * 1.5, 6.0))
        }
        Sfx::Bonus => synth(1.0, |t, _| [523.3, 659.3, 784.0, 1046.5].iter().enumerate().map(|(i, hz)| 0.22 * bell(t - 0.08 * i as f32, *hz, 5.0)).sum()),
        Sfx::Whoosh => {
            let (mut lp, mut slow) = (0.0, 0.0);
            synth(0.6, |t, n| {
                // noise through a band that rises and falls with it
                let up = (t / 0.6 * std::f32::consts::PI).sin().max(0.0);
                lp += (n - lp) * (0.04 + 0.22 * up);
                slow += (lp - slow) * 0.03;
                (lp - slow) * up * up * 1.1
            })
        }
        Sfx::Missed => synth(0.45, |t, _| 0.25 * bell(t, 233.1, 9.0) + 0.25 * bell(t - 0.14, 185.0, 9.0)),
        Sfx::Canopy => {
            // cloth rushing out, then the crack as it fills
            let mut lp = 0.0;
            synth(1.0, |t, n| {
                lp += (n - lp) * (0.05 + 0.5 * t.min(0.45));
                let rush = lp * (t / 0.45).min(1.0) * if t > 0.45 { (-(t - 0.45) * 14.0).exp() } else { 1.0 };
                let thump = if t > 0.45 { (TAU * 75.0 * (t - 0.45)).sin() * (-(t - 0.45) * 11.0).exp() } else { 0.0 };
                0.55 * rush + 0.5 * thump
            })
        }
        Sfx::Landed => {
            let mut lp = 0.0;
            synth(0.5, |t, n| {
                lp += (n - lp) * 0.12;
                (0.5 * (TAU * 85.0 * t).sin() + 0.8 * lp) * (-t * 13.0).exp()
            })
        }
        Sfx::Crashed => {
            let mut lp = 0.0;
            synth(1.2, |t, n| {
                lp += (n - lp) * 0.3;
                (0.45 * (TAU * 55.0 * t).sin() + 0.5 * lp) * (-t * 5.0).exp()
            })
        }
        Sfx::Splash => {
            let mut lp = 0.0;
            synth(1.3, |t, n| {
                lp += (n - lp) * (0.5 * (-t * 3.0).exp() + 0.04);
                0.7 * lp * (t / 0.03).min(1.0) * (-t * 3.2).exp()
            })
        }
        Sfx::Click => synth(0.05, |t, _| 0.12 * (TAU * 880.0 * t).sin() * (-t * 60.0).exp()),
    }
}

/// The endless source.
struct Synth {
    shared: Arc<Mutex<Shared>>,
    live: Live,
    left: u32,
    noise: Noise,
    /// Effects playing: samples, and how far in.
    voices: Vec<(Vec<f32>, usize)>,
    // the vario
    beeping: bool,
    sinking: bool,
    climb: f32,
    tone: f32,
    beat: f32,
    gate: f32,
    drone: f32,
    drone_ph: f32,
    // the wind, and what else the air does, each easing to its level
    wind: f32,
    bright: f32,
    rough: f32,
    brakes: f32,
    stall: f32,
    rolling: f32,
    lp1: f32,
    lp2: f32,
    low: f32,
    rumble: f32,
    gust: f32,
    t: f32,
}

impl Synth {
    fn new(shared: Arc<Mutex<Shared>>) -> Synth {
        Synth {
            shared,
            live: Live::default(),
            left: 0,
            noise: Noise(0x9e37_79b9),
            voices: Vec::new(),
            beeping: false,
            sinking: false,
            climb: 0.0,
            tone: 0.0,
            beat: 0.0,
            gate: 0.0,
            drone: 0.0,
            drone_ph: 0.0,
            wind: 0.0,
            bright: 0.0,
            rough: 0.0,
            brakes: 0.0,
            stall: 0.0,
            rolling: 0.0,
            lp1: 0.0,
            lp2: 0.0,
            low: 0.0,
            rumble: 0.0,
            gust: 0.0,
            t: 0.0,
        }
    }

    /// Read what the game wants, never waiting for it.
    fn refresh(&mut self) {
        let mut starting = Vec::new();
        if let Ok(mut s) = self.shared.try_lock() {
            self.live = s.live;
            starting = std::mem::take(&mut s.queue);
        }
        for s in starting {
            self.voices.push((render(s), 0));
        }
        if let Some(v) = self.live.vario {
            let was = self.beeping;
            self.beeping = if was { v > BEEP_OFF } else { v > BEEP_ON };
            if self.beeping && !was {
                // a climb starts with a beep, not a gap
                self.beat = 0.0;
                self.climb = v;
            }
            self.sinking = if self.sinking { v < SINK_OFF } else { v < SINK_ON };
        } else {
            self.beeping = false;
            self.sinking = false;
        }
    }

    fn vario(&mut self) -> f32 {
        let v = self.live.vario.unwrap_or(self.climb);
        self.climb += (v - self.climb) * (8.0 / SRF);
        self.beat = (self.beat + beep_rate(self.climb) / SRF).fract();
        let open = if self.beeping && self.beat < 0.5 { 1.0 } else { 0.0 };
        self.gate += (open - self.gate) * (1.0 / (0.004 * SRF));
        self.tone = (self.tone + beep_hz(self.climb) / SRF).fract();
        let on = if self.sinking { 1.0 } else { 0.0 };
        self.drone += (on - self.drone) * (1.0 / (0.08 * SRF));
        self.drone_ph = (self.drone_ph + sink_hz(self.climb) / SRF).fract();
        // a little second and third harmonic, so small speakers carry it
        let beep = (TAU * self.tone).sin() + 0.25 * (2.0 * TAU * self.tone).sin();
        let drone = (TAU * self.drone_ph).sin() + 0.4 * (2.0 * TAU * self.drone_ph).sin() + 0.2 * (3.0 * TAU * self.drone_ph).sin();
        0.16 * self.gate * beep + 0.09 * self.drone * drone
    }

    fn air(&mut self) -> f32 {
        let l = self.live;
        let k = 5.0 / SRF;
        self.wind += (l.wind - self.wind) * k;
        self.bright += (l.bright - self.bright) * k;
        self.rough += (l.rough.min(1.0) - self.rough) * k;
        self.brakes += (l.brakes as u8 as f32 - self.brakes) * k;
        self.stall += (l.stalled as u8 as f32 - self.stall) * k;
        self.rolling += (l.rolling - self.rolling) * k;
        self.t = (self.t + 1.0 / SRF) % 1000.0;
        let n = self.noise.next();
        // slow wander, so the wind breathes, more in rough air
        self.gust += (self.noise.next() - self.gust) * 0.00015;
        let breathe = (1.0 + self.gust * (12.0 + 30.0 * self.rough)).clamp(0.4, 1.8);
        // two low-passes: a rush whose edge rises with the speed
        let hz = 260.0 + 2600.0 * self.bright.clamp(0.0, 1.2) + 500.0 * self.brakes;
        let a = 1.0 - (-TAU * hz / SRF).exp();
        self.lp1 += (n - self.lp1) * a;
        self.lp2 += (self.lp1 - self.lp2) * a;
        // take the boom out of the bottom
        self.low += (self.lp2 - self.low) * (TAU * 90.0 / SRF);
        // quiet when the edge is low, as less of the noise is left: even it out
        let rush = (self.lp2 - self.low) * (0.9 / a.sqrt()).min(5.0);
        self.rumble += (n - self.rumble) * (TAU * 110.0 / SRF);
        let buffet = 0.5 + 0.5 * (TAU * 11.0 * self.t).sin();
        let low = self.rumble * 5.0;
        0.32 * rush * self.wind * breathe * (1.0 + 0.6 * self.brakes) + low * (0.10 * self.brakes + 0.28 * self.stall * buffet + 0.25 * self.rolling)
    }

    fn sample(&mut self) -> f32 {
        if self.left == 0 {
            self.refresh();
            self.left = 256;
        }
        self.left -= 1;
        let mut x = self.vario() + self.air();
        for (v, i) in &mut self.voices {
            x += v.get(*i).copied().unwrap_or(0.0);
            *i += 1;
        }
        self.voices.retain(|(v, i)| *i < v.len());
        // a soft ceiling, for when it all happens at once
        x.tanh() * 0.9
    }
}

impl Iterator for Synth {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        Some(self.sample())
    }
}

#[cfg(feature = "sound")]
impl rodio::Source for Synth {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        std::num::NonZero::new(1).unwrap()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        std::num::NonZero::new(SR).unwrap()
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(live: Live, secs: f32) -> Vec<f32> {
        let shared = Arc::new(Mutex::new(Shared { live, queue: Vec::new() }));
        Synth::new(shared).take((secs * SRF) as usize).collect()
    }

    fn vario(v: f32) -> Vec<f32> {
        play(Live { vario: Some(v), ..Live::default() }, 4.0)
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    /// Beeps in the stretch: times the loudness, by the hundredth of a
    /// second, rises out of silence.
    fn beeps(x: &[f32]) -> usize {
        let loud: Vec<bool> = x.chunks(441).map(|c| rms(c) > 0.04).collect();
        loud.windows(2).filter(|w| !w[0] && w[1]).count() + loud[0] as usize
    }

    /// The note of the first beep, by its zero crossings.
    fn note(x: &[f32]) -> f32 {
        let s = &x[1000..4000];
        s.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32 * SRF / s.len() as f32
    }

    #[test]
    fn the_vario_beeps_faster_and_higher_in_a_stronger_climb() {
        let (weak, strong) = (vario(0.5), vario(4.0));
        assert!(beeps(&strong) > beeps(&weak) * 2, "beeps {} and {}", beeps(&weak), beeps(&strong));
        assert!(note(&strong) > note(&weak) * 1.4, "notes {} and {}", note(&weak), note(&strong));
    }

    #[test]
    fn a_glide_is_silent_and_strong_sink_is_a_steady_low_tone() {
        assert!(rms(&vario(-0.8)) < 1e-4, "a normal glide sounds");
        let x = vario(-4.0);
        let tail = &x[SR as usize..];
        assert!(rms(tail) > 0.03, "no sink tone");
        assert!(tail.chunks(4410).all(|c| rms(c) > 0.03), "the sink tone is broken up");
        assert!(rms(&play(Live::default(), 1.0)) < 1e-4, "sounds with the vario off");
    }

    #[test]
    fn more_speed_is_more_wind() {
        let w = |s: f32| rms(&play(Live { wind: s, bright: s, ..Live::default() }, 3.0)[SR as usize..]);
        let (slow, fast) = (w(0.15), w(1.0));
        assert!(slow > 0.002 && fast > slow * 3.0, "wind {slow} and {fast}");
        assert!(fast < 0.35, "the wind drowns everything: {fast}");
    }

    #[test]
    fn effects_sound_and_stay_in_range() {
        for s in [Sfx::Ring(1), Sfx::Ring(40), Sfx::Bonus, Sfx::Whoosh, Sfx::Missed, Sfx::Canopy, Sfx::Landed, Sfx::Crashed, Sfx::Splash, Sfx::Click] {
            let v = render(s);
            let peak = v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.03 && peak <= 1.0, "{s:?} peak {peak}");
            assert!(v[v.len() - 1].abs() < 0.01, "{s:?} ends in a click");
        }
    }

    /// `WAV=file.wav cargo test --release wav` writes a tour of the sounds,
    /// for listening to.
    #[test]
    fn wav() {
        let Ok(path) = std::env::var("WAV") else { return };
        let shared = Arc::new(Mutex::new(Shared::default()));
        let mut syn = Synth::new(shared.clone());
        let mut out: Vec<f32> = Vec::new();
        for i in 0..240 {
            let t = i as f32 * 0.1;
            let v = if t < 12.0 { t * 0.5 - 1.0 } else { 5.0 - (t - 12.0) };
            let mut s = shared.lock().unwrap();
            s.live = Live { vario: Some(v), wind: 0.15 + t / 40.0, bright: t / 24.0, ..Live::default() };
            if i % 30 == 0 {
                s.queue.push(Sfx::Ring(i / 30 + 1));
            }
            drop(s);
            out.extend(syn.by_ref().take(SR as usize / 10));
        }
        let mut b = Vec::new();
        let n = out.len() as u32 * 2;
        b.extend(b"RIFF");
        b.extend((36 + n).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend([1, 0, 1, 0]);
        b.extend(SR.to_le_bytes());
        b.extend((SR * 2).to_le_bytes());
        b.extend([2, 0, 16, 0]);
        b.extend(b"data");
        b.extend(n.to_le_bytes());
        for x in out {
            b.extend(((x * 32767.0) as i16).to_le_bytes());
        }
        std::fs::write(path, b).unwrap();
    }
}
