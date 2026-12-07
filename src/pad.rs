//! Game pads and joysticks, by the buttons' places on the pad rather than
//! their letters, which differ from maker to maker.
//!
//! Linux reads the joystick devices (/dev/input/js*) itself: they are
//! readable without joining the input group, unlike the event devices, and
//! need no udev, so the static build keeps working. Windows and macOS go
//! through gilrs.

use log::info;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

/// A stick value with a dead zone, rescaled so the edge of it is 0.
fn dead(v: f64) -> f64 {
    const D: f64 = 0.18;
    if v.abs() < D {
        0.0
    } else {
        (v - D * v.signum()) / (1.0 - D)
    }
}

pub use imp::Pads;

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use std::fs::File;
    use std::io::Read;
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    use std::time::{Duration, Instant};

    const ABS_X: u8 = 0x00;
    const ABS_Y: u8 = 0x01;
    const ABS_HAT0X: u8 = 0x10;
    const ABS_HAT0Y: u8 = 0x11;
    const BTN_TRIGGER: u16 = 0x120;
    const BTN_SOUTH: u16 = 0x130;

    fn ior(nr: u64, size: u64) -> u64 {
        (2 << 30) | (size << 16) | ((b'j' as u64) << 8) | nr
    }

    struct Dev {
        path: String,
        file: File,
        axmap: [u8; 64],
        btnmap: [u16; 512],
        axes: Vec<i16>,
        /// Axes that rest at one end: analog triggers, not sticks.
        trigger: Vec<bool>,
        buttons: Vec<bool>,
        /// The Xbox One S over Bluetooth (and pads that pass for one, as
        /// 8BitDo's do) through hid-generic: its buttons arrive as plain
        /// numbers, in the order A B X Y LB RB View Menu, the stick clicks.
        xbox_bt: bool,
    }

    pub struct Pads {
        devs: Vec<Dev>,
        last_scan: Instant,
        prev: Vec<Button>,
    }

    /// Bits of a sysfs capability mask: hex words, the highest first.
    fn bit(mask: &str, n: usize) -> bool {
        let words: Vec<&str> = mask.split_whitespace().rev().collect();
        words.get(n / 64).and_then(|w| u64::from_str_radix(w, 16).ok()).is_some_and(|w| w >> (n % 64) & 1 == 1)
    }

    /// A game pad or a joystick: a stick and pad or trigger buttons, and
    /// not one of the tablets and 3D mice that also make a js device
    /// (they report ABS_MISC).
    fn is_pad(js: &str) -> bool {
        let base = format!("/sys/class/input/{js}/device/capabilities");
        let (Ok(key), Ok(abs)) = (std::fs::read_to_string(format!("{base}/key")), std::fs::read_to_string(format!("{base}/abs"))) else {
            return false;
        };
        bit(&abs, 0) && bit(&abs, 1) && !bit(&abs, 0x28) && (bit(&key, BTN_SOUTH as usize) || bit(&key, BTN_TRIGGER as usize))
    }

    fn open(path: &str) -> Option<Dev> {
        let file = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path).ok()?;
        let fd = file.as_raw_fd();
        let mut axes: u8 = 0;
        let mut buttons: u8 = 0;
        let mut axmap = [0u8; 64];
        let mut btnmap = [0u16; 512];
        let mut name = [0u8; 128];
        // SAFETY: each ioctl writes at most the size encoded in its request
        // into a buffer of that size.
        unsafe {
            libc::ioctl(fd, ior(0x11, 1) as _, &mut axes);
            libc::ioctl(fd, ior(0x12, 1) as _, &mut buttons);
            libc::ioctl(fd, ior(0x32, 64) as _, axmap.as_mut_ptr());
            libc::ioctl(fd, ior(0x34, 1024) as _, btnmap.as_mut_ptr());
            libc::ioctl(fd, ior(0x13, 128) as _, name.as_mut_ptr());
        }
        let name = String::from_utf8_lossy(&name[..name.iter().position(|&b| b == 0).unwrap_or(0)]).to_string();
        let js = path.trim_start_matches("/dev/input/");
        let id = |f: &str| std::fs::read_to_string(format!("/sys/class/input/{js}/device/id/{f}")).unwrap_or_default().trim().to_string();
        let xbox_bt = id("vendor") == "045e" && id("product") == "02e0" && btnmap[..buttons as usize].iter().all(|&c| (0x130..0x13a).contains(&c));
        info!("pad {path}: {name:?}, {axes} axes, {buttons} buttons, {}:{}{}", id("vendor"), id("product"), if xbox_bt { ", buttons by number" } else { "" });
        Some(Dev { path: path.to_string(), file, axmap, btnmap, axes: vec![0; axes as usize], trigger: vec![false; axes as usize], buttons: vec![false; buttons as usize], xbox_bt })
    }

    impl Pads {
        pub fn new() -> Pads {
            let mut p = Pads { devs: Vec::new(), last_scan: Instant::now(), prev: Vec::new() };
            p.scan();
            p
        }

        pub fn connected(&self) -> bool {
            !self.devs.is_empty()
        }

        fn scan(&mut self) {
            self.last_scan = Instant::now();
            let Ok(dir) = std::fs::read_dir("/dev/input") else { return };
            let mut names: Vec<String> = dir.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.starts_with("js")).collect();
            names.sort();
            for js in names {
                let path = format!("/dev/input/{js}");
                if self.devs.iter().any(|d| d.path == path) || !is_pad(&js) {
                    continue;
                }
                if let Some(d) = open(&path) {
                    self.devs.push(d);
                }
            }
        }

        pub fn poll(&mut self) -> PadState {
            // pads plugged in later
            if self.last_scan.elapsed() > Duration::from_secs(2) {
                self.scan();
            }
            let mut st = PadState::default();
            let mut gone = Vec::new();
            for (i, d) in self.devs.iter_mut().enumerate() {
                let mut ev = [0u8; 8];
                loop {
                    match d.file.read(&mut ev) {
                        Ok(8) => {
                            let value = i16::from_le_bytes([ev[4], ev[5]]);
                            let n = ev[7] as usize;
                            // the opening state: an axis at its end is a trigger
                            if ev[6] == 0x82 && n < d.trigger.len() {
                                d.trigger[n] = value < -30000;
                            }
                            match ev[6] & 0x7f {
                                1 if n < d.buttons.len() => d.buttons[n] = value != 0,
                                2 if n < d.axes.len() => d.axes[n] = value,
                                _ => {}
                            }
                        }
                        Ok(_) => break,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                        Err(_) => {
                            gone.push(i);
                            break;
                        }
                    }
                }
                for (n, &v) in d.axes.iter().enumerate() {
                    let v = v as f64 / 32767.0;
                    if d.trigger[n] {
                        if v > 0.0 {
                            st.held.push(Button::Shoulder);
                        }
                        continue;
                    }
                    match d.axmap[n] {
                        ABS_X => st.x += dead(v),
                        ABS_Y => st.y += dead(v),
                        ABS_HAT0X => {
                            if v < -0.5 {
                                st.held.push(Button::Left);
                            } else if v > 0.5 {
                                st.held.push(Button::Right);
                            }
                        }
                        ABS_HAT0Y => {
                            if v < -0.5 {
                                st.held.push(Button::Up);
                            } else if v > 0.5 {
                                st.held.push(Button::Down);
                            }
                        }
                        _ => {}
                    }
                }
                for (n, &on) in d.buttons.iter().enumerate() {
                    if !on {
                        continue;
                    }
                    if d.xbox_bt {
                        let b = [Button::South, Button::East, Button::West, Button::North, Button::Shoulder, Button::Shoulder, Button::Select, Button::Start];
                        if let Some(&b) = b.get(n) {
                            st.held.push(b);
                        }
                        continue;
                    }
                    let b = match d.btnmap[n] {
                        // the kernel's names: BTN_NORTH is 0x133, BTN_WEST 0x134
                        0x130 => Button::South,
                        0x131 => Button::East,
                        0x133 => Button::North,
                        0x134 => Button::West,
                        0x136..=0x139 => Button::Shoulder,
                        0x13a => Button::Select,
                        0x13b => Button::Start,
                        0x220 => Button::Up,
                        0x221 => Button::Down,
                        0x222 => Button::Left,
                        0x223 => Button::Right,
                        // a joystick: trigger and thumb buttons
                        0x120 => Button::South,
                        0x121 => Button::East,
                        0x122 => Button::West,
                        0x123 => Button::North,
                        0x124..=0x12b => Button::Shoulder,
                        _ => continue,
                    };
                    st.held.push(b);
                }
            }
            for i in gone.into_iter().rev() {
                info!("pad {} gone", self.devs[i].path);
                self.devs.remove(i);
            }
            finish(&mut st, &mut self.prev);
            st
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use super::*;
    use gilrs::{Axis, Button as B, Gilrs};

    pub struct Pads {
        gilrs: Option<Gilrs>,
        prev: Vec<Button>,
    }

    impl Pads {
        pub fn new() -> Pads {
            let gilrs = Gilrs::new().map_err(|e| info!("no pads: {e}")).ok();
            Pads { gilrs, prev: Vec::new() }
        }

        pub fn connected(&self) -> bool {
            self.gilrs.as_ref().is_some_and(|g| g.gamepads().next().is_some())
        }

        pub fn poll(&mut self) -> PadState {
            let mut st = PadState::default();
            if let Some(g) = self.gilrs.as_mut() {
                while g.next_event().is_some() {}
                for (_, pad) in g.gamepads() {
                    st.x += dead(pad.value(Axis::LeftStickX) as f64);
                    // gilrs has y up
                    st.y -= dead(pad.value(Axis::LeftStickY) as f64);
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
                }
            }
            finish(&mut st, &mut self.prev);
            st
        }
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
        info!("pad pressed {:?}", st.pressed);
    }
    *prev = st.held.clone();
}
