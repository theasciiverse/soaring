//! Game pads, through gilrs (as in Sleighride): buttons by their place on
//! the pad, from SDL's mapping database, so every maker's pad reads the
//! same. Pads missing from the database are left alone unless
//! `SOARING_ANY_PAD=1`. Built without the `gamepad` feature there are no
//! pads, only keys.

#[cfg(feature = "gamepad")]
use log::info;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(not(feature = "gamepad"), allow(dead_code))]
pub enum Button {
    /// The bottom face button (A on Xbox pads, cross on PlayStation).
    South,
    /// The right face button (B, circle).
    East,
    /// The top face button (Y, triangle).
    North,
    /// The left face button (X, square).
    West,
    /// Shoulder buttons and triggers.
    Shoulder,
    /// The same, each by itself: the bumpers above, the triggers below.
    BumperL,
    BumperR,
    TriggerL,
    TriggerR,
    Select,
    Start,
    Up,
    Down,
    Left,
    Right,
}

/// What the pads say now: the stick (and d-pad) in -1..1, x to the right
/// and y down, the buttons held, and the presses since the last poll.
#[derive(Default)]
pub struct PadState {
    pub x: f64,
    pub y: f64,
    pub held: Vec<Button>,
    pub pressed: Vec<Button>,
}

impl PadState {
    pub fn holds(&self, b: Button) -> bool {
        self.held.contains(&b)
    }
}

/// A stick value: nothing in the dead zone, then gentle over the first
/// half of the travel so small corrections stay small, full at the edge
/// (Sleighride's curve).
#[cfg(feature = "gamepad")]
fn dead(v: f64) -> f64 {
    const D: f64 = 0.15;
    let x = ((v.abs() - D) / (1.0 - D)).clamp(0.0, 1.0);
    x.powf(1.6) * v.signum()
}

#[cfg(feature = "gamepad")]
fn usable(p: &gilrs::Gamepad) -> bool {
    p.mapping_source() == gilrs::MappingSource::SdlMappings || std::env::var("SOARING_ANY_PAD").is_ok_and(|v| v == "1")
}

pub struct Pads {
    #[cfg(feature = "gamepad")]
    gilrs: Option<gilrs::Gilrs>,
    prev: Vec<Button>,
}

impl Pads {
    pub fn new() -> Pads {
        #[cfg(feature = "gamepad")]
        {
            let gilrs = match gilrs::Gilrs::new() {
                Ok(g) => {
                    let all: Vec<_> = g.gamepads().map(|(_, p)| (p.name().to_string(), usable(&p))).collect();
                    info!("gamepads (name, used): {all:?}");
                    Some(g)
                }
                Err(e) => {
                    log::warn!("gamepad support unavailable: {e}");
                    None
                }
            };
            Pads { gilrs, prev: Vec::new() }
        }
        #[cfg(not(feature = "gamepad"))]
        Pads { prev: Vec::new() }
    }

    pub fn connected(&self) -> bool {
        #[cfg(feature = "gamepad")]
        return self.gilrs.as_ref().is_some_and(|g| g.gamepads().any(|(_, p)| usable(&p)));
        #[cfg(not(feature = "gamepad"))]
        false
    }

    /// Once a frame: drain the events, then read the pads' state.
    pub fn poll(&mut self) -> PadState {
        let mut st = PadState::default();
        #[cfg(feature = "gamepad")]
        if let Some(g) = self.gilrs.as_mut() {
            use gilrs::{Axis, Button as B, EventType};
            while let Some(ev) = g.next_event() {
                match ev.event {
                    EventType::Connected => info!("gamepad connected: {:?}", g.gamepad(ev.id).name()),
                    EventType::Disconnected => info!("gamepad disconnected"),
                    _ => {}
                }
            }
            for (_, pad) in g.gamepads().filter(|(_, p)| usable(p)) {
                st.x += dead(pad.value(Axis::LeftStickX) as f64);
                // gilrs has y up
                st.y -= dead(pad.value(Axis::LeftStickY) as f64);
                // a d-pad some mappings give as axes rather than buttons
                for (axis, neg, pos) in [(Axis::DPadX, Button::Left, Button::Right), (Axis::DPadY, Button::Down, Button::Up)] {
                    let v = pad.value(axis);
                    if v < -0.5 {
                        st.held.push(neg);
                    } else if v > 0.5 {
                        st.held.push(pos);
                    }
                }
                for (b, ours) in [
                    (B::South, Button::South),
                    (B::East, Button::East),
                    (B::North, Button::North),
                    (B::West, Button::West),
                    (B::LeftTrigger, Button::Shoulder),
                    (B::RightTrigger, Button::Shoulder),
                    (B::LeftTrigger2, Button::Shoulder),
                    (B::RightTrigger2, Button::Shoulder),
                    (B::Select, Button::Select),
                    (B::Start, Button::Start),
                    (B::DPadUp, Button::Up),
                    (B::DPadDown, Button::Down),
                    (B::DPadLeft, Button::Left),
                    (B::DPadRight, Button::Right),
                ] {
                    if pad.is_pressed(b) {
                        st.held.push(ours);
                    }
                }
                for (b, ours) in [(B::LeftTrigger, Button::BumperL), (B::RightTrigger, Button::BumperR), (B::LeftTrigger2, Button::TriggerL), (B::RightTrigger2, Button::TriggerR)] {
                    if pad.is_pressed(b) {
                        st.held.push(ours);
                    }
                }
            }
        }
        finish(&mut st, &mut self.prev);
        st
    }
}

/// Fold the d-pad into the stick, and find this poll's new presses.
fn finish(st: &mut PadState, prev: &mut Vec<Button>) {
    for (b, dx, dy) in [(Button::Left, -1.0, 0.0), (Button::Right, 1.0, 0.0), (Button::Up, 0.0, -1.0), (Button::Down, 0.0, 1.0)] {
        if st.holds(b) {
            st.x += dx;
            st.y += dy;
        }
    }
    st.x = st.x.clamp(-1.0, 1.0);
    st.y = st.y.clamp(-1.0, 1.0);
    st.held.sort_by_key(|b| *b as u8);
    st.held.dedup();
    st.pressed = st.held.iter().copied().filter(|b| !prev.contains(b)).collect();
    if !st.pressed.is_empty() {
        log::debug!("pad pressed {:?}", st.pressed);
    }
    *prev = st.held.clone();
}
