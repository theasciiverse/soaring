//! The clubhouse: the meeting point between flights. A room with its doors
//! open on the deck and the real valley beyond, the members in it, the
//! challenge board on the wall, the logbook on the table, and a kea on the
//! rail. The land outside is the landscape itself; this is what stands in
//! front of it, in the club's space (`field`).

use crate::board;
use crate::camera::Camera;
use crate::field::{self, Field};
use crate::glider::Craft;
use crate::math::Vec3;
use crate::mesh::{v3, Mat, Mesh, Ring, Shadow, Spot};
use crate::people::{kea, person, Hair, Look, Pose};
use crate::render::Rgb;
use crate::lines::Line;
use crate::score::{Flight, thousands, Progress};
use crate::terrain::{draw_noise, smooth};

/// What there is to turn to, from the left of the room to the right.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Board,
    Hazel,
    Kea,
    Kit,
    Door,
    Logbook,
    Ines,
    Arlo,
}

pub const PLACES: [Place; 8] = [Place::Board, Place::Hazel, Place::Kea, Place::Kit, Place::Door, Place::Logbook, Place::Ines, Place::Arlo];

/// The club's best scores, and whose they are.
pub fn club_best(f: impl Into<Flight>) -> (&'static str, i64) {
    let f = f.into();
    match f.craft {
        Craft::Sailplane => ("Ines", 14500),
        Craft::HangGlider => ("Arlo", 10800),
        Craft::Paraglider => ("Hazel", 16200),
        _ if f.line == Line::Needles => ("Kit", 8500),
        _ if f.line == Line::Steps => ("Kit", 10800),
        Craft::Wingsuit | Craft::Canopy => ("Kit", 3900),
    }
}

impl Place {
    pub fn name(self) -> &'static str {
        match self {
            Place::Board => "The challenge board",
            Place::Hazel => "Hazel",
            Place::Kea => "The kea",
            Place::Kit => "Kit",
            Place::Door => "The field",
            Place::Logbook => "The logbook",
            Place::Ines => "Ines",
            Place::Arlo => "Arlo",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Place::Board => "silver, gold and diamond to fly for",
            Place::Hazel => "chief instructor",
            Place::Kea => "honorary member",
            Place::Kit => "jumps off things",
            Place::Door => "choose a glider and go flying",
            Place::Logbook => "your flights, and the club's best",
            Place::Ines => "races sailplanes",
            Place::Arlo => "tows, mends and flies hang gliders",
        }
    }

    pub fn act(self) -> &'static str {
        match self {
            Place::Board => "read it",
            Place::Door => "go flying",
            Place::Logbook => "open it",
            Place::Kea => "say hello",
            _ => "talk",
        }
    }

    pub fn talks(self) -> bool {
        matches!(self, Place::Hazel | Place::Kea | Place::Kit | Place::Ines | Place::Arlo)
    }

    /// Where the thing itself is, for the marker over it.
    pub fn mark(self) -> Vec3 {
        match self {
            Place::Board => v3(-2.95, 2.32, 3.1),
            Place::Hazel => v3(-1.05, 1.86, 2.2),
            Place::Kea => v3(-0.75, 1.42, 5.35),
            Place::Kit => v3(0.62, 1.52, 1.25),
            Place::Door => v3(0.45, 2.02, 5.4),
            Place::Logbook => v3(1.80, 1.02, 1.15),
            Place::Ines => v3(3.12, 1.50, 1.55),
            Place::Arlo => v3(2.45, 1.92, 4.95),
        }
    }

    /// The eye, what it looks at and its field of view, close to.
    fn view(self) -> (Vec3, Vec3, f64) {
        match self {
            Place::Board => (v3(-2.7, 1.55, 0.7), v3(-2.9, 1.52, 3.2), 50.0),
            Place::Hazel => (v3(-0.45, 1.50, 0.75), v3(-0.80, 1.36, 2.2), 42.0),
            Place::Kea => (v3(-0.30, 1.30, 4.1), v3(-0.62, 1.16, 5.35), 42.0),
            Place::Kit => (v3(1.75, 1.32, 0.0), v3(0.80, 1.05, 1.25), 42.0),
            Place::Door => (v3(0.40, 1.62, 2.6), v3(0.10, 2.05, 8.0), 60.0),
            Place::Logbook => (v3(1.75, 1.75, 0.15), v3(1.85, 0.75, 1.35), 48.0),
            Place::Ines => (v3(1.95, 1.34, 0.25), v3(2.92, 1.06, 1.55), 42.0),
            Place::Arlo => (v3(1.80, 1.42, 3.0), v3(2.30, 1.36, 4.95), 44.0),
        }
    }
}

const WIDE: (Vec3, Vec3, f64) = (v3(0.10, 1.48, -2.85), v3(0.08, 1.66, 3.0), 53.0);

/// What a place says, a page at a time. The first page knows how the
/// player is getting on.
pub fn lines(at: Place, p: &Progress) -> Vec<String> {
    let flights: i64 = Flight::ALL.iter().map(|&f| p.flights(f)).sum();
    let done = board::count(p);
    let rival = |craft: Craft| {
        let (_, club) = club_best(craft);
        match p.best(craft) {
            None => None,
            Some(b) if b > club => Some((true, b)),
            Some(b) => Some((false, b)),
        }
    };
    let mut v: Vec<String> = Vec::new();
    match at {
        Place::Hazel => {
            v.push(match flights {
                0 => "There you are. Kettle's on, but the air's better. Arlo has the red one rigged: step out to the field and have a fly.".into(),
                1..=4 => "Back in one piece! Now do it again. Nobody ever learnt to fly from my talking about it.".into(),
                _ if done >= 16 => "I have run out of things to teach you. Don't tell the others. Go and find something I haven't done.".into(),
                _ => format!("{flights} flights in the book. You are starting to look at the sky before you look at the glider. Good."),
            });
            v.push("Look for the cumulus. Each one sits on top of rising air, so fly under its flat grey base and wait for the vario to sing.".into());
            v.push("Found a thermal? Turn at once, and tightly. Everyone's first mistake is flying straight out the other side.".into());
            v.push("The wind comes down the valley from the east and has to climb the big range. Fly along that face and it carries you.".into());
            v.push("Never cross behind a ridge low down. What goes up the front comes down the back, twice as cross.".into());
            v.push("Landing: line up early, keep the wings level, and mind your speed. The brakes are for height, not for nerves.".into());
        }
        Place::Kit => {
            v.push(match rival(Craft::Wingsuit) {
                None => "Have you jumped the gorge yet? You step off the summit and the walls come up past you. It's the best minute there is.".into(),
                Some((false, b)) => format!("{} down the gorge! Mine's {}. Fly closer to the rock. No, closer than that.", thousands(b), thousands(club_best(Craft::Wingsuit).1)),
                Some((true, b)) => format!("{}? You beat my line! I'm not sulking, I'm planning.", thousands(b)),
            });
            v.push(match (p.best(Line::Needles), p.best(Line::Steps)) {
                (None, None) => "Got bored of flying straight? Two new jumps on the far side of the range: the Needles and the Steps. Bring your stomach.".into(),
                (Some(_), None) => "You've done the Needles. Now the Steps: six cliffs, one after another, and you turn over at every edge.".into(),
                (None, Some(_)) => "You've done the Steps. Now the Needles: in and out of the spires, and under the arches if you can stand it.".into(),
                _ => "The Needles for rhythm, the Steps for nerve. I can't pick either. Ask me again after lunch.".into(),
            });
            v.push("Rolls: z and c, or the bumpers. Flips: f and e, or the triggers. Back flips pop you up, front flips throw you down, rolls slip you sideways.".into());
            v.push("Violet ring, roll. Green ring, flip. Do it going through and you come out faster. And mix them up: nobody claps for the same trick twice.".into());
            v.push("Dive first. A wingsuit is a brick until it's going fast, and then it's a very good brick.".into());
            v.push("Points pour in when the rock is near. Inside sixty metres it starts to count, and it counts more the closer you are.".into());
            v.push("Pull while there's still some sky under you. The canopy needs a flat place to come down, and the gorge hasn't got one.".into());
        }
        Place::Ines => {
            v.push(match rival(Craft::Sailplane) {
                None => format!("The sailplane course. {} is the number in the book, and the name beside it is mine.", thousands(club_best(Craft::Sailplane).1)),
                Some((false, b)) => format!("{}. Respectable. {} is still better, and I had a headwind.", thousands(b), thousands(club_best(Craft::Sailplane).1)),
                Some((true, b)) => format!("{}. I saw. Enjoy it. I am going up again on Saturday.", thousands(b)),
            });
            v.push("Speed is only height you haven't spent yet. Push the nose down in the sink, ease it back in the lift.".into());
            v.push("Don't stop for every bump of lift. Take the strong ones to the top and fly past the rest.".into());
            v.push("Keep the rings in a row. From the sixteenth on, every one is worth four, and one miss sends you back to the start.".into());
            v.push("Turn your ghost on and race it. It's the only pilot here who never makes excuses.".into());
        }
        Place::Arlo => {
            v.push(match rival(Craft::HangGlider) {
                None => "If you want to know what flying is, hang under a wing and feel it lean. The hang glider's on the rack.".into(),
                Some((false, b)) => format!("{} in the hang glider, not bad. {} is on the board with my name on it, if you want something to do.", thousands(b), thousands(club_best(Craft::HangGlider).1)),
                Some((true, b)) => format!("{} in my own hang glider. I'd be prouder if I weren't so annoyed.", thousands(b)),
            });
            v.push("I'll tow you to eight hundred and fifty metres. After that the engine goes home and it's you and the air.".into());
            v.push("If you land out in a paddock, shut the gate. I'll bring the trailer. Bring me a pie.".into());
            v.push("Mind that kea. It's had my ten-millimetre spanner since Tuesday.".into());
            v.push("See the windsock? Droopy means a lazy day. When it stands straight out, the ridge will be working.".into());
        }
        Place::Kea => {
            v.push(if flights % 2 == 0 { "\"Keeee-aa!\" It looks you in the eye, then at your shoelaces, then in the eye again.".into() } else { "It has a ten-millimetre spanner under one foot, and dares you to mention it.".into() });
            v.push("\"Kraa.\" It turns its head upside down, in case you make more sense that way.".into());
            v.push("It hops along the rail and shows you the orange under its wings. This is either a greeting or a threat.".into());
        }
        _ => {}
    }
    v
}

pub struct Room {
    still: Mesh,
    shadow: Shadow,
    sun: Vec3,
}

/// The clubhouse as the player has it now.
pub struct Club {
    /// Which of PLACES they have turned to.
    pub at: usize,
    /// Up close to it: talking, or reading.
    pub close: bool,
    /// Which page of the talk.
    pub page: usize,
    /// Seconds since that page began.
    pub said: f64,
    pub t: f64,
    /// The eye now, easing toward where it should be.
    eye: (Vec3, Vec3, f64),
}

impl Default for Club {
    fn default() -> Club {
        let at = PLACES.iter().position(|&p| p == Place::Door).unwrap_or(0);
        Club { at, close: false, page: 0, said: 0.0, t: 0.0, eye: WIDE }
    }
}

impl Club {
    pub fn place(&self) -> Place {
        PLACES[self.at]
    }

    fn aim(&self) -> (Vec3, Vec3, f64) {
        let v = self.place().view();
        // turned to it, the eye only leans that way; close to, it goes there
        let k = if self.close { 1.0 } else { 0.13 };
        (WIDE.0 + (v.0 - WIDE.0) * k, WIDE.1 + (v.1 - WIDE.1) * k, WIDE.2 + (v.2 - WIDE.2) * k)
    }

    pub fn update(&mut self, dt: f64) {
        self.t += dt;
        self.said += dt;
        let to = self.aim();
        let k = 1.0 - (-dt * 4.0).exp();
        let e = &mut self.eye;
        e.0 = e.0 + (to.0 - e.0) * k;
        e.1 = e.1 + (to.1 - e.1) * k;
        e.2 += (to.2 - e.2) * k;
        // come to rest, so the view outside can sharpen
        if (to.0 - e.0).mag() + (to.1 - e.1).mag() + (to.2 - e.2).abs() < 0.004 {
            *e = to;
        }
    }

    /// Straight there, for pictures.
    pub fn settle(&mut self) {
        self.eye = self.aim();
    }

    /// The camera in the club's space.
    pub fn camera(&self) -> Camera {
        Camera::new(self.eye.0, self.eye.1 - self.eye.0, 0.0, self.eye.2)
    }

    /// The same camera out in the world.
    pub fn world(&self) -> Camera {
        let c = self.camera();
        Camera { pos: field::origin() + c.pos, ..c }.turned()
    }

    fn talking(&self, who: Place) -> bool {
        self.close && self.place() == who
    }
}

impl Camera {
    /// From the club's space to the world: `pos` is the club's origin plus
    /// the place in the club's space.
    fn turned(self) -> Camera {
        let o = field::origin();
        Camera { pos: o + field::to_world(self.pos - o), fwd: field::to_world(self.fwd), right: field::to_world(self.right), up: field::to_world(self.up), ..self }
    }
}

const PINE: Rgb = [0.46, 0.30, 0.155];
const DARK_WOOD: Rgb = [0.17, 0.095, 0.05];
const WALL: Rgb = [0.52, 0.42, 0.28];
const BRASS: Rgb = [0.62, 0.42, 0.13];
const IRON: Rgb = [0.035, 0.035, 0.038];

fn upright(m: &mut Mesh, at: Vec3, rows: &[(f64, f64)], c: Rgb, mat: Mat) {
    let rings: Vec<Ring> = rows.iter().map(|&(y, r)| Ring { c: at + v3(0.0, y, 0.0), u: v3(r, 0.0, 0.0), v: v3(0.0, 0.0, r) }).collect();
    m.loft(&rings, 14, &[c], mat);
}

fn mug(m: &mut Mesh, at: Vec3, c: Rgb) {
    upright(m, at, &[(0.0, 0.036), (0.01, 0.040), (0.09, 0.041), (0.092, 0.036), (0.075, 0.034)], c, Mat::Gloss);
    m.tube(&[(at + v3(0.036, 0.072, 0.0), 0.007), (at + v3(0.068, 0.062, 0.0), 0.007), (at + v3(0.066, 0.030, 0.0), 0.007), (at + v3(0.036, 0.022, 0.0), 0.007)], 6, c, Mat::Gloss);
}

fn chair(m: &mut Mesh, at: Vec3, yaw: f64) {
    let mut c = Mesh::default();
    c.block(v3(-0.21, 0.42, -0.20), v3(0.21, 0.46, 0.22), PINE, Mat::Plain);
    for x in [-0.185, 0.185] {
        c.tube(&[(v3(x, 0.02, 0.18), 0.018), (v3(x, 0.43, 0.18), 0.02)], 7, PINE, Mat::Plain);
        c.tube(&[(v3(x, 0.02, -0.21), 0.018), (v3(x, 0.45, -0.18), 0.02), (v3(x, 0.92, -0.25), 0.017)], 7, PINE, Mat::Plain);
    }
    for y in [0.60, 0.74, 0.88] {
        c.block(v3(-0.18, y, -0.245), v3(0.18, y + 0.06, -0.225), PINE, Mat::Plain);
    }
    m.put(&c, at, yaw);
}

/// A picture on the left wall: a frame, and a glider over hills in it.
fn photo(m: &mut Mesh, y: f64, z: f64, w: f64, h: f64, sky: Rgb, land: Rgb) {
    let x = -4.2;
    m.block(v3(x, y - h, z - w), v3(x + 0.03, y + h, z + w), DARK_WOOD, Mat::Plain);
    let q = |a: f64, b: f64| v3(x + 0.034, y + h * 0.86 * b, z - w * 0.88 * a);
    m.quad([q(-1.0, -1.0), q(1.0, -1.0), q(1.0, 1.0), q(-1.0, 1.0)], sky, Mat::Plain);
    let q = |a: f64, b: f64| v3(x + 0.036, y + h * 0.86 * b, z - w * 0.88 * a);
    m.quad([q(-1.0, -1.0), q(1.0, -1.0), q(1.0, -0.35), q(-1.0, -0.6)], land, Mat::Plain);
    m.flat([q(-0.2, -0.5), q(0.9, -0.4), q(0.45, 0.15)], [land[0] * 0.7, land[1] * 0.7, land[2] * 0.7], Mat::Plain);
    m.flat([q(-0.75, 0.38), q(0.25, 0.52), q(-0.2, 0.30)], [0.75, 0.72, 0.65], Mat::Plain);
}

impl Room {
    /// The room, with the medals won so far on the board.
    pub fn new(field: &Field, progress: &Progress) -> Room {
        let mut m = Mesh::default();
        // the shell: walls with the doorway and the side window left open
        let (l, r, back, front) = (-4.2, 4.0, -3.6, 3.2);
        m.quad([v3(l, 0.0, back), v3(r, 0.0, back), v3(r, 0.0, front), v3(l, 0.0, front)], PINE, Mat::Boards);
        m.quad([v3(-4.6, 0.0, front), v3(4.5, 0.0, front), v3(4.5, 0.0, 5.45), v3(-4.6, 0.0, 5.45)], [0.36, 0.27, 0.18], Mat::Boards);
        let up = field::ceiling;
        let timber = [0.55, 0.43, 0.27];
        m.quad([v3(l - 0.35, up(back), back), v3(r + 0.35, up(back), back), v3(r + 0.35, up(4.0), 4.0), v3(l - 0.35, up(4.0), 4.0)], timber, Mat::Lining);
        m.block(v3(l - 0.35, up(4.0) - 0.05, 3.97), v3(r + 0.35, up(4.0) + 0.17, 4.03), [0.70, 0.68, 0.62], Mat::Plain);
        // a side wall between two depths, up to the slope of the ceiling
        let mut side = |x: f64, a: f64, b: f64, y0: f64| m.quad([v3(x, y0, a), v3(x, y0, b), v3(x, up(b), b), v3(x, up(a), a)], WALL, Mat::Lining);
        side(l, back, front, 0.0);
        side(r, back, 0.2, 0.0);
        side(r, 2.4, front, 0.0);
        side(r, 0.2, 2.4, 2.2);
        m.block(v3(r, 0.0, 0.2), v3(r + 0.15, 0.9, 2.4), WALL, Mat::Lining);
        for z in [0.2, 2.4] {
            m.block(v3(r, 0.9, z - 0.02), v3(r + 0.15, 2.2, z + 0.02), WALL, Mat::Plain);
        }
        m.block(v3(r, 2.18, 0.2), v3(r + 0.15, 2.22, 2.4), WALL, Mat::Plain);
        m.quad([v3(l, 0.0, back), v3(r, 0.0, back), v3(r, up(back), back), v3(l, up(back), back)], WALL, Mat::Lining);
        m.block(v3(l, 0.0, front), v3(-1.55, up(front), front + 0.15), WALL, Mat::Lining);
        m.block(v3(3.3, 0.0, front), v3(r + 0.15, up(front), front + 0.15), WALL, Mat::Lining);
        m.block(v3(-1.55, 3.80, front), v3(3.3, up(front), front + 0.15), WALL, Mat::Lining);
        let white = [0.70, 0.68, 0.62];
        // window bars and sill, the door's frame and its leaves folded back
        m.block(v3(r - 0.02, 1.52, 0.2), v3(r + 0.04, 1.56, 2.4), white, Mat::Plain);
        for z in [0.2, 0.92, 1.64, 2.36] {
            m.block(v3(r - 0.02, 0.9, z), v3(r + 0.04, 2.2, z + 0.04), white, Mat::Plain);
        }
        m.block(v3(r - 0.14, 0.86, 0.12), v3(r + 0.16, 0.90, 2.48), white, Mat::Plain);
        for x in [-1.60, 3.28] {
            m.block(v3(x, 0.0, front - 0.03), v3(x + 0.07, 3.84, front + 0.18), white, Mat::Plain);
        }
        for y in [2.24, 3.78] {
            m.block(v3(-1.60, y, front - 0.03), v3(3.35, y + 0.07, front + 0.18), white, Mat::Plain);
        }
        for x in [0.06, 1.66] {
            m.block(v3(x - 0.02, 2.28, front + 0.05), v3(x + 0.02, 3.80, front + 0.10), white, Mat::Plain);
        }
        for (x, s) in [(-1.50, 1.0), (3.24, -1.0)] {
            for k in 0..2 {
                let x = x + s * 0.06 * k as f64;
                let (z0, z1) = (front + 0.2, front + 0.95);
                for (y0, y1, a, b) in [(0.02, 0.24, z0, z1), (2.12, 2.22, z0, z1), (1.05, 1.11, z0, z1), (0.02, 2.22, z0, z0 + 0.07), (0.02, 2.22, z1 - 0.07, z1)] {
                    m.block(v3(x - 0.02, y0, a), v3(x + 0.02, y1, b), white, Mat::Plain);
                }
            }
        }
        field::deck_rail(&mut m);
        // rafters, running up to the light
        for x in [-3.3, -1.6, 0.1, 1.8, 3.5] {
            let (a, b) = (v3(x - 0.05, 0.0, back), v3(x + 0.05, 0.0, 3.95));
            let p = |x: f64, z: f64, d: f64| v3(x, up(z) - d, z);
            m.quad([p(a.x, a.z, 0.0), p(a.x, b.z, 0.0), p(a.x, b.z, 0.17), p(a.x, a.z, 0.17)], DARK_WOOD, Mat::Plain);
            m.quad([p(b.x, a.z, 0.0), p(b.x, b.z, 0.0), p(b.x, b.z, 0.17), p(b.x, a.z, 0.17)], DARK_WOOD, Mat::Plain);
            m.quad([p(a.x, a.z, 0.17), p(b.x, a.z, 0.17), p(b.x, b.z, 0.17), p(a.x, b.z, 0.17)], DARK_WOOD, Mat::Plain);
        }
        // skirting
        m.block(v3(l, 0.0, front - 0.02), v3(-1.60, 0.12, front), white, Mat::Plain);
        m.block(v3(l, 0.0, back), v3(l + 0.02, 0.12, front), white, Mat::Plain);

        // pennants from one side of the doorway to the other
        let bright: [Rgb; 5] = [[0.70, 0.07, 0.04], [0.78, 0.50, 0.06], [0.06, 0.30, 0.42], [0.72, 0.70, 0.62], [0.12, 0.33, 0.12]];
        let hang = |f: f64| v3(-1.5 + 4.75 * f, 2.26 - 0.10 * (f * std::f64::consts::PI).sin(), front - 0.05);
        for i in 0..15 {
            let (a, b) = (hang(i as f64 / 15.0 + 0.005), hang((i + 1) as f64 / 15.0 - 0.005));
            m.flat([a, b, (a + b) * 0.5 - v3(0.0, 0.17, 0.0)], bright[i % 5], Mat::Plain);
        }

        // the challenge board: a card for each challenge, its medals on it
        let (bx0, bx1, by0, by1) = (-3.95, -1.90, 0.98, 2.12);
        m.block(v3(bx0 - 0.06, by0 - 0.06, front - 0.05), v3(bx1 + 0.06, by1 + 0.06, front), DARK_WOOD, Mat::Plain);
        m.block(v3(bx0, by0, front - 0.06), v3(bx1, by1, front - 0.03), [0.07, 0.16, 0.10], Mat::Plain);
        for (i, c) in board::ALL.iter().enumerate() {
            let (cx, cy) = (bx0 + 0.27 + (i % 4) as f64 * 0.505, by1 - 0.30 - (i / 4) as f64 * 0.53);
            let z = front - 0.065;
            m.block(v3(cx - 0.21, cy - 0.20, z - 0.004), v3(cx + 0.21, cy + 0.20, z), [0.72, 0.68, 0.55], Mat::Plain);
            for j in 0..3 {
                let y = cy + 0.13 - j as f64 * 0.045;
                m.block(v3(cx - 0.17, y - 0.008, z - 0.008), v3(cx + 0.17 - 0.07 * j as f64, y + 0.008, z - 0.004), [0.25, 0.22, 0.20], Mat::Plain);
            }
            let won = c.won(progress);
            for (j, col) in [[0.62, 0.64, 0.68], [0.95, 0.60, 0.10], [0.35, 0.80, 1.0]].into_iter().enumerate() {
                let c = if j < won { col } else { [0.42, 0.39, 0.32] };
                m.ball(v3(cx - 0.12 + 0.12 * j as f64, cy - 0.10, z - 0.008), v3(0.043, 0.043, 0.012), c, if j < won { Mat::Gloss } else { Mat::Plain });
            }
        }

        // the stove, its pipe, and the pot on it
        let s = v3(-3.55, 0.0, 0.9);
        m.block(s + v3(-0.30, 0.16, -0.28), s + v3(0.30, 0.78, 0.28), IRON, Mat::Gloss);
        m.block(s + v3(-0.34, 0.78, -0.32), s + v3(0.34, 0.82, 0.32), IRON, Mat::Gloss);
        for (x, z) in [(-0.25, -0.23), (0.25, -0.23), (-0.25, 0.23), (0.25, 0.23)] {
            m.block(s + v3(x - 0.03, 0.0, z - 0.03), s + v3(x + 0.03, 0.17, z + 0.03), IRON, Mat::Plain);
        }
        m.quad([s + v3(0.304, 0.30, -0.17), s + v3(0.304, 0.30, 0.17), s + v3(0.304, 0.60, 0.17), s + v3(0.304, 0.60, -0.17)], [2.4, 0.75, 0.12], Mat::Glow);
        for z in [-0.06, 0.05] {
            m.block(s + v3(0.300, 0.30, z), s + v3(0.312, 0.60, z + 0.015), IRON, Mat::Plain);
        }
        m.quad([s + v3(-0.31, 0.31, -0.284), s + v3(0.0, 0.31, -0.284), s + v3(0.0, 0.31, -0.284), s + v3(-0.31, 0.31, -0.284)], IRON, Mat::Plain);
        upright(&mut m, s + v3(-0.08, 0.82, 0.05), &[(0.0, 0.07), (2.7, 0.07)], IRON, Mat::Plain);
        let pot = s + v3(0.12, 0.82, -0.12);
        upright(&mut m, pot, &[(0.0, 0.085), (0.02, 0.095), (0.12, 0.085), (0.20, 0.062), (0.215, 0.066), (0.235, 0.02), (0.26, 0.014)], [0.06, 0.17, 0.33], Mat::Gloss);
        m.tube(&[(pot + v3(0.08, 0.08, 0.0), 0.017), (pot + v3(0.13, 0.13, 0.0), 0.013), (pot + v3(0.155, 0.19, 0.0), 0.010)], 7, [0.06, 0.17, 0.33], Mat::Gloss);

        // photographs, and the cups on their shelf, on the left wall
        photo(&mut m, 1.75, 2.35, 0.26, 0.20, [0.52, 0.46, 0.34], [0.28, 0.23, 0.15]);
        photo(&mut m, 1.80, 1.62, 0.20, 0.25, [0.46, 0.41, 0.31], [0.22, 0.18, 0.12]);
        photo(&mut m, 1.72, -0.15, 0.28, 0.20, [0.24, 0.42, 0.62], [0.20, 0.26, 0.10]);
        m.block(v3(l, 1.36, -1.75), v3(l + 0.22, 1.40, -0.65), PINE, Mat::Plain);
        for (z, k) in [(-1.55, 1.0), (-1.22, 1.35), (-0.88, 0.8)] {
            upright(&mut m, v3(l + 0.11, 1.40, z), &[(0.0, 0.050 * k), (0.02 * k, 0.045 * k), (0.03 * k, 0.012 * k), (0.09 * k, 0.012 * k), (0.12 * k, 0.045 * k), (0.21 * k, 0.062 * k), (0.215 * k, 0.050 * k)], BRASS, Mat::Gloss);
        }

        // the table on its rug: logbook, map, mugs
        m.quad([v3(0.25, 0.006, 0.35), v3(3.65, 0.006, 0.35), v3(3.65, 0.006, 2.55), v3(0.25, 0.006, 2.55)], [0.45, 0.07, 0.05], Mat::Rug);
        let (tx0, tx1, tz0, tz1, ty) = (1.08, 2.66, 0.98, 1.88, 0.72);
        m.block(v3(tx0, ty - 0.04, tz0), v3(tx1, ty, tz1), [0.40, 0.235, 0.115], Mat::Plain);
        for (x, z) in [(tx0 + 0.07, tz0 + 0.07), (tx1 - 0.07, tz0 + 0.07), (tx0 + 0.07, tz1 - 0.07), (tx1 - 0.07, tz1 - 0.07)] {
            m.tube(&[(v3(x, 0.03, z), 0.028), (v3(x, ty - 0.05, z), 0.038)], 8, [0.36, 0.21, 0.10], Mat::Plain);
        }
        // the logbook lies open, its pages curling to the spine
        let (lx, lz) = (1.80, 1.20);
        m.block(v3(lx - 0.235, ty, lz - 0.165), v3(lx + 0.235, ty + 0.012, lz + 0.165), [0.22, 0.05, 0.035], Mat::Plain);
        for s in [-1.0, 1.0] {
            let page = |a: f64| (lx + s * 0.222 * a, ty + 0.016 + 0.020 * (a * 3.1).sin().max(0.0) * (1.0 - a * 0.5));
            for i in 0..6 {
                let ((xa, ya), (xb, yb)) = (page(i as f64 / 6.0), page((i + 1) as f64 / 6.0));
                m.quad([v3(xa, ya, lz - 0.15), v3(xb, yb, lz - 0.15), v3(xb, yb, lz + 0.15), v3(xa, ya, lz + 0.15)], [0.80, 0.76, 0.64], Mat::Plain);
            }
            for i in 0..8 {
                let z = lz + 0.115 - i as f64 * 0.032;
                let (xa, xb) = (lx + s * 0.035, lx + s * (0.19 - 0.05 * ((i * 7) % 3) as f64));
                m.quad([v3(xa, ty + 0.042, z), v3(xb, ty + 0.036, z), v3(xb, ty + 0.036, z + 0.006), v3(xa, ty + 0.042, z + 0.006)], [0.16, 0.18, 0.32], Mat::Plain);
            }
        }
        m.tube(&[(v3(lx + 0.30, ty + 0.008, lz - 0.10), 0.006), (v3(lx + 0.34, ty + 0.008, lz + 0.05), 0.006)], 6, [0.05, 0.07, 0.20], Mat::Gloss);
        m.quad([v3(1.62, ty + 0.004, 1.48), v3(2.22, ty + 0.004, 1.42), v3(2.26, ty + 0.004, 1.80), v3(1.66, ty + 0.004, 1.85)], [0.46, 0.58, 0.36], Mat::Plain);
        m.quad([v3(1.86, ty + 0.006, 1.47), v3(1.93, ty + 0.006, 1.46), v3(2.02, ty + 0.006, 1.80), v3(1.93, ty + 0.006, 1.81)], [0.20, 0.50, 0.62], Mat::Plain);
        mug(&mut m, v3(2.42, ty, 1.28), [0.60, 0.10, 0.06]);
        mug(&mut m, v3(1.30, ty, 1.62), [0.10, 0.26, 0.40]);
        // scones, naturally
        upright(&mut m, v3(2.42, ty, 1.68), &[(0.0, 0.06), (0.012, 0.13), (0.016, 0.125)], white, Mat::Gloss);
        for (x, z) in [(0.0, 0.0), (0.07, 0.03), (-0.05, 0.05), (0.02, -0.07)] {
            m.ball(v3(2.42 + x, ty + 0.04, 1.68 + z), v3(0.036, 0.028, 0.036), [0.58, 0.36, 0.14], Mat::Plain);
        }
        chair(&mut m, v3(0.62, 0.0, 1.25), 1.5);
        chair(&mut m, v3(3.12, 0.0, 1.55), -1.62);
        chair(&mut m, v3(2.05, 0.0, 2.32), 3.0);

        // the lamp over the table
        m.tube(&[(v3(1.87, 3.66, 1.45), 0.006), (v3(1.87, 2.24, 1.45), 0.006)], 5, IRON, Mat::Plain);
        upright(&mut m, v3(1.87, 2.0, 1.45), &[(0.0, 0.205), (0.03, 0.195), (0.14, 0.09), (0.24, 0.03)], [0.10, 0.26, 0.18], Mat::Gloss);
        m.ball(v3(1.87, 2.0, 1.45), v3(0.055, 0.055, 0.055), [3.6, 2.5, 1.2], Mat::Glow);

        // an armchair by the stove, with a blanket over it
        let mut a = Mesh::default();
        let cloth = [0.24, 0.13, 0.07];
        a.blob(v3(0.0, 0.30, 0.0), v3(0.40, 0.0, 0.0), v3(0.0, 0.17, 0.0), v3(0.0, 0.0, 0.40), (18, 10), cloth, Mat::Plain, &|_| 1.0);
        a.blob(v3(0.0, 0.64, -0.31), v3(0.40, 0.0, 0.0), v3(0.0, 0.42, -0.08), v3(0.0, 0.02, 0.13), (18, 12), cloth, Mat::Plain, &|_| 1.0);
        for s in [-1.0, 1.0] {
            a.tube(&[(v3(0.39 * s, 0.20, 0.30), 0.10), (v3(0.40 * s, 0.50, 0.30), 0.10), (v3(0.40 * s, 0.53, -0.25), 0.10)], 10, cloth, Mat::Plain);
        }
        a.blob(v3(0.10, 0.93, -0.33), v3(0.24, 0.0, 0.0), v3(0.0, 0.17, -0.02), v3(0.0, 0.0, 0.165), (14, 10), [0.10, 0.28, 0.30], Mat::Plain, &|_| 1.0);
        m.put(&a, v3(-2.55, 0.0, 0.05), -0.85);

        // a model of the first glider the club had, on threads
        let mut g = Mesh::default();
        let small = field::sailplane([0.55, 0.30, 0.06]);
        g.put_by(&small, |p| p * 0.085, |n| n);
        m.put(&g, v3(-0.55, 2.86, 1.55), 2.5);
        for x in [-0.25, 0.25] {
            m.tube(&[(v3(-0.55 - x * 0.8, 2.89, 1.55 - x * 0.6), 0.0015), (v3(-0.55 - x * 0.5, 3.68, 1.55 - x * 0.4), 0.0015)], 4, white, Mat::Plain);
        }

        // sunlight: this room, and what stands outside
        let mut shadow = Shadow::new(v3(0.0, 1.8, 1.0), 6.6, field.sun, 1024);
        shadow.cast(&m);
        Room { still: m, shadow, sun: field.sun }
    }

    /// The room and everyone in it at this moment.
    pub fn scene(&self, club: &Club) -> (Mesh, Shadow) {
        let folk = cast(club);
        // the sun's side of it alongside
        std::thread::scope(|s| {
            let shadow = s.spawn(|| {
                let mut shadow = self.shadow.clone();
                shadow.cast(&folk);
                shadow
            });
            let mut m = self.still.clone();
            m.put_by(&folk, |p| p, |n| n);
            (m, shadow.join().unwrap())
        })
    }

    /// The light on a point of the room.
    pub fn light(&self, s: &Spot, shadow: &Shadow, eye: Vec3) -> Rgb {
        let (p, n) = (s.p, s.n);
        if s.m == Mat::Glow {
            return s.c;
        }
        let c = pattern(s);
        let mut l = v3(0.0, 0.0, 0.0);
        let lit = n.dot(self.sun);
        if lit > 0.0 {
            l = l + v3(2.35, 2.05, 1.65) * (lit * shadow.sun(p, n));
        }
        // the sky through the doors and the side window
        let sky = v3(0.62, 0.78, 1.0);
        let mut pane = |mid: Vec3, out: Vec3, area: f64, k: f64| {
            let to = mid - p;
            let d2 = to.mag2().max(0.05);
            let d = to / d2.sqrt();
            let face = ((n.dot(d) + 0.3) / 1.3).max(0.0);
            let past = d.dot(out).max(0.0);
            l = l + sky * (k * face * past * area / (3.1 * d2 + area));
        };
        if p.z < 3.25 {
            pane(v3(0.9, 2.0, 3.3), v3(0.0, 0.0, 1.0), 16.0, 1.75);
            pane(v3(4.05, 1.55, 1.3), v3(1.0, 0.0, 0.0), 3.0, 1.5);
        } else {
            // out on the deck, under the sky
            l = l + sky * ((0.50 + 0.2 * n.z.max(0.0) + 0.30 * n.y) * 0.85);
        }
        // what comes off the boards and the walls, and the lamps
        let inside = smooth(4.4, 2.6, p.z);
        l = l + v3(0.30, 0.235, 0.165) * (0.35 + 0.65 * inside) * (0.85 + 0.15 * n.y);
        for (at, col, k) in [(v3(1.87, 1.95, 1.45), v3(1.0, 0.66, 0.32), 0.55), (v3(-0.9, 2.45, -2.3), v3(1.0, 0.78, 0.52), 3.4), (v3(-3.05, 0.45, 0.9), v3(1.0, 0.32, 0.06), 0.16)] {
            let to = at - p;
            let d2 = to.mag2().max(0.02);
            l = l + col * (k * ((n.dot(to) / d2.sqrt() + 0.15) / 1.15).max(0.0) / (d2 + 0.35));
        }
        l = l * s.open;
        let mut out = [c[0] * l.x as f32, c[1] * l.y as f32, c[2] * l.z as f32];
        if s.m == Mat::Gloss {
            // the doorway's reflection in it
            let v = (eye - p).normalize();
            let h = n * (2.0 * n.dot(v)) - v;
            let g = h.dot(v3(0.25, 0.25, 1.0).normalize()).max(0.0).powi(18) * 0.55 + h.dot(v3(1.0, 0.35, 0.1).normalize()).max(0.0).powi(40) * 0.8;
            for (o, k) in out.iter_mut().zip([0.85, 0.95, 1.1]) {
                *o += (g * s.open) as f32 * k;
            }
        }
        out
    }
}

/// The patterns in the surfaces: boards, linings, the rug, iron.
pub fn pattern(s: &Spot) -> Rgb {
    let p = s.p;
    // fine lines go where a pixel is wider than they are
    let fine = smooth(12.0, 3.0, s.far);
    let line = |x: f64, w: f64| {
        let f = x - x.floor();
        1.0 - 0.55 * fine * smooth(w, 0.0, f.min(1.0 - f))
    };
    let k = match s.m {
        Mat::Rock => {
            use crate::terrain::vnoise;
            let n = |f: f64, k: u64| vnoise((p.x + 0.6 * p.y) * f, (p.z - 0.7 * p.y) * f, 1 << 20, k);
            // beds, grain and a few dark cracks
            let beds = 0.75 + 0.5 * vnoise(p.y * 0.42 + 2.0 * n(0.08, 51), 0.5, 1 << 20, 52);
            let crack = smooth(0.0, 0.05, (n(0.16, 53) - 0.5).abs());
            beds * (0.6 + 0.8 * n(0.55, 54)) * (0.8 + 0.4 * n(1.9, 55)) * (0.45 + 0.55 * crack)
        }
        Mat::Boards => {
            let x = p.x / 0.135;
            let i = x.floor();
            // each board starts somewhere else along the floor
            let z = p.z / 2.4 + draw_noise(i, 0.0, 61) * 7.0;
            let tone = 0.78 + 0.40 * draw_noise(i * 7.0, z.floor() * 5.0, 62);
            let grain = 0.88 + 0.24 * draw_noise(p.x * 60.0, p.z * 2.2 + i * 9.0, 63);
            tone * grain * line(x, 0.05) * line(z, 0.004)
        }
        Mat::Lining => {
            // upright on a wall, along on a ceiling
            let a = if s.n.y.abs() > 0.7 { p.z } else if s.n.x.abs() > 0.7 { p.z } else { p.x };
            let x = a / 0.16;
            (0.90 + 0.18 * draw_noise(x.floor() * 3.0, 2.0, 64)) * line(x, 0.06)
        }
        Mat::Lap => {
            let y = p.y / 0.19;
            let f = y - y.floor();
            0.82 + 0.22 * f * smooth(90.0, 25.0, s.far) + 0.10 * smooth(25.0, 90.0, s.far)
        }
        Mat::Iron => 1.0 + 0.16 * (p.x * 42.0).sin() * smooth(60.0, 15.0, s.far),
        Mat::Rug => {
            // a border, and diamonds inside it
            let (u, v) = ((p.x - 1.95) / 1.70, (p.z - 1.45) / 1.10);
            let e = u.abs().max(v.abs());
            let d = ((p.x * 2.6).fract().abs() - 0.5).abs() + ((p.z * 2.6).rem_euclid(1.0) - 0.5).abs();
            let c: Rgb = if e > 0.95 { [0.62, 0.50, 0.30] } else if (0.80..0.88).contains(&e) { [0.62, 0.48, 0.24] } else if e < 0.78 && d < 0.30 { [0.10, 0.16, 0.25] } else if e < 0.78 && d < 0.42 { [0.62, 0.45, 0.22] } else { s.c };
            let w = (0.85 + 0.3 * draw_noise(p.x * 90.0, p.z * 90.0, 65)) as f32;
            return c.map(|x| x * w);
        }
        _ => 1.0,
    } as f32;
    s.c.map(|c| c * k)
}

fn blink(t: f64, own: f64) -> f64 {
    // shut for a moment every few seconds, each to their own time
    let f = (t / (3.1 + own) + own * 3.7).fract() * (3.1 + own);
    if f < 0.14 {
        (f / 0.07 - 1.0).abs()
    } else {
        1.0
    }
}

/// The mouth of someone `since` seconds into a page of talk.
fn chatter(since: f64) -> f64 {
    let t = since;
    let on = smooth(3.8, 3.2, t);
    on * (0.5 + 0.5 * (t * 17.0).sin()) * (0.55 + 0.45 * (t * 6.3 + 1.0).sin()).max(0.0)
}

/// Everyone, where they are and how they hold themselves now.
fn cast(club: &Club) -> Mesh {
    let t = club.t;
    let mut m = Mesh::default();
    let looks = [
        // Hazel
        Look { skin: [0.56, 0.35, 0.25], hair: [0.36, 0.36, 0.38], style: Hair::Bun, hat: [0.0; 3], beard: false, glasses: true, top: [0.12, 0.30, 0.31], over: None, scarf: Some([0.66, 0.36, 0.07]), trousers: [0.20, 0.15, 0.10], shoes: [0.09, 0.05, 0.03], tall: 0.96, broad: 0.96 },
        // Kit
        Look { skin: [0.62, 0.40, 0.29], hair: [0.42, 0.15, 0.045], style: Hair::Beanie, hat: [0.72, 0.30, 0.03], beard: false, glasses: false, top: [0.62, 0.55, 0.42], over: None, scarf: None, trousers: [0.09, 0.12, 0.20], shoes: [0.45, 0.10, 0.06], tall: 0.97, broad: 0.92 },
        // Ines
        Look { skin: [0.34, 0.185, 0.115], hair: [0.022, 0.016, 0.014], style: Hair::Tail, hat: [0.0; 3], beard: false, glasses: false, top: [0.55, 0.045, 0.055], over: Some([0.70, 0.69, 0.66]), scarf: None, trousers: [0.05, 0.055, 0.07], shoes: [0.04, 0.04, 0.045], tall: 1.0, broad: 0.94 },
        // Arlo
        Look { skin: [0.42, 0.245, 0.155], hair: [0.060, 0.038, 0.026], style: Hair::Cap, hat: [0.07, 0.13, 0.27], beard: true, glasses: false, top: [0.50, 0.17, 0.07], over: Some([0.10, 0.15, 0.25]), scarf: None, trousers: [0.10, 0.15, 0.25], shoes: [0.10, 0.06, 0.035], tall: 1.05, broad: 1.14 },
    ];
    // the one spoken to looks at the player and talks; the rest carry on
    let breath = |own: f64| 0.004 * (t * 1.5 + own).sin();
    let talk = |who: Place| if club.talking(who) { (1.0, chatter(club.said)) } else { (0.0, 0.0) };
    let hand = |since: f64, k: f64| k * smooth(0.0, 0.5, since) * smooth(4.2, 3.2, since);

    // Hazel by the board, a mug in one hand, the other for the talking
    let (on, mouth) = talk(Place::Hazel);
    let g = hand(club.said, on);
    let pose = Pose {
        hips: 0.93 + breath(0.0),
        lean: 0.03,
        hands: [v3(0.13 + 0.01 * (t * 0.7).sin(), 1.13 + breath(1.0), 0.27), v3(-0.25 - 0.10 * g, 0.86 + 0.30 * g + 0.03 * g * (t * 4.1).sin(), 0.10 + 0.24 * g)],
        turn: (1.0 - on) * (0.25 * (t * 0.23).sin() - 0.12) + 0.04 * (t * 0.9).sin(),
        nod: 0.03 + 0.04 * mouth * (t * 3.0).sin(),
        mouth,
        eyes: blink(t, 0.3),
        smile: 0.8,
        ..Pose::default()
    };
    let mut cup = Mesh::default();
    mug(&mut cup, (pose.hands[0] + v3(-0.052, -0.045, 0.045)) * 0.96, [0.72, 0.70, 0.62]);
    m.put(&cup, v3(-1.05, 0.0, 2.2), 2.86);
    let mut folk = vec![(&looks[0], pose, v3(-1.05, 0.0, 2.2), 2.86)];

    // Kit at the table's end, hands flying down an unseen gorge
    let (on, mouth) = talk(Place::Kit);
    let swoop = 0.5 + 0.5 * (t * 0.8).sin();
    let sit = Pose::sitting(0.46);
    let pose = Pose {
        hips: sit.hips + breath(2.0),
        lean: 0.16,
        hands: [v3(0.20, 0.80, 0.40), v3(-0.16 - 0.16 * swoop, 1.02 + 0.13 * swoop + 0.03 * (t * 2.3).sin(), 0.42 - 0.05 * swoop)],
        turn: on * 0.62 + (1.0 - on) * (0.10 * (t * 0.31).sin() - 0.05),
        nod: 0.02 + 0.03 * (t * 1.1).sin(),
        mouth: if on > 0.0 { mouth } else { 0.6 * chatter((t % 9.0) - 1.0) * smooth(0.0, 0.1, t % 9.0 - 1.0) },
        eyes: blink(t, 1.1),
        smile: 1.0,
        ..sit
    };
    // (facing +x along the table; the player is off to their right)
    let pose = Pose { turn: if on > 0.0 { 1.30 * smooth(0.0, 0.6, club.said) } else { pose.turn }, ..pose };
    folk.push((&looks[1], pose, v3(0.62, 0.0, 1.25), 1.5));

    // Ines across from them, arms folded on the table, not convinced
    let (on, mouth) = talk(Place::Ines);
    let pose = Pose {
        hips: sit.hips + breath(4.0),
        lean: 0.12,
        hands: [v3(-0.05, 0.80, 0.36), v3(0.07, 0.83 + 0.10 * hand(club.said, on) * (0.5 + 0.5 * (t * 3.3).sin()), 0.40)],
        turn: if on > 0.0 { -1.10 * smooth(0.0, 0.6, club.said) } else { 0.35 * smooth(-0.2, 0.6, (t * 0.19).sin()) },
        nod: 0.04,
        mouth,
        eyes: blink(t, 1.9).min(0.85),
        smile: 0.35,
        ..sit
    };
    folk.push((&looks[2], pose, v3(3.12, 0.0, 1.55), -1.62));

    // Arlo out on the deck, leaning back on the rail
    let (on, mouth) = talk(Place::Arlo);
    let g = hand(club.said, on);
    let pose = Pose {
        hips: 0.90 + breath(5.0),
        lean: -0.13,
        hands: [v3(0.40, 0.96, -0.16), v3(-0.40 + 0.12 * g, 0.96 + 0.18 * g + 0.03 * g * (t * 3.7).sin(), -0.16 + 0.46 * g)],
        feet: [v3(0.13, 0.0, 0.30), v3(-0.08, 0.0, 0.36)],
        turn: if on > 0.0 { 0.0 } else { -0.55 * smooth(-0.3, 0.5, (t * 0.17 + 1.0).sin()) },
        nod: 0.10,
        mouth,
        eyes: blink(t, 0.7),
        smile: 0.7,
    };
    folk.push((&looks[3], pose, v3(2.45, 0.0, 5.02), std::f64::consts::PI + 0.30));
    let built: Vec<Mesh> = std::thread::scope(|s| {
        let jobs: Vec<_> = folk.iter().map(|(look, pose, _, _)| s.spawn(move || person(look, pose))).collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    for (p, &(_, _, at, yaw)) in built.iter().zip(&folk) {
        m.put(p, at, yaw);
    }

    // the kea on the rail: looks about in jerks, and shows off when greeted
    let beat = (t * 0.9).floor();
    let ease = smooth(0.0, 0.18, (t * 0.9).fract());
    let pick = |k: f64, s: u32| draw_noise(k * 3.0, 5.0, s) * 2.0 - 1.0;
    let jerk = |s: u32| pick(beat - 1.0, s) + (pick(beat, s) - pick(beat - 1.0, s)) * ease;
    let on = club.talking(Place::Kea);
    let shows = if on && club.page % 3 == 2 { smooth(0.2, 0.5, club.said) * smooth(3.0, 2.4, club.said) } else { 0.0 };
    let upside = if on && club.page % 3 == 1 { 2.3 * smooth(0.3, 0.8, club.said) } else { 0.35 * jerk(72) };
    let k = kea(if on { 0.35 } else { 1.1 * jerk(71) }, upside, 0.12 + 0.12 * jerk(73).max(0.0), shows * (0.75 + 0.25 * (t * 14.0).sin()));
    m.put(&k, v3(-0.75, 0.98, 5.35), 2.75);
    m.tube(&[(v3(-0.86, 0.987, 5.33), 0.007), (v3(-0.66, 0.987, 5.36), 0.007)], 6, [0.45, 0.46, 0.48], Mat::Gloss);
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_has_something_to_say_and_it_fits() {
        let p = Progress::default();
        for at in PLACES {
            let l = lines(at, &p);
            assert_eq!(at.talks(), !l.is_empty(), "{at:?}");
            assert!(l.iter().all(|s| s.chars().count() <= 150), "{at:?} goes on too long");
        }
    }

    /// Nobody's mesh has a hole in its sums, at any moment.
    #[test]
    fn nobody_comes_apart() {
        let mut c = Club::default();
        for i in 0..200 {
            c.at = i % PLACES.len();
            c.close = i % 3 != 0;
            c.page = i % 4;
            c.said = i as f64 * 0.037;
            c.t = i as f64 * 0.31;
            let m = cast(&c);
            for v in &m.v {
                assert!(v.p.mag().is_finite() && v.n.mag().is_finite());
                assert!(v.p.x.abs() < 4.6 && v.p.y > -0.05 && v.p.y < 2.1 && v.p.z < 6.0, "out of place at {:?}", v.p);
            }
        }
    }
}
