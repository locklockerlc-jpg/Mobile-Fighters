//! What the pilot sees and touches: the jet's icons in the places of the phone's own buttons, the
//! camera strip, the flight menu and the scope. Only shapes and places; lib.rs draws and acts.
use std::f32::consts::TAU;

/// Four corners in GUI pixels, and a colour, alpha first.
pub type Shape = ([[f32; 2]; 4], u32);

const LINE: u32 = 0xFFE9FFF0;
const GREEN: u32 = 0xFF66FF88;
const AMBER: u32 = 0xFFFFA63D;
const RED: u32 = 0xFFFF5A4A;
const DIM: u32 = 0xFF9FB6A8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Cannon,
    Missile,
    Flares,
    /// The speed mode, as so many bars.
    Speed(u8),
    Eject,
    /// One of the camera's views.
    View(u8),
    Menu,
    Chat,
    Pause,
    Settings,
    Debug,
    Swap,
    /// The trail's colour, 0 for none.
    Smoke(u8),
    /// Whether the finger flies the jet itself, or shows it where to go.
    Hands(bool),
    Look,
    Bag,
    Close,
    /// A key of the player's own that does nothing of the jet's.
    Key,
}

/// The colours a trail comes in, after none.
pub const SMOKES: [(&str, u32); 5] =
    [("OFF", 0x6B7A72), ("WHITE", 0xF2F4F6), ("RED", 0xE8382E), ("BLUE", 0x3A78F0), ("YELLOW", 0xF5C832)];

impl Icon {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cannon => "CANNON",
            Self::Missile => "MISSILE",
            Self::Flares => "FLARES",
            Self::Speed(_) => "SPEED",
            Self::Eject => "EJECT",
            Self::View(_) => "VIEW",
            Self::Menu => "JET",
            Self::Look => "LOOK AROUND",
            Self::Bag => "BAG",
            Self::Close => "CLOSE",
            _ => "",
        }
    }
}

/// Draws in a square of its own: -1 to 1 each way, y down.
struct Pen<'a> {
    out: &'a mut Vec<Shape>,
    at: [f32; 2],
    half: f32,
    fade: f32,
}

impl Pen<'_> {
    fn quad(&mut self, q: [[f32; 2]; 4], color: u32) {
        let q = q.map(|p| [self.at[0] + p[0] * self.half, self.at[1] + p[1] * self.half]);
        self.out.push((q, faded(color, self.fade)));
    }
    fn line(&mut self, a: [f32; 2], b: [f32; 2], wide: f32, color: u32) {
        let d = [b[0] - a[0], b[1] - a[1]];
        let long = d[0].hypot(d[1]).max(1.0e-4);
        let n = [-d[1] / long * wide / 2.0, d[0] / long * wide / 2.0];
        self.quad([[a[0] + n[0], a[1] + n[1]], [a[0] - n[0], a[1] - n[1]], [b[0] - n[0], b[1] - n[1]], [b[0] + n[0], b[1] + n[1]]], color);
    }
    fn disc(&mut self, c: [f32; 2], r: f32, color: u32) {
        const N: usize = 28;
        let at = |i: usize| {
            let (s, k) = (i as f32 * TAU / N as f32).sin_cos();
            [c[0] + k * r, c[1] - s * r]
        };
        for i in (0..N).step_by(2) {
            self.quad([c, at(i), at(i + 1), at(i + 2)], color);
        }
    }
    /// Part of a ring, from one turn to another: 0 is right, a quarter is up.
    fn arc(&mut self, c: [f32; 2], r: f32, wide: f32, [from, to]: [f32; 2], color: u32) {
        let n = ((to - from).abs() * 32.0).ceil().max(1.0) as usize;
        let at = |i: usize, r: f32| {
            let (s, k) = ((from + (to - from) * i as f32 / n as f32) * TAU).sin_cos();
            [c[0] + k * r, c[1] - s * r]
        };
        let (a, b) = (r - wide / 2.0, r + wide / 2.0);
        for i in 0..n {
            self.quad([at(i, b), at(i, a), at(i + 1, a), at(i + 1, b)], color);
        }
    }
    fn ring(&mut self, c: [f32; 2], r: f32, wide: f32, color: u32) {
        self.arc(c, r, wide, [0.0, 1.0], color);
    }
    fn tri(&mut self, a: [f32; 2], b: [f32; 2], c: [f32; 2], color: u32) {
        self.quad([a, b, c, c], color);
    }
    /// The jet from above, `size` long either way, turned by `turn` of a circle.
    fn jet(&mut self, c: [f32; 2], size: f32, turn: f32, color: u32) {
        let (s, k) = (turn * TAU).sin_cos();
        let p = |x: f32, y: f32| [c[0] + (x * k - y * s) * size, c[1] + (x * s + y * k) * size];
        for m in [1.0f32, -1.0] {
            for q in [
                [[0.0, -1.0], [0.0, 0.75], [0.17, 0.75], [0.13, -0.55]],
                [[0.13, -0.30], [0.15, 0.42], [0.80, 0.42], [0.80, 0.24]],
                [[0.13, 0.50], [0.13, 0.80], [0.46, 0.98], [0.46, 0.84]],
            ] {
                self.quad(q.map(|[x, y]| p(x * m, y)), color);
            }
        }
    }
}

fn faded(color: u32, by: f32) -> u32 {
    let a = ((color >> 24) as f32 * by.clamp(0.0, 1.0)) as u32;
    a << 24 | color & 0xFF_FFFF
}

/// An icon about `at`, `half` its size either way.
pub fn icon(out: &mut Vec<Shape>, icon: Icon, at: [f32; 2], half: f32, fade: f32) {
    let mut p = Pen { out, at, half, fade };
    match icon {
        Icon::Cannon => {
            p.ring([0.0, 0.0], 0.52, 0.11, LINE);
            for [x, y] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0f32]] {
                p.line([x * 0.34, y * 0.34], [x * 0.88, y * 0.88], 0.12, LINE);
            }
            p.disc([0.0, 0.0], 0.12, AMBER);
        }
        Icon::Missile => {
            // Along the diagonal, nose up and to the right.
            let q = |u: f32, v: f32| [(u + v) * 0.7071, (v - u) * 0.7071];
            p.tri(q(-0.52, -0.13), q(-1.0, 0.0), q(-0.52, 0.13), AMBER);
            p.line(q(-0.52, 0.0), q(0.55, 0.0), 0.24, LINE);
            p.tri(q(0.55, -0.12), q(0.55, 0.12), q(0.92, 0.0), RED);
            for m in [1.0, -1.0] {
                p.quad([q(-0.52, 0.1 * m), q(-0.62, 0.42 * m), q(-0.36, 0.42 * m), q(-0.14, 0.1 * m)], LINE);
                p.tri(q(0.18, 0.1 * m), q(0.18, 0.30 * m), q(0.40, 0.1 * m), LINE);
            }
        }
        Icon::Flares => {
            for (x, y, r) in [(-0.50, 0.38, 0.24), (0.52, 0.30, 0.24), (0.0, 0.62, 0.28)] {
                p.line([x * 0.25, -0.72], [x, y], 0.09, DIM);
                p.disc([x, y], r, AMBER);
                p.disc([x, y], r * 0.5, 0xFFFFF6D8);
            }
            p.jet([0.0, -0.58], 0.32, 0.0, LINE);
        }
        Icon::Speed(mode) => {
            p.arc([0.0, 0.22], 0.72, 0.13, [0.5, 0.0], DIM);
            let part = [0.16, 0.42, 0.72, 0.94][usize::from(mode.min(3))];
            p.arc([0.0, 0.22], 0.72, 0.13, [0.5, 0.5 - 0.5 * part], if mode > 1 { AMBER } else { GREEN });
            let (s, k) = ((0.5 - 0.5 * part) * TAU).sin_cos();
            p.line([0.0, 0.22], [k * 0.56, 0.22 - s * 0.56], 0.12, LINE);
            p.disc([0.0, 0.22], 0.13, LINE);
            for i in 0..4 {
                let x = -0.39 + i as f32 * 0.26;
                p.quad([[x - 0.09, 0.56], [x - 0.09, 0.70], [x + 0.09, 0.70], [x + 0.09, 0.56]], if i as u8 <= mode { GREEN } else { 0xFF4A5A52 });
            }
        }
        Icon::Eject => {
            p.tri([0.0, -0.68], [-0.68, 0.16], [0.68, 0.16], RED);
            p.quad([[-0.68, 0.34], [-0.68, 0.58], [0.68, 0.58], [0.68, 0.34]], RED);
        }
        Icon::View(view) => {
            // The frame of a viewfinder, and the jet in it as that camera has it.
            for [x, y] in [[1.0, 1.0], [-1.0, 1.0], [1.0, -1.0], [-1.0, -1.0f32]] {
                p.line([x * 0.86, y * 0.68], [x * 0.52, y * 0.68], 0.10, LINE);
                p.line([x * 0.86, y * 0.73], [x * 0.86, y * 0.40], 0.10, LINE);
            }
            match view {
                1 => p.jet([0.0, 0.0], 0.27, 0.0, LINE),
                2 => {
                    // The land stays level and the jet does the turning.
                    p.line([-0.62, 0.18], [0.62, 0.18], 0.07, GREEN);
                    p.jet([0.0, 0.0], 0.50, 0.11, AMBER);
                }
                3 => {
                    // From beside it, nose to the left.
                    p.quad([[-0.70, 0.12], [-0.34, 0.24], [0.58, 0.20], [0.58, 0.04]], LINE);
                    p.quad([[-0.70, 0.12], [0.58, 0.04], [-0.10, -0.06], [-0.34, 0.0]], LINE);
                    p.quad([[-0.40, 0.02], [-0.08, -0.05], [-0.16, -0.17], [-0.28, -0.15]], AMBER);
                    p.quad([[0.22, 0.02], [0.56, 0.04], [0.64, -0.40], [0.48, -0.40]], LINE);
                    p.quad([[-0.06, 0.16], [0.40, 0.16], [0.44, 0.27], [0.22, 0.27]], DIM);
                }
                4 => {
                    // Coming on, wings and fins spread.
                    for m in [1.0f32, -1.0] {
                        p.quad([[0.10 * m, 0.0], [0.10 * m, 0.13], [0.72 * m, 0.17], [0.72 * m, 0.12]], LINE);
                        p.quad([[0.13 * m, 0.0], [0.24 * m, 0.02], [0.46 * m, -0.42], [0.38 * m, -0.42]], LINE);
                    }
                    p.disc([0.0, 0.05], 0.19, LINE);
                    p.disc([0.0, -0.08], 0.10, AMBER);
                }
                5 => {
                    // Gone by where someone stands.
                    p.jet([0.30, -0.22], 0.36, 0.17, LINE);
                    for (x, y) in [(-0.10, -0.38), (-0.24, -0.10), (-0.02, 0.10)] {
                        p.line([x, y], [x - 0.36, y + 0.20], 0.06, DIM);
                    }
                    p.disc([-0.42, 0.24], 0.10, GREEN);
                    p.quad([[-0.54, 0.36], [-0.54, 0.62], [-0.30, 0.62], [-0.30, 0.36]], GREEN);
                }
                _ => p.jet([0.0, 0.0], 0.52, 0.0, LINE),
            }
        }
        Icon::Hands(stunt) => {
            if stunt {
                // Round and round.
                p.arc([0.0, 0.0], 0.74, 0.12, [0.10, 0.86], AMBER);
                p.tri([0.72, 0.30], [0.36, 0.44], [0.70, 0.74], AMBER);
                p.jet([0.0, 0.02], 0.42, 0.10, LINE);
            } else {
                // After the mark.
                p.jet([-0.40, 0.34], 0.44, 0.10, LINE);
                p.arc([-0.40, -0.40], 0.62, 0.10, [0.80, 0.98], GREEN);
                p.ring([0.44, -0.42], 0.26, 0.09, GREEN);
                p.disc([0.44, -0.42], 0.09, LINE);
            }
        }
        Icon::Look => {
            // An eye.
            p.arc([0.0, 0.55], 1.0, 0.12, [0.093, 0.407], LINE);
            p.arc([0.0, -0.55], 1.0, 0.12, [0.593, 0.907], LINE);
            p.disc([0.0, 0.0], 0.27, GREEN);
            p.disc([0.0, 0.0], 0.11, 0xFF10_1A16);
        }
        Icon::Menu => p.jet([0.0, 0.0], 0.82, 0.0, LINE),
        Icon::Chat => {
            p.quad([[-0.68, -0.52], [-0.68, 0.28], [0.68, 0.28], [0.68, -0.52]], LINE);
            p.tri([-0.42, 0.24], [-0.42, 0.66], [0.02, 0.24], LINE);
            for x in [-0.34, 0.0, 0.34] {
                p.disc([x, -0.12], 0.10, 0xFF17211C);
            }
        }
        Icon::Pause => {
            for x in [-0.30, 0.30] {
                p.quad([[x - 0.14, -0.55], [x - 0.14, 0.55], [x + 0.14, 0.55], [x + 0.14, -0.55]], LINE);
            }
        }
        Icon::Settings => {
            p.ring([0.0, 0.0], 0.42, 0.24, LINE);
            for i in 0..8 {
                let (s, k) = (i as f32 * TAU / 8.0).sin_cos();
                p.line([k * 0.48, s * 0.48], [k * 0.76, s * 0.76], 0.22, LINE);
            }
        }
        Icon::Debug => {
            for (i, wide) in [0.9f32, 0.6, 0.75].into_iter().enumerate() {
                let y = -0.38 + i as f32 * 0.38;
                p.line([-0.5, y], [-0.5 + wide * 1.1, y], 0.15, DIM);
            }
        }
        Icon::Swap => {
            for m in [1.0, -1.0] {
                p.line([-0.5 * m, -0.26 * m], [0.3 * m, -0.26 * m], 0.14, DIM);
                p.tri([0.3 * m, -0.52 * m], [0.3 * m, 0.0], [0.66 * m, -0.26 * m], DIM);
            }
        }
        Icon::Smoke(color) => {
            let tint = 0xFF00_0000 | SMOKES[usize::from(color).min(SMOKES.len() - 1)].1;
            if color == 0 {
                p.ring([0.0, 0.0], 0.55, 0.12, DIM);
                p.line([-0.38, 0.38], [0.38, -0.38], 0.12, DIM);
            } else {
                for (x, y, r) in [(-0.45, 0.45, 0.34), (-0.12, 0.18, 0.27), (0.12, -0.08, 0.20)] {
                    p.disc([x, y], r, tint);
                }
                p.jet([0.42, -0.42], 0.36, 0.125, LINE);
            }
        }
        Icon::Bag => {
            p.arc([0.0, -0.36], 0.26, 0.13, [0.0, 0.5], LINE);
            p.quad([[-0.55, -0.36], [-0.62, 0.62], [0.62, 0.62], [0.55, -0.36]], LINE);
            p.quad([[-0.36, 0.06], [-0.36, 0.40], [0.36, 0.40], [0.36, 0.06]], 0xFF2B3A33);
        }
        Icon::Close => {
            p.line([-0.45, -0.45], [0.45, 0.45], 0.17, RED);
            p.line([-0.45, 0.45], [0.45, -0.45], 0.17, RED);
        }
        Icon::Key => p.ring([0.0, 0.0], 0.40, 0.12, DIM),
    }
}

/// One of the phone's buttons as it stands on the screen, in GUI pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub icon: Icon,
    /// What holds it down.
    pub key: Key,
    pub at: [f32; 2],
    /// Half its width and height.
    pub half: [f32; 2],
    /// What the player wrote on a button of their own.
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Jump,
    Sneak,
    Sprint,
    Attack,
    Use,
    None,
}

/// A round button of dark glass, lit while held.
pub fn button(out: &mut Vec<Shape>, b: &Button, held: bool, ready: bool, grown: f32) {
    let fade = grown.clamp(0.0, 1.0);
    let half = b.half[0].min(b.half[1]) * (0.6 + 0.4 * fade);
    let mut p = Pen { out, at: b.at, half, fade };
    let edge = match b.icon {
        Icon::Eject => RED,
        Icon::Chat | Icon::Pause | Icon::Settings | Icon::Debug | Icon::Swap | Icon::Key => 0xFF6E857A,
        _ if !ready => 0xFF6E857A,
        _ => GREEN,
    };
    p.disc([0.0, 0.0], 0.96, if held { edge & 0xFF_FFFF | 0x8000_0000 } else { 0xA010_1A16 });
    p.ring([0.0, 0.0], 0.94, if held { 0.12 } else { 0.07 }, edge);
    icon(out, b.icon, b.at, half * 0.62, fade * if ready { 1.0 } else { 0.4 });
}

/// How many are left, on a button's shoulder: the plate for the number, and where its top is.
pub fn badge(out: &mut Vec<Shape>, b: &Button) -> [f32; 2] {
    let half = b.half[0].min(b.half[1]);
    let at = [b.at[0] + half * 0.72, b.at[1] - half * 0.70];
    let mut p = Pen { out, at, half: (half * 0.32).max(5.6), fade: 1.0 };
    p.disc([0.0, 0.0], 1.0, 0xF00C_1511);
    p.ring([0.0, 0.0], 0.97, 0.12, AMBER);
    [at[0] + 0.4, at[1] - 3.2]
}

/// The stick as a throttle: how far it is pushed, and what the engines give.
pub fn throttle(out: &mut Vec<Shape>, b: &Button, stick: [f32; 2], thrust: f32, burner: bool, grown: f32) {
    let half = b.half[0].min(b.half[1]);
    let mut p = Pen { out, at: b.at, half, fade: grown };
    p.disc([0.0, 0.0], 0.96, 0x7010_1A16);
    p.ring([0.0, 0.0], 0.94, 0.03, 0xFF6E857A);
    // The thrust, round the left side from the bottom up.
    let thrust = thrust.clamp(0.0, 1.0);
    p.arc([0.0, 0.0], 0.84, 0.08, [0.70, 0.30], 0x80_4A5A52);
    if thrust > 0.01 {
        p.arc([0.0, 0.0], 0.84, 0.08, [0.70, 0.70 - 0.40 * thrust], if burner { AMBER } else { GREEN });
    }
    for (d, c) in [([0.0, -1.0], LINE), ([0.0, 1.0], LINE), ([-1.0, 0.0], DIM), ([1.0, 0.0f32], DIM)] {
        let (a, n) = ([d[0] * 0.70, d[1] * 0.70], [d[1] * 0.10, d[0] * 0.10]);
        p.tri([a[0] + n[0], a[1] + n[1]], [a[0] - n[0], a[1] - n[1]], [d[0] * 0.82 * 1.02, d[1] * 0.82 * 1.02], c);
    }
    let knob = [stick[0] * 0.48, -stick[1] * 0.48];
    p.disc(knob, 0.30, 0xE01E_2C25);
    p.ring(knob, 0.29, 0.05, if burner { AMBER } else { GREEN });
    p.jet(knob, 0.19, stick[0] * 0.06, LINE);
}

/// The scope: contacts as right and ahead, in parts of its range, and what they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contact {
    Hostile,
    Jet,
    Person,
    Missile,
}

pub fn scope(out: &mut Vec<Shape>, at: [f32; 2], half: f32, sweep: f32, contacts: &[([f32; 2], Contact)]) {
    let mut p = Pen { out, at, half, fade: 1.0 };
    p.disc([0.0, 0.0], 1.0, 0xA008_1610);
    p.ring([0.0, 0.0], 0.97, 0.05, GREEN);
    p.ring([0.0, 0.0], 0.5, 0.025, 0x6066_FF88);
    p.line([0.0, -0.95], [0.0, 0.95], 0.02, 0x4066_FF88);
    p.line([-0.95, 0.0], [0.95, 0.0], 0.02, 0x4066_FF88);
    for i in 0..5 {
        let (s, k) = ((sweep - i as f32 * 0.018) * TAU).sin_cos();
        p.line([0.0, 0.0], [s * 0.94, -k * 0.94], 0.05, faded(GREEN, 0.5 - i as f32 * 0.09));
    }
    for &([x, y], what) in contacts {
        let far = x.hypot(y);
        // Beyond its range it stands at the rim.
        let k = if far > 0.92 { 0.92 / far } else { 1.0 };
        let c = [x * k, -y * k];
        match what {
            Contact::Hostile => p.disc(c, 0.075, RED),
            Contact::Missile => p.disc(c, 0.055, AMBER),
            Contact::Person => p.disc(c, 0.075, 0xFF5AB4FF),
            Contact::Jet => p.jet(c, 0.15, 0.0, 0xFF5AB4FF),
        }
    }
    p.tri([0.0, -0.13], [-0.08, 0.08], [0.08, 0.08], LINE);
}

/// The box about a target: open while it is only seen, a closed diamond when locked.
pub fn target(out: &mut Vec<Shape>, at: [f32; 2], half: f32, lock: f32, time: f32) {
    let locked = lock >= 1.0;
    let color = if locked { RED } else { GREEN };
    let mut p = Pen { out, at, half, fade: 1.0 };
    for [x, y] in [[1.0, 1.0], [-1.0, 1.0], [1.0, -1.0], [-1.0, -1.0f32]] {
        p.line([x, y * 1.05], [x, y * 0.5], 0.12, color);
        p.line([x * 1.05, y], [x * 0.5, y], 0.12, color);
    }
    if locked {
        let r = 1.45 + 0.08 * (time * 0.9).sin();
        let d = [[0.0, -r], [r, 0.0], [0.0, r], [-r, 0.0]];
        for i in 0..4 {
            p.line(d[i], d[(i + 1) % 4], 0.13, color);
        }
    } else {
        p.arc([0.0, 0.0], 1.5, 0.10, [0.25, 0.25 - lock.max(0.02)], color);
    }
}

/// The place on the ground a missile goes for: open corners about it, of another colour while one is
/// `led` there.
pub fn ground(out: &mut Vec<Shape>, at: [f32; 2], half: f32, led: bool) {
    let color = if led { AMBER } else { GREEN };
    let mut p = Pen { out, at, half, fade: 0.9 };
    let tips = [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0f32]];
    for i in 0..4 {
        let (a, b, c) = (tips[(i + 3) % 4], tips[i], tips[(i + 1) % 4]);
        for to in [a, c] {
            p.line(b, [b[0] + (to[0] - b[0]) * 0.3, b[1] + (to[1] - b[1]) * 0.3], 0.11, color);
        }
    }
}

/// Where the nose points.
pub fn nose(out: &mut Vec<Shape>, at: [f32; 2], half: f32) {
    let mut p = Pen { out, at, half, fade: 0.9 };
    p.ring([0.0, 0.0], 0.45, 0.10, GREEN);
    p.line([-1.0, 0.0], [-0.45, 0.0], 0.10, GREEN);
    p.line([0.45, 0.0], [1.0, 0.0], 0.10, GREEN);
    p.line([0.0, -0.9], [0.0, -0.45], 0.10, GREEN);
}

/// Where the pilot looks, and the jet comes round to.
pub fn aim(out: &mut Vec<Shape>, at: [f32; 2], half: f32) {
    let mut p = Pen { out, at, half, fade: 0.8 };
    p.disc([0.0, 0.0], 0.16, LINE);
    for [x, y] in [[1.0, 1.0], [-1.0, 1.0], [1.0, -1.0], [-1.0, -1.0f32]] {
        p.line([x * 0.9, y * 0.9], [x * 0.9, y * 0.45], 0.10, LINE);
        p.line([x * 0.9, y * 0.9], [x * 0.45, y * 0.9], 0.10, LINE);
    }
}

/// Something written on the glass.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub at: [f32; 2],
    pub size: f32,
    pub color: u32,
    /// How much of its width is left of its place: 0.5 has it in the middle.
    pub left: f32,
}

impl Word {
    pub fn new(text: impl Into<String>, at: [f32; 2], size: f32, color: u32, left: f32) -> Self {
        Self { text: text.into(), at, size, color, left }
    }
}

/// The first of some rows where words so wide and tall, with `x` in their middle, run over none of
/// the buttons.
pub fn free_row(buttons: &[Button], x: f32, [wide, tall]: [f32; 2], rows: [f32; 4]) -> f32 {
    let free = |y: f32| {
        buttons.iter().all(|b| (b.at[0] - x).abs() > b.half[0] + wide / 2.0 || (b.at[1] - y - tall / 2.0).abs() > b.half[1] + tall / 2.0)
    };
    rows.into_iter().find(|y| free(*y)).unwrap_or(rows[0])
}

/// One of a PC's keys on the bar: its place, and what is drawn in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub rect: [f32; 4],
    /// The middle of its icon and half its size, and the plate of the key's name.
    pub icon: ([f32; 2], f32),
    pub cap: [f32; 4],
    /// How much larger than drawn for a small window everything is.
    pub k: f32,
}

/// The keys of a PC along the bottom of the screen, where the hotbar was: so many in each group.
pub fn bar([w, h]: [f32; 2], groups: &[usize]) -> Vec<Cell> {
    const TILE: [f32; 2] = [23.0, 28.0];
    const GAPS: [f32; 2] = [2.0, 7.0];
    let n: usize = groups.iter().sum();
    let long = n as f32 * (TILE[0] + GAPS[0]) + groups.len().saturating_sub(1) as f32 * (GAPS[1] - GAPS[0]) - GAPS[0];
    let k = (h / 270.0).clamp(0.8, 1.35).min((w - 8.0) / long.max(1.0));
    let mut x = (w - long * k) / 2.0;
    let y = h - (TILE[1] + 3.0) * k;
    let mut out = Vec::with_capacity(n);
    for group in groups {
        for _ in 0..*group {
            let rect = [x, y, TILE[0] * k, TILE[1] * k];
            let cap = [x + 1.5 * k, y + (TILE[1] - 9.5) * k, rect[2] - 3.0 * k, 8.0 * k];
            out.push(Cell { rect, icon: ([x + rect[2] / 2.0, y + 9.6 * k], 7.4 * k), cap, k });
            x += (TILE[0] + GAPS[0]) * k;
        }
        x += (GAPS[1] - GAPS[0]) * k;
    }
    out
}

/// The plate of a key on the bar with its icon, lit while the key is held.
pub fn cell(out: &mut Vec<Shape>, c: &Cell, what: Icon, held: bool, ready: bool) {
    let edge = match what {
        _ if !ready => 0xFF6E_857A,
        Icon::Eject => RED,
        _ => GREEN,
    };
    plate(out, c.rect, if held { edge & 0xFF_FFFF | 0x9000_0000 } else { 0xA010_1A16 }, if held { edge } else { edge & 0xFF_FFFF | 0x7000_0000 });
    icon(out, what, c.icon.0, c.icon.1, if ready { 1.0 } else { 0.4 });
    let [x, y, w, h] = c.cap;
    for (y, h, color) in [(y, h, 0xFF0A_110E), (y, h - 0.8 * c.k, 0xFF2A_3F36)] {
        out.push(([[x, y], [x, y + h], [x + w, y + h], [x + w, y]], color));
    }
}

/// A mouse in the box `rect`, with the button lit that is meant: 0 left, 1 right, 2 the wheel.
pub fn mouse(out: &mut Vec<Shape>, rect: [f32; 4], button: u8) {
    const DARK: u32 = 0xFF10_1A16;
    let [x, y, w, h] = rect;
    let mut p = Pen { out, at: [x + w / 2.0, y + h / 2.0], half: h / 2.0, fade: 1.0 };
    let mut quad = |x: f32, y: f32, w: f32, h: f32, c| p.quad([[x, y], [x, y + h], [x + w, y + h], [x + w, y]], c);
    // Its body, a light inside, and the button.
    quad(-0.68, -0.90, 1.36, 1.80, DARK);
    quad(-0.52, -0.02, 1.04, 0.76, 0xFFE9_FFF0);
    for (i, x) in [(0, -0.52), (1, 0.08)] {
        quad(x, -0.74, 0.44, 0.58, if button == i { AMBER } else { 0xFFE9_FFF0 });
    }
    if button == 2 {
        quad(-0.16, -0.80, 0.32, 0.70, AMBER);
    }
}

/// What the instruments show.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// In kilometres an hour, as a part of the mode's best, and in speeds of sound.
    pub speed: f32,
    pub part: f32,
    pub mach: f32,
    pub height: f32,
    pub thrust: f32,
    pub burner: bool,
    /// What is left of it, 0 to 1.
    pub hull: f32,
}

/// The instruments on a screen of `size`: the speed left of where the pilot looks and the height
/// right of it, clear of the jet, and the thrust at the bottom, which is at `foot`.
pub fn dials(out: &mut Vec<Shape>, words: &mut Vec<Word>, [w, h]: [f32; 2], foot: f32, r: &Reading) {
    let k = (h / 300.0).clamp(0.75, 1.3);
    let (off, y) = (h * 0.33, h * 0.44);
    let hot = if r.burner { AMBER } else { GREEN };
    let mut quad = |q: [f32; 4], color: u32| {
        let [x, y, w, h] = q;
        out.push(([[x, y], [x, y + h], [x + w, y + h], [x + w, y]], color));
    };
    const STEPS: usize = 14;
    let (tall, step) = (46.0 * k, 46.0 * k / STEPS as f32);
    for side in [-1.0f32, 1.0] {
        let x = w / 2.0 + side * off;
        let wide = 74.0 * k;
        let from = if side < 0.0 { x - wide } else { x };
        quad([from, y - tall / 2.0, wide, tall], 0x4A08_120E);
        let (part, color) = if side < 0.0 {
            (r.part, hot)
        } else {
            (r.hull, match r.hull {
                h if h > 0.5 => GREEN,
                h if h > 0.25 => AMBER,
                _ => RED,
            })
        };
        let lit = (part.clamp(0.0, 1.0) * STEPS as f32).round() as usize;
        for i in 0..STEPS {
            let from = if side < 0.0 { x - 4.0 * k } else { x };
            quad([from, y + tall / 2.0 - (i + 1) as f32 * step + 0.4, 4.0 * k, step - 0.8], if i < lit { color } else { 0x6048_5A50 });
        }
        let (at, left) = (x + side * 8.0 * k, if side < 0.0 { 1.0 } else { 0.0 });
        let (name, number) = if side < 0.0 { ("KM/H", r.speed) } else { ("HEIGHT", r.height) };
        words.push(Word::new(name, [at, y - 21.0 * k], 0.8 * k, DIM, left));
        words.push(Word::new(format!("{number:.0}"), [at, y - 11.0 * k], 2.1 * k, if side < 0.0 { hot } else { LINE }, left));
        let (more, color) = match side < 0.0 {
            true => (format!("MACH {:.1}", r.mach), if r.mach >= 1.0 { AMBER } else { DIM }),
            false => (format!("HULL {:.0}%", r.hull * 100.0), if r.hull < 0.995 { color } else { DIM }),
        };
        words.push(Word::new(more, [at, y + 10.0 * k], 0.95 * k, color, left));
    }
    // The thrust.
    let (wide, x, y) = (96.0 * k, w / 2.0, foot - 14.0 * k);
    quad([x - wide / 2.0 - 1.0, y - 1.0, wide + 2.0, 3.0 * k + 2.0], 0x8008_120E);
    quad([x - wide / 2.0, y, wide * r.thrust.clamp(0.0, 1.0), 3.0 * k], hot);
    let text = if r.burner { "AFTERBURNER".to_owned() } else { format!("THRUST {:.0}%", r.thrust * 100.0) };
    words.push(Word::new(text, [x, y - 9.0 * k], 0.8 * k, if r.burner { AMBER } else { DIM }, 0.5));
}

// ---------------------------------------------------------------------------------------------
// The phone's own layout.

/// Enough of JSON to read the phone's button layout.
#[derive(Clone, Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Number(f32),
    Text(String),
    List(Vec<Json>),
    Map(Vec<(String, Json)>),
}

impl Json {
    fn read(text: &str) -> Option<Self> {
        let mut at = Reader { b: text.as_bytes(), i: 0 };
        let v = at.value(0)?;
        at.space();
        (at.i == at.b.len()).then_some(v)
    }
    fn get(&self, key: &str) -> &Json {
        match self {
            Self::Map(m) => m.iter().find(|(k, _)| k == key).map_or(&Self::Null, |(_, v)| v),
            _ => &Self::Null,
        }
    }
    fn item(&self, i: usize) -> &Json {
        self.list().get(i).unwrap_or(&Self::Null)
    }
    fn list(&self) -> &[Json] {
        if let Self::List(l) = self { l } else { &[] }
    }
    fn number(&self, or: f32) -> f32 {
        if let Self::Number(n) = self { *n } else { or }
    }
    fn yes(&self, or: bool) -> bool {
        if let Self::Bool(b) = self { *b } else { or }
    }
    fn text(&self) -> &str {
        if let Self::Text(t) = self { t } else { "" }
    }
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn space(&mut self) {
        while self.b.get(self.i).is_some_and(u8::is_ascii_whitespace) {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        self.space();
        let is = self.b.get(self.i) == Some(&c);
        self.i += usize::from(is);
        is
    }
    fn word(&mut self, w: &str, v: Json) -> Option<Json> {
        self.b[self.i..].starts_with(w.as_bytes()).then(|| {
            self.i += w.len();
            v
        })
    }
    fn value(&mut self, deep: u32) -> Option<Json> {
        if deep > 24 {
            return None;
        }
        self.space();
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut m = Vec::new();
                if self.eat(b'}') {
                    return Some(Json::Map(m));
                }
                loop {
                    self.space();
                    let k = self.string()?;
                    if !self.eat(b':') {
                        return None;
                    }
                    m.push((k, self.value(deep + 1)?));
                    if self.eat(b'}') {
                        return Some(Json::Map(m));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut l = Vec::new();
                if self.eat(b']') {
                    return Some(Json::List(l));
                }
                loop {
                    l.push(self.value(deep + 1)?);
                    if self.eat(b']') {
                        return Some(Json::List(l));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'"' => self.string().map(Json::Text),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'n' => self.word("null", Json::Null),
            _ => {
                let from = self.i;
                while self.b.get(self.i).is_some_and(|c| matches!(c, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')) {
                    self.i += 1;
                }
                let n: f32 = std::str::from_utf8(&self.b[from..self.i]).ok()?.parse().ok()?;
                n.is_finite().then_some(Json::Number(n))
            }
        }
    }
    fn string(&mut self) -> Option<String> {
        if self.b.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let mut out = Vec::new();
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let c = *self.b.get(self.i)?;
                    self.i += 1;
                    match c {
                        b'n' | b't' | b'r' | b'b' | b'f' => out.push(b' '),
                        b'u' => {
                            let code = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
                            let c = char::from_u32(u32::from_str_radix(code, 16).ok()?).unwrap_or('?');
                            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                            self.i += 4;
                        }
                        c => out.push(c),
                    }
                }
                c => out.push(c),
            }
        }
    }
}

/// The game's own controls, in the order its layout lists them: where each stands unless moved
/// (across, down, and its size in parts of the height), and what it is in the jet.
const CONTROLS: [([f32; 3], Icon, Key); 13] = [
    ([0.13, 0.76, 0.32], Icon::Key, Key::None),
    ([0.72, 0.78, 0.105], Icon::Speed(0), Key::Sprint),
    ([0.92, 0.78, 0.16], Icon::Cannon, Key::Jump),
    ([0.81, 0.86, 0.115], Icon::Eject, Key::Sneak),
    ([0.80, 0.64, 0.16], Icon::Missile, Key::Attack),
    ([0.92, 0.52, 0.16], Icon::Flares, Key::Use),
    ([0.46, 0.055, 0.075], Icon::Chat, Key::None),
    ([0.50, 0.055, 0.075], Icon::Pause, Key::None),
    ([0.54, 0.055, 0.075], Icon::Settings, Key::None),
    ([0.73, 0.95, 0.075], Icon::Menu, Key::None),
    ([0.42, 0.055, 0.075], Icon::Debug, Key::None),
    ([0.58, 0.055, 0.075], Icon::View(0), Key::None),
    ([0.80, 0.96, 0.075], Icon::Swap, Key::None),
];
const MOVE: usize = 0;
const SPRINT: usize = 1;
const JUMP: usize = 2;
const SNEAK: usize = 3;
const ATTACK: usize = 4;
const USE: usize = 5;
const OFFHAND: usize = 12;

/// The phone's buttons as its player has them.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    json: Json,
}

impl Layout {
    /// From the game's own file, or as the game starts without one.
    pub fn read(text: Option<&str>) -> Self {
        Self { json: text.and_then(Json::read).unwrap_or(Json::Null) }
    }

    fn mode(&self) -> usize {
        match self.json.get("mode").text() {
            "tap" | "Tap" => 1,
            "dpad" | "Dpad" => 2,
            _ => 0,
        }
    }

    /// Whether Attack and Use have buttons, or taps on the view do their work.
    pub fn aims(&self) -> bool {
        self.mode() == 0 || self.json.get("split_controls").yes(false)
    }

    /// Whether a tap on the open view is Use, and a finger that rests there Attack: where they
    /// have no buttons, and in layouts brought along from other launchers.
    pub fn gestures(&self) -> bool {
        !self.aims() || self.json.get("crosshair_gestures").yes(false)
    }

    /// Whether the stick itself sends Sprint when pushed past its edge.
    pub fn sprints(&self) -> bool {
        self.json.get("sprint_with_joystick").yes(false)
    }

    fn own(&self) -> bool {
        self.json.get("control_style").text() == "goy-control"
    }

    fn visible(&self, i: usize) -> bool {
        if self.own() && i != MOVE {
            return false;
        }
        match self.json.get("button_visibility").item(i).number(0.0) as i32 {
            1 => return true,
            2 => return false,
            _ => {}
        }
        match i {
            OFFHAND => self.json.get("offhand_button").yes(false),
            ATTACK | USE => self.aims(),
            SPRINT => {
                self.json.get("sprint_button").yes(true)
                    && self.mode() != 2
                    && !self.json.get("sprint_with_joystick").yes(false)
            }
            _ => true,
        }
    }

    /// Where a button stands in a `w` by `h` screen, by the game's own rules.
    fn stand(&self, place: &Json, or: [f32; 3], [w, h]: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        let aspect = (w / h.max(1.0)).max(0.1);
        let center = place.get("center");
        let mut c = [center.item(0).number(or[0]), center.item(1).number(or[1])].map(|v| v.clamp(0.025, 0.975));
        if self.json.get("left_handed").yes(false) {
            c[0] = 1.0 - c[0];
        }
        let scale = self.json.get("button_scale").number(1.0).clamp(0.5, 2.0);
        let size = (place.get("size").number(or[2]).clamp(0.045, 0.45) * scale).min(aspect).min(1.0);
        let half = [size / aspect / 2.0, size / 2.0];
        for i in 0..2 {
            c[i] = c[i].clamp(half[i], 1.0 - half[i]);
        }
        let ratio = |k: &str| {
            let v = place.get(k).number(1.0);
            if v > 0.05 { v.clamp(0.4, 3.2) } else { 1.0 }
        };
        let half = [half[0] * ratio("width_ratio") * w, half[1] * ratio("height_ratio") * h];
        ([c[0] * w, c[1] * h], half)
    }

    /// The stick, and the buttons.
    pub fn buttons(&self, size: [f32; 2]) -> (Option<Button>, Vec<Button>) {
        let row = self.json.get("layouts").item(self.mode());
        let (mut stick, mut out) = (None, Vec::new());
        for (i, (mut or, icon, key)) in CONTROLS.into_iter().enumerate() {
            // The cross-shaped pad has Sneak in its middle, and can have it change places with Jump.
            let mut slot = i;
            if self.mode() == 2 {
                if self.json.get("swap_jump_sneak").yes(false) {
                    slot = match i {
                        JUMP => SNEAK,
                        SNEAK => JUMP,
                        i => i,
                    };
                }
                or = match slot {
                    SNEAK => [0.13, 0.76, 0.10],
                    JUMP => [0.90, 0.78, 0.14],
                    _ => or,
                };
            }
            let place = row.item(slot);
            if !self.visible(i) || !place.get("visible_in_game").yes(true) {
                continue;
            }
            let (at, half) = self.stand(place, or, size);
            let b = Button { icon, key, at, half, text: String::new() };
            if i == MOVE { stick = Some(b) } else { out.push(b) }
        }
        for own in self.json.get("custom_buttons").list() {
            let place = own.get("layouts").item(self.mode());
            if !place.get("visible_in_game").yes(true) || own.get("key").text() == "mouse.virtual.toggle" {
                continue;
            }
            let (at, half) = self.stand(place, [0.5, 0.5, 0.105], size);
            let (icon, key) = ["key", "second_key", "third_key"]
                .iter()
                .map(|k| meaning(own.get(k).text()))
                .find(|m| m.0 != Icon::Key)
                .unwrap_or((Icon::Key, Key::None));
            let mut text = own.get("custom_label").text().to_owned();
            if text.is_empty() {
                text = own.get("key").text().rsplit(['.', ':']).next().unwrap_or("").to_uppercase();
            }
            text.truncate(text.char_indices().nth(8).map_or(text.len(), |c| c.0));
            out.push(Button { icon, key, at, half, text });
        }
        (stick, out)
    }
}

/// What a button bound to `token` does in the jet, with the game's own keys.
fn meaning(token: &str) -> (Icon, Key) {
    match token.strip_prefix("action:").unwrap_or(token) {
        "key.keyboard.space" | "key.jump" => (Icon::Cannon, Key::Jump),
        "key.keyboard.left.shift" | "key.sneak" => (Icon::Eject, Key::Sneak),
        "key.keyboard.left.control" | "key.sprint" => (Icon::Speed(0), Key::Sprint),
        "key.mouse.left" | "key.attack" => (Icon::Missile, Key::Attack),
        "key.mouse.right" | "key.use" => (Icon::Flares, Key::Use),
        "key.keyboard.f5" | "key.togglePerspective" => (Icon::View(0), Key::None),
        "key.keyboard.e" | "key.inventory" => (Icon::Menu, Key::None),
        "key.keyboard.escape" => (Icon::Pause, Key::None),
        "key.keyboard.t" | "key.chat" => (Icon::Chat, Key::None),
        "key.keyboard.f3" => (Icon::Debug, Key::None),
        "key.keyboard.f" | "key.swapOffhand" => (Icon::Swap, Key::None),
        _ => (Icon::Key, Key::None),
    }
}

// ---------------------------------------------------------------------------------------------
// The flight menu.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    View(usize),
    Mode(u8),
    /// The finger flies the jet itself.
    Stunt(bool),
    Smoke(u8),
    Bag,
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub rect: [f32; 4],
    pub icon: Icon,
    pub pick: Pick,
    pub name: &'static str,
}

impl Tile {
    pub fn holds(&self, [x, y]: [f32; 2]) -> bool {
        let [l, t, w, h] = self.rect;
        (l..l + w).contains(&x) && (t..t + h).contains(&y)
    }
}

/// The menu's rows, their headings' places, and its frame.
pub struct Menu {
    pub frame: [f32; 4],
    pub heads: [(&'static str, [f32; 2]); 4],
    pub tiles: Vec<Tile>,
}

/// Laid out for thumbs: as big as the screen allows.
pub fn menu([w, h]: [f32; 2], views: &[&'static str], modes: &[&'static str]) -> Menu {
    let gap = 5.0;
    let wide = (w - 24.0).min(400.0);
    // A title, four rows with their headings, and a last row.
    let tall = ((h - 8.0 - 18.0 - 5.0 * gap - 4.0 * 10.0) / 4.72).clamp(24.0, 46.0);
    let full = 18.0 + 4.0 * (10.0 + tall + gap) + tall * 0.72 + gap;
    let (left, top) = ((w - wide) / 2.0, ((h - full) / 2.0).max(2.0));
    let inner = wide - 2.0 * gap;
    let mut tiles = Vec::new();
    let mut y = top + 18.0;
    let mut heads = [("SPEED", [0.0; 2]), ("CONTROLS", [0.0; 2]), ("CAMERA", [0.0; 2]), ("AIR SHOW SMOKE", [0.0; 2])];
    let hands = [(false, "EASY: IT FLIES WHERE YOU POINT"), (true, "STUNT: ROLL AND LOOP BY HAND")];
    let rows: [Vec<(Icon, Pick, &'static str)>; 4] = [
        modes.iter().enumerate().map(|(i, n)| (Icon::Speed(i as u8), Pick::Mode(i as u8), *n)).collect(),
        hands.iter().map(|(stunt, n)| (Icon::Hands(*stunt), Pick::Stunt(*stunt), *n)).collect(),
        views.iter().enumerate().map(|(i, n)| (Icon::View(i as u8), Pick::View(i), *n)).collect(),
        SMOKES.iter().enumerate().map(|(i, n)| (Icon::Smoke(i as u8), Pick::Smoke(i as u8), n.0)).collect(),
    ];
    for (head, row) in heads.iter_mut().zip(rows) {
        head.1 = [left + gap, y];
        y += 10.0;
        let each = (inner - gap * (row.len() - 1) as f32) / row.len() as f32;
        for (i, (icon, pick, name)) in row.into_iter().enumerate() {
            tiles.push(Tile { rect: [left + gap + i as f32 * (each + gap), y, each, tall], icon, pick, name });
        }
        y += tall + gap;
    }
    let each = (inner - gap) / 2.0;
    for (i, (icon, pick, name)) in [(Icon::Bag, Pick::Bag, "OPEN BAG"), (Icon::Close, Pick::Close, "BACK TO FLYING")].into_iter().enumerate() {
        tiles.push(Tile { rect: [left + gap + i as f32 * (each + gap), y, each, tall * 0.72], icon, pick, name });
    }
    Menu { frame: [left, top, wide, full], heads, tiles }
}

/// A panel or a tile: dark glass with a thin edge.
pub fn plate(out: &mut Vec<Shape>, [x, y, w, h]: [f32; 4], fill: u32, edge: u32) {
    let mut rect = |x: f32, y: f32, w: f32, h: f32, c| out.push(([[x, y], [x, y + h], [x + w, y + h], [x + w, y]], c));
    rect(x, y, w, h, fill);
    rect(x, y, w, 1.0, edge);
    rect(x, y + h - 1.0, w, 1.0, edge);
    rect(x, y + 1.0, 1.0, h - 2.0, edge);
    rect(x + w - 1.0, y + 1.0, 1.0, h - 2.0, edge);
}

/// The strip that comes up when the view changes: its tiles' places, the middle one at the top.
pub fn strip(w: f32, h: f32, n: usize) -> Vec<[f32; 4]> {
    let (each, gap) = ((w / 9.0).clamp(34.0, 62.0), 4.0);
    let left = (w - each * n as f32 - gap * (n - 1) as f32) / 2.0;
    (0..n).map(|i| [left + i as f32 * (each + gap), h * 0.13, each, each * 0.72]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONE: [f32; 2] = [780.0, 360.0];

    fn near(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 0.6 && (a[1] - b[1]).abs() < 0.6
    }

    #[test]
    fn without_a_file_the_buttons_stand_where_the_game_puts_them() {
        for text in [None, Some("{}"), Some("not json"), Some("{\"mode\":")] {
            let (stick, buttons) = Layout::read(text).buttons(PHONE);
            let stick = stick.unwrap();
            assert!(near(stick.at, [101.4, 273.6]) && near(stick.half, [57.6, 57.6]), "{stick:?}");
            let icons: Vec<_> = buttons.iter().map(|b| b.icon).collect();
            assert!(icons.contains(&Icon::Missile) && icons.contains(&Icon::Flares) && icons.contains(&Icon::View(0)));
            assert!(!icons.contains(&Icon::Swap), "off unless asked for");
            let gun = buttons.iter().find(|b| b.icon == Icon::Cannon).unwrap();
            assert!(near(gun.at, [717.6, 280.8]) && near(gun.half, [28.8, 28.8]) && gun.key == Key::Jump);
            // None hides another.
            for (i, a) in buttons.iter().enumerate() {
                for b in &buttons[i + 1..] {
                    let apart = (0..2).any(|k| (a.at[k] - b.at[k]).abs() >= (a.half[k] + b.half[k]) * 0.85);
                    assert!(apart, "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn a_layout_of_the_players_own_is_followed() {
        let row = r#"[{"center":[0.2,0.7],"size":0.3},{"center":[0.7,0.5],"size":0.1,"visible_in_game":false},
            {"center":[0.6,0.4],"size":0.2,"width_ratio":2.0}]"#;
        let text = format!(
            r#"{{"mode":"tap","left_handed":true,"button_scale":0.5,"offhand_button":true,"x":[1,-2.5e1,null,"a\"\u00e9"],
            "button_visibility":[0,0,0,2],"layouts":[[],{row},[]],
            "custom_buttons":[{{"key":"key.mouse.left","custom_label":"ROCKET LAUNCHER","layouts":[{{}},{{"center":[0.5,0.5],"size":0.1}},{{}}]}},
              {{"key":"key.keyboard.k","layouts":[{{}},{{}},{{}}]}}]}}"#
        );
        let l = Layout::read(Some(&text));
        assert!(!l.aims());
        let (stick, buttons) = l.buttons([800.0, 400.0]);
        let stick = stick.unwrap();
        assert!(near(stick.at, [640.0, 280.0]) && near(stick.half, [30.0, 30.0]), "{stick:?}");
        let find = |icon| buttons.iter().find(|b| b.icon == icon);
        assert!(find(Icon::Speed(0)).is_none() && find(Icon::Eject).is_none() && find(Icon::Flares).is_none());
        assert!(find(Icon::Swap).is_some());
        let gun = find(Icon::Cannon).unwrap();
        assert!(near(gun.at, [320.0, 160.0]) && near(gun.half, [40.0, 20.0]), "{gun:?}");
        let own = find(Icon::Missile).unwrap();
        assert_eq!((own.key, own.text.as_str()), (Key::Attack, "ROCKET L"));
        assert_eq!(find(Icon::Key).unwrap().text, "K");
    }

    #[test]
    fn with_only_own_buttons_the_games_are_left_out() {
        let text = r#"{"control_style":"goy-control","mode":"crosshair","split_controls":true,"button_visibility":[1,2,2,2,2,2,2,2,2,2,2,2,2,2],
            "custom_buttons":[{"key":"key.keyboard.space","layouts":[{"center":[0.9,0.8],"size":0.12},{},{}]}]}"#;
        let (stick, buttons) = Layout::read(Some(text)).buttons(PHONE);
        assert!(stick.is_some());
        assert_eq!(buttons.iter().map(|b| b.icon).collect::<Vec<_>>(), [Icon::Cannon]);
    }

    #[test]
    fn a_pcs_bar_fits_every_window_and_leaves_the_thrust_room() {
        for size in [[320.0, 240.0], [427.0, 240.0], [480.0, 270.0], [640.0, 360.0], [960.0, 540.0], [860.0, 240.0], [1920.0, 1080.0]] {
            let [w, h] = size;
            let cells = bar(size, &[3, 5, 2]);
            assert_eq!(cells.len(), 10);
            let (first, last) = (cells[0].rect, cells[9].rect);
            assert!(first[0] > 3.0 && (first[0] - (w - last[0] - last[2])).abs() < 0.1, "in the middle of {size:?}: {first:?} {last:?}");
            for (i, c) in cells.iter().enumerate() {
                let [x, y, wide, tall] = c.rect;
                assert!(cells.get(i + 1).is_none_or(|n| n.rect[0] > x + wide) && y + tall < h);
                let ([ix, iy], half) = c.icon;
                assert!(ix - half >= x && ix + half <= x + wide && iy - half >= y && iy + half <= c.cap[1], "{c:?}");
                assert!(c.cap[0] > x && c.cap[0] + c.cap[2] < x + wide && c.cap[1] + c.cap[3] < y + tall, "{c:?}");
            }
            let (mut out, mut words) = (Vec::new(), Vec::new());
            dials(&mut out, &mut words, size, first[1] - 1.0, &Reading { thrust: 1.0, burner: true, ..Reading::default() });
            assert!(out.iter().flat_map(|(q, _)| q).all(|p| p[1] < first[1]), "{size:?}");
            assert!(words.iter().all(|t| t.at[1] + 8.0 * t.size < first[1]), "{size:?}");
        }
    }

    #[test]
    fn words_find_a_row_between_the_buttons() {
        for [w, h] in [[520.0, 240.0], [585.0, 270.0], PHONE, [960.0, 443.0f32]] {
            let (stick, mut buttons) = Layout::read(None).buttons([w, h]);
            buttons.extend(stick);
            let rows = [0.78, 0.86, 0.70, 0.62].map(|part| h * part);
            // The longest of them, by the letters the game writes with.
            let [wide, tall] = [250.0, 9.0];
            let y = free_row(&buttons, w / 2.0, [wide, tall], rows);
            for b in &buttons {
                let over = (b.at[0] - w / 2.0).abs() < b.half[0] + wide / 2.0 && b.at[1] - b.half[1] < y + tall && y < b.at[1] + b.half[1];
                assert!(!over, "{w} by {h}: the words at {y} run over {b:?}");
            }
            assert_eq!(free_row(&buttons, w / 2.0, [60.0, 9.0], rows), rows[0], "a short word stays where it was");
        }
    }

    #[test]
    fn the_menu_fits_every_phone_and_each_tile_is_a_thumb_wide() {
        for size in [[427.0, 240.0], [640.0, 288.0], PHONE, [960.0, 443.0], [320.0, 240.0f32]] {
            let m = menu(size, &["A"; 6], &["B"; 4]);
            assert_eq!(m.tiles.len(), 19);
            for (i, t) in m.tiles.iter().enumerate() {
                let [x, y, w, h] = t.rect;
                assert!(x >= 0.0 && y >= 0.0 && x + w <= size[0] && y + h <= size[1] + 0.5, "{size:?} {t:?}");
                assert!(w > 40.0 && h > 18.0, "{t:?}");
                let middle = [x + w / 2.0, y + h / 2.0];
                assert_eq!(m.tiles.iter().position(|t| t.holds(middle)), Some(i));
            }
        }
    }

    /// Writes everything out as shapes for a picture, when asked to.
    #[test]
    fn picture() {
        let Ok(path) = std::env::var("MF_PICTURE") else { return };
        let mut text = String::new();
        let mut page = |name: &str, shapes: &[Shape], words: &[(String, [f32; 2], f32, u32)]| {
            text += &format!("page {name}\n");
            for (q, c) in shapes {
                text += &format!("q {} {c:08x}\n", q.iter().flatten().map(|v| format!("{v:.2}")).collect::<Vec<_>>().join(" "));
            }
            for (t, at, s, c) in words {
                text += &format!("t {} {} {s} {c:08x} {t}\n", at[0], at[1]);
            }
        };
        let (mut out, mut words) = (Vec::new(), Vec::new());
        let (stick, buttons) = Layout::read(None).buttons(PHONE);
        throttle(&mut out, &stick.unwrap(), [0.2, 0.8], 0.8, true, 1.0);
        for b in &buttons {
            button(&mut out, b, b.icon == Icon::Cannon, true, 1.0);
            if b.half[0] > 15.0 {
                words.push((b.icon.label().into(), [b.at[0], b.at[1] + b.half[1] * 0.62], 0.55, LINE));
            }
        }
        scope(&mut out, [40.0, 40.0], 30.0, 0.1, &[([0.3, 0.5], Contact::Hostile), ([-0.6, 0.2], Contact::Jet), ([2.0, 1.0], Contact::Hostile)]);
        target(&mut out, [470.0, 120.0], 9.0, 1.0, 0.0);
        target(&mut out, [330.0, 150.0], 9.0, 0.6, 0.0);
        nose(&mut out, [400.0, 160.0], 8.0);
        for (i, r) in strip(PHONE[0], PHONE[1], 6).into_iter().enumerate() {
            plate(&mut out, r, if i == 1 { 0xD01F_4030 } else { 0xA010_1A16 }, if i == 1 { GREEN } else { 0xFF4A_5A52 });
            icon(&mut out, Icon::View(i as u8), [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0], r[3] * 0.42, 1.0);
        }
        page("flight", &out, &words);
        let m = menu(PHONE, &["CHASE", "FAR", "STEADY", "WING", "FRONT", "FLY-BY"], &["SLOW", "FAST", "REALISTIC", "REAL + RADAR"]);
        let (mut out, mut words) = (Vec::new(), Vec::new());
        plate(&mut out, m.frame, 0xE00C_1512, GREEN);
        for (t, at) in m.heads {
            words.push((t.into(), [at[0] + 30.0, at[1] + 1.0], 0.7, DIM));
        }
        for t in &m.tiles {
            let [x, y, w, h] = t.rect;
            let on = matches!(t.pick, Pick::View(3) | Pick::Mode(2) | Pick::Smoke(2) | Pick::Stunt(false));
            plate(&mut out, t.rect, if on { 0xD01F_4030 } else { 0xC016_211C }, if on { GREEN } else { 0xFF4A_5A52 });
            icon(&mut out, t.icon, [x + w / 2.0, y + h * 0.38], h * 0.30, 1.0);
            words.push((t.name.into(), [x + w / 2.0, y + h - 9.0], 0.65, LINE));
        }
        page("menu", &out, &words);
        std::fs::write(path, text).unwrap();
    }
}
