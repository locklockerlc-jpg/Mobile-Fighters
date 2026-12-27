//! The F-22's shape, as quads over this mod's own paint (tools/paint.py). The airframe is laid out
//! from the published size of a twin-engined stealth fighter, 18.9 by 13.6 metres, at 16 blocks
//! long. The sheet shows it from above, below and the sides, so each quad takes its texels from
//! where it lies there. Blocks, nose along +z, left wing along +x, wheels at y = 0. No game types.
//!
//! What every jet has is here too: wheels and struts, flames, missiles, parachutes and fireballs.

use super::craft::{Look, Swing, Thrust};

/// Corners in the order top left, bottom left, bottom right, top right as seen from the front,
/// and the texture rectangle (u0, v0, u1, v1) in sixteenths of the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub corners: [[f32; 3]; 4],
    pub uv: [f32; 4],
    pub tint: u32,
    pub part: Part,
    pub limb: Limb,
}

/// What a quad is of, for how it is lit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    Body,
    Gear,
    /// The fire in a nozzle, and the walls it lights, tinted by the throttle.
    Glow,
    Throat,
    Nozzle,
    Flame,
}

/// What a quad moves with: nothing, the nozzles, which point the thrust, the tailplanes, fins that
/// turn as a whole, or a rudder, or the vanes ahead of the wings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Limb {
    #[default]
    Still,
    NozzleLeft,
    NozzleRight,
    TailLeft,
    TailRight,
    FinLeft,
    FinRight,
    VaneLeft,
    VaneRight,
    /// The flaps behind the wings, which are ailerons too.
    FlapLeft,
    FlapRight,
    /// A missile that hangs under the wing, by its number: gone when so few are left.
    Store(u8),
}

/// How a part of the F-22 stands off its place in a pull up and a roll to the right, both in
/// degrees. Its nozzles go up and down together.
pub fn swung(limb: Limb, [pull, roll, _]: [f32; 3]) -> Option<Swing> {
    let (angle, z) = match limb {
        Limb::NozzleLeft | Limb::NozzleRight => (pull * 0.6, TAIL + 0.1),
        Limb::TailLeft => (pull - roll, NOSE - 14.0),
        Limb::TailRight => (pull + roll, NOSE - 14.0),
        _ => return None,
    };
    Some(Swing { axis: [1.0, 0.0, 0.0], angle: angle.clamp(-26.0, 26.0), about: [0.0, AXIS, z] })
}

/// The sheet's width, and its pixels for a block. tools/paint.py has the same.
const SHEET: f32 = 1024.0;
const TEXELS: f32 = 42.0;
/// How far ahead of the entity the nose is. Places along the jet are blocks back from it.
const NOSE: f32 = 9.0;
/// The body's centre line above the ground.
const AXIS: f32 = 1.75;
/// The end of the body, the end of the nozzles on it, and the engines' middles.
const TAIL: f32 = NOSE - 13.7;
const NOZZLE: f32 = NOSE - 14.3;
const ENGINES: [f32; 2] = [0.5, -0.5];

pub type P = [f32; 3];

#[derive(Clone, Copy)]
enum View {
    Top,
    Bottom,
    Left,
    Right,
    /// A fixed rectangle in measured pixels: one of the material swatches.
    Swatch([f32; 4]),
}

const DARK: View = View::Swatch([700.0, 900.0, 740.0, 940.0]);
const METAL: View = View::Swatch([760.0, 900.0, 800.0, 940.0]);
const WHITE: View = View::Swatch([820.0, 900.0, 860.0, 940.0]);
const GOLD: View = View::Swatch([880.0, 900.0, 1000.0, 960.0]);
/// The fins' paint, each side.
const FINS: [View; 2] = [View::Swatch([700.0, 700.0, 850.0, 870.0]), View::Swatch([860.0, 700.0, 1010.0, 870.0])];

/// Where a point lies on the sheet, in pixels.
fn pixel(view: View, p: P) -> [f32; 2] {
    let (along, up) = ((NOSE - p[2]) * TEXELS, (p[1] - AXIS) * TEXELS);
    match view {
        View::Top => [256.0 - p[0] * TEXELS, 12.0 + along],
        View::Bottom => [768.0 + p[0] * TEXELS, 12.0 + along],
        // Nose to the left on one, to the right on the other.
        View::Left => [12.0 + along, 740.0 - up],
        View::Right => [684.0 - along, 830.0 - up],
        View::Swatch(_) => [0.0; 2],
    }
}

/// Quads as they are put together.
#[derive(Default)]
pub struct Sheet(pub Vec<Quad>);

impl Sheet {
    fn quad(&mut self, view: View, corners: [P; 4], tint: u32, part: Part) {
        let uv = if let View::Swatch(r) = view {
            r
        } else {
            let [a, b, c, d] = corners.map(|p| pixel(view, p));
            [(a[0] + b[0]) / 2.0, (a[1] + d[1]) / 2.0, (c[0] + d[0]) / 2.0, (b[1] + c[1]) / 2.0]
        };
        let uv = uv.map(|v| v.clamp(1.0, SHEET - 1.0) * 16.0 / SHEET);
        self.add(uv, corners, tint, part, Limb::Still);
    }
    /// A quad with its place on the sheet in sixteenths.
    pub fn add(&mut self, uv: [f32; 4], corners: [P; 4], tint: u32, part: Part, limb: Limb) {
        self.0.push(Quad { corners, uv, tint, part, limb });
    }
    /// A plain one, seen from both sides.
    pub fn both(&mut self, q: [P; 4], tint: u32) {
        self.quad(WHITE, q, tint, Part::Body);
        self.quad(WHITE, [q[3], q[2], q[1], q[0]], tint, Part::Body);
    }
    /// A quad with the paint of another place on the drawing.
    fn painted(&mut self, view: View, corners: [P; 4], on: [P; 4]) {
        self.quad(view, on, 0xFFFFFF, Part::Body);
        if let Some(q) = self.0.last_mut() {
            q.corners = corners;
        }
    }
    fn body(&mut self, view: View, corners: [P; 4]) {
        self.quad(view, corners, 0xFFFFFF, Part::Body);
    }
}

/// The body's cross sections: blocks from the nose, half width at the chine, half width of the
/// flat top, height above and depth below the axis. The intakes open between the sixth and seventh.
const STATIONS: [[f32; 5]; 13] = [
    [0.0, 0.02, 0.01, 0.02, 0.02],
    [0.6, 0.20, 0.08, 0.13, 0.13],
    [1.4, 0.40, 0.17, 0.26, 0.28],
    [2.6, 0.60, 0.25, 0.42, 0.42],
    [3.8, 0.72, 0.30, 0.52, 0.52],
    [4.8, 0.80, 0.36, 0.58, 0.60],
    [5.15, 1.30, 0.62, 0.60, 0.66],
    [6.2, 1.46, 0.85, 0.64, 0.70],
    [8.5, 1.50, 0.95, 0.66, 0.72],
    [10.5, 1.50, 0.98, 0.60, 0.68],
    [12.0, 1.42, 0.95, 0.50, 0.58],
    [13.2, 1.30, 0.90, 0.36, 0.44],
    [13.7, 1.22, 0.86, 0.30, 0.36],
];

fn section(s: [f32; 5]) -> [P; 6] {
    let z = NOSE - s[0];
    let [_, w, t, up, down] = s;
    [
        [w, AXIS, z],
        [t, AXIS + up, z],
        [-t, AXIS + up, z],
        [-w, AXIS, z],
        [-t, AXIS - down, z],
        [t, AXIS - down, z],
    ]
}

/// A flat surface: `root` and `tip` are (across, leading edge, trailing edge), the edges as blocks from
/// the nose. Its paint is a rectangle of the drawing (across, along, across, along), root to tip and
/// front to back: following the surface's slanted edges, it has no steps between the strips.
fn surface(sheet: &mut Sheet, root: [f32; 3], tip: [f32; 3], paint: [f32; 4], thick: f32, strips: usize, fold: f32) {
    let at = |t: f32| -> [f32; 3] { std::array::from_fn(|i| root[i] + (tip[i] - root[i]) * t) };
    for side in [1.0f32, -1.0] {
        for n in 0..strips {
            let (a, b) = (at(n as f32 / strips as f32), at((n + 1) as f32 / strips as f32));
            let (ta, tb) = (
                thick * (1.0 - n as f32 / strips as f32 * 0.8),
                thick * (1.0 - (n + 1) as f32 / strips as f32 * 0.8),
            );
            let point = |s: [f32; 3], px: f32, dy: f32| -> P {
                [side * s[0], AXIS + dy + (s[0] - root[0]) * fold, NOSE - px]
            };
            // Thick a third of the way back, sharp at both edges.
            let ridge = |s: [f32; 3]| s[1] + (s[2] - s[1]) * 0.35;
            for (view, up) in [(View::Top, 1.0f32), (View::Bottom, -1.0)] {
                for (fa, ba, fb, bb, ha, hb, ka, kb, front, back) in [
                    (a[1], ridge(a), b[1], ridge(b), 0.0, ta, 0.0, tb, 0.0, 0.35),
                    (ridge(a), a[2], ridge(b), b[2], ta, 0.0, tb, 0.0, 0.35, 1.0),
                ] {
                    let painted = |t: usize, c: f32| -> P {
                        let across = paint[0] + (paint[2] - paint[0]) * t as f32 / strips as f32;
                        [side * across, AXIS, NOSE - paint[1] - (paint[3] - paint[1]) * c]
                    };
                    let inner = [point(a, fa, up * ha), point(a, ba, up * hb)];
                    let outer = [point(b, fb, up * ka), point(b, bb, up * kb)];
                    // From above with the nose up the page, the left wing (+x) is to the left.
                    let (near, far) = ([painted(n, front), painted(n, back)], [painted(n + 1, front), painted(n + 1, back)]);
                    let (c, on) = if side * up > 0.0 {
                        ([outer[0], outer[1], inner[1], inner[0]], [far[0], far[1], near[1], near[0]])
                    } else {
                        ([inner[0], inner[1], outer[1], outer[0]], [near[0], near[1], far[1], far[0]])
                    };
                    sheet.painted(view, c, on);
                }
            }
        }
    }
}

pub fn jet() -> Vec<Quad> {
    let mut s = Sheet(Vec::new());
    for pair in STATIONS.windows(2) {
        let (f, b) = (section(pair[0]), section(pair[1]));
        // Top deck, shoulders, belly and lower sides: f is nearer the nose.
        s.body(View::Top, [f[1], b[1], b[2], f[2]]);
        s.body(View::Top, [f[0], b[0], b[1], f[1]]);
        s.body(View::Top, [f[2], b[2], b[3], f[3]]);
        s.body(View::Bottom, [f[4], b[4], b[5], f[5]]);
        let (left, right) = if pair[0][0] == 4.8 { (DARK, DARK) } else { (View::Left, View::Right) };
        s.body(left, [f[0], f[5], b[5], b[0]]);
        s.body(right, [b[3], b[4], f[4], f[3]]);
    }
    // The tail end, and two flat nozzles on it.
    let t = section(STATIONS[STATIONS.len() - 1]);
    s.quad(METAL, [t[0], t[5], t[4], t[3]], 0x8A929C, Part::Body);
    s.quad(METAL, [t[1], t[0], t[3], t[2]], 0x8A929C, Part::Body);
    for x in ENGINES {
        let ring = |w: f32, h: f32, z: f32| -> [P; 4] {
            [[x + w, AXIS - h, z], [x + w, AXIS + h, z], [x - w, AXIS + h, z], [x - w, AXIS - h, z]]
        };
        let (f, b) = (ring(0.46, 0.31, TAIL + 0.14), ring(0.42, 0.21, NOZZLE));
        for i in 0..4 {
            let j = (i + 1) % 4;
            s.quad(METAL, [f[i], b[i], b[j], f[j]], if i % 2 == 0 { 0x6E757E } else { 0x868E98 }, Part::Nozzle);
        }
        // The flaps end in teeth, above and below.
        for up in [1.0f32, -1.0] {
            const TEETH: usize = 3;
            let y = AXIS + up * 0.21;
            for n in 0..TEETH {
                let at = |i: f32| x + 0.42 - 0.84 * i / TEETH as f32;
                let (a, b) = ([at(n as f32), y, NOZZLE], [at(n as f32 + 1.0), y, NOZZLE]);
                let tip = [at(n as f32 + 0.5), y - up * 0.05, NOZZLE - 0.30];
                for q in [[a, tip, tip, b], [b, tip, tip, a]] {
                    s.quad(METAL, q, 0x5E646C, Part::Nozzle);
                }
            }
        }
        // The inside: walls that the fire lights, and the fire at their end.
        let (lip, deep) = (ring(0.40, 0.19, NOZZLE + 0.005), ring(0.34, 0.16, TAIL + 0.02));
        for i in 0..4 {
            let j = (i + 1) % 4;
            s.quad(WHITE, [lip[i], deep[i], deep[j], lip[j]], 0xFFFFFF, Part::Throat);
        }
        s.quad(DARK, [b[1], lip[1], lip[2], b[2]], 0xFFFFFF, Part::Nozzle);
        s.quad(DARK, [lip[0], b[0], b[3], lip[3]], 0xFFFFFF, Part::Nozzle);
        s.quad(DARK, [b[1], b[0], lip[0], lip[1]], 0xFFFFFF, Part::Nozzle);
        s.quad(DARK, [lip[2], lip[3], b[3], b[2]], 0xFFFFFF, Part::Nozzle);
        s.quad(WHITE, [deep[1], deep[0], deep[3], deep[2]], 0xFFFFFF, Part::Glow);
    }

    for q in s.0.iter_mut().filter(|q| matches!(q.part, Part::Nozzle | Part::Glow | Part::Throat)) {
        q.limb = if q.corners[0][0] > 0.0 { Limb::NozzleLeft } else { Limb::NozzleRight };
    }

    // Wings, swept 42 degrees in front and 17 forward behind, then the tailplanes.
    surface(&mut s, [1.30, 6.10, 12.75], [5.73, 10.10, 11.40], [1.60, 6.10, 6.00, 12.70], 0.17, 12, -0.03);
    let tail = s.0.len();
    surface(&mut s, [1.15, 12.60, 15.20], [3.74, 14.90, 15.90], [1.60, 12.95, 4.20, 15.90], 0.08, 6, 0.0);
    for q in &mut s.0[tail..] {
        q.limb = if q.corners[0][0] > 0.0 { Limb::TailLeft } else { Limb::TailRight };
    }

    // Two fins, canted 28 degrees: thickest in the middle, with their marking the right way round
    // on either face.
    for side in [1.0f32, -1.0] {
        let p = |out: f32, up: f32, px: f32| [side * out, AXIS + up, NOSE - px];
        let (lf, lb, hf, hb) = (p(1.18, 0.30, 10.3), p(1.18, 0.20, 13.6), p(2.24, 2.55, 12.1), p(2.24, 2.55, 13.5));
        let lean = 1.06f32.hypot(2.3);
        let out = [side * 2.3 / lean, -1.06 / lean, 0.0];
        const ROWS: usize = 6;
        const THICK: f32 = 0.4;
        let mix = |a: P, b: P, t: f32| -> P { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
        // From the top down, from the front back, on the outer face (1) or the inner (-1).
        let at = |down: f32, along: f32, face: f32| -> P {
            let on = mix(mix(hf, lf, down), mix(hb, lb, down), along);
            let off = if along == THICK { face * (0.035 + 0.075 * down) } else { 0.0 };
            std::array::from_fn(|i| on[i] + out[i] * off)
        };
        for n in 0..ROWS {
            let (t, b) = (n as f32 / ROWS as f32, (n + 1) as f32 / ROWS as f32);
            for (from, to) in [(0.0, THICK), (THICK, 1.0)] {
                for face in [1.0f32, -1.0] {
                    // Seen from the left (+x) the nose is to the left.
                    let left = side * face > 0.0;
                    let View::Swatch([u0, v0, u1, v1]) = FINS[usize::from(!left)] else { continue };
                    let (u, v) = (|a: f32| u0 + (u1 - u0) * a, |a: f32| v0 + (v1 - v0) * a);
                    let (a, b2) = if left { (from, to) } else { (to, from) };
                    let art = if left { [u(from), v(t), u(to), v(b)] } else { [u(1.0 - to), v(t), u(1.0 - from), v(b)] };
                    s.quad(View::Swatch(art), [at(t, a, face), at(b, a, face), at(b, b2, face), at(t, b2, face)], 0xFFFFFF, Part::Body);
                }
            }
        }
    }

    // The gold canopy, one smooth bubble over the outline drawn on the sheet (from 1.75 to 6
    // blocks back): half its width and its height above the axis.
    const HOOPS: [[f32; 3]; 6] = [
        [1.75, 0.03, 0.28],
        [2.4, 0.27, 0.69],
        [3.3, 0.38, 0.97],
        [4.2, 0.40, 1.02],
        [5.1, 0.33, 0.90],
        [6.0, 0.05, 0.62],
    ];
    const LONG: usize = 15;
    const ROUND: usize = 10;
    let hoop = |n: usize| -> [f32; 3] {
        // A curve through the hoops.
        let t = n as f32 / LONG as f32 * 5.0;
        let i = (t as usize).min(4);
        let f = t - i as f32;
        let h = |k: i32| HOOPS[(i as i32 + k).clamp(0, 5) as usize];
        std::array::from_fn(|k| {
            let (a, b, c, d) = (h(-1)[k], h(0)[k], h(1)[k], h(2)[k]);
            b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)))
        })
    };
    let bubble = |n: usize, i: usize| -> P {
        let [back, wide, high] = hoop(n);
        let (sin, cos) = (i as f32 / ROUND as f32 * std::f32::consts::PI).sin_cos();
        [wide.max(0.02) * cos, AXIS + 0.22 + (high - 0.22) * sin.max(0.0).powf(0.9), NOSE - back]
    };
    let View::Swatch([u0, v0, u1, v1]) = GOLD else { unreachable!() };
    for n in 0..LONG {
        let u = |n: usize| u0 + (u1 - u0) * n as f32 / LONG as f32;
        for i in 0..ROUND {
            // The paint goes from the crown down to the sill.
            let v = |i: usize| v0 + (v1 - v0) * ((i as f32 / ROUND as f32 - 0.5).abs() * 2.0);
            let (f, b) = ([bubble(n, i), bubble(n, i + 1)], [bubble(n + 1, i), bubble(n + 1, i + 1)]);
            if i < ROUND / 2 {
                s.quad(View::Swatch([u(n), v(i + 1), u(n + 1), v(i)]), [f[1], f[0], b[0], b[1]], 0xFFFFFF, Part::Body);
            } else {
                s.quad(View::Swatch([u(n + 1), v(i), u(n), v(i + 1)]), [b[0], b[1], f[1], f[0]], 0xFFFFFF, Part::Body);
            }
        }
    }
    s.0
}

const TREAD: usize = 12;
const RUBBER: u32 = 0x232427;
const RUBBER_EDGE: u32 = 0x34363A;

impl Sheet {
    /// A round bar between two points, open at the ends.
    pub fn bar(&mut self, a: P, b: P, r: f32, tint: u32) {
        let d: P = std::array::from_fn(|i| b[i] - a[i]);
        let long = d.iter().map(|v| v * v).sum::<f32>().sqrt();
        let d = d.map(|v| v / long);
        let cross = |p: P, q: P| [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
        let u = cross(d, if d[0].abs() < 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] });
        let size = u.iter().map(|v| v * v).sum::<f32>().sqrt();
        let u = u.map(|v| v / size);
        let v = cross(d, u);
        let at = |p: P, i: usize| -> P {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 6.0).sin_cos();
            std::array::from_fn(|k| p[k] + (u[k] * c + v[k] * s) * r)
        };
        for i in 0..6 {
            self.quad(WHITE, [at(b, i), at(a, i), at(a, i + 1), at(b, i + 1)], tint, Part::Gear);
        }
    }

    /// A round tyre with bevelled shoulders on a spoked rim, turned by `spin` radians.
    pub fn wheel(&mut self, x: f32, z: f32, r: f32, wide: f32, spin: f32) {
        // Across and out: tread edge, shoulder, bead, the rim's dish, the hub.
        let rings: [[f32; 2]; 5] =
            [[wide * 0.32, r], [wide * 0.5, r * 0.86], [wide * 0.46, r * 0.6], [wide * 0.3, r * 0.54], [wide * 0.4, r * 0.2]];
        let at = |side: f32, ring: [f32; 2], i: usize| -> P {
            let (s, c) = (i as f32 * std::f32::consts::TAU / TREAD as f32 + spin).sin_cos();
            [x + side * ring[0], r + s * ring[1], z + c * ring[1]]
        };
        for i in 0..TREAD {
            // The tread, every other block of it darker.
            let tint = if i % 2 == 0 { RUBBER } else { 0x1B1C1E };
            self.quad(WHITE, [at(1.0, rings[0], i), at(1.0, rings[0], i + 1), at(-1.0, rings[0], i + 1), at(-1.0, rings[0], i)], tint, Part::Gear);
            for side in [1.0f32, -1.0] {
                for n in 0..4 {
                    let tint = match n {
                        0 => RUBBER_EDGE,
                        1 => RUBBER,
                        2 => 0xC9CED4,
                        // Spokes: light, with dark gaps between.
                        _ if i % 2 == 0 => 0xE4E7EA,
                        _ => 0x6C727A,
                    };
                    let (o, p) = (rings[n], rings[n + 1]);
                    let q = [at(side, o, i), at(side, p, i), at(side, p, i + 1), at(side, o, i + 1)];
                    let q = if side < 0.0 { [q[3], q[2], q[1], q[0]] } else { q };
                    self.quad(WHITE, q, tint, Part::Gear);
                }
            }
        }
        // Hub caps, a square each.
        for side in [1.0f32, -1.0] {
            let (h, c) = (x + side * wide * 0.42, r * 0.19);
            let q = [[h, r + c, z - c], [h, r - c, z - c], [h, r - c, z + c], [h, r + c, z + c]];
            let q = if side > 0.0 { [q[3], q[2], q[1], q[0]] } else { q };
            self.quad(WHITE, q, 0x9AA1A9, Part::Gear);
        }
    }

    /// A plain quad of the landing gear, in one colour.
    pub fn quad_plain(&mut self, corners: [P; 4], tint: u32) {
        self.quad(WHITE, corners, tint, Part::Gear);
    }

    /// Turns the quads from `first` on about a point, in the plane of two axes.
    pub fn swing(&mut self, first: usize, [a, b]: [usize; 2], about: [f32; 2], angle: f32) {
        let (s, c) = angle.sin_cos();
        for p in self.0[first..].iter_mut().flat_map(|q| &mut q.corners) {
            let (u, v) = (p[a] - about[0], p[b] - about[1]);
            (p[a], p[b]) = (about[0] + u * c - v * s, about[1] + u * s + v * c);
        }
    }

    /// A thin door hanging along the body, seen from both sides.
    pub fn door(&mut self, x: f32, z: [f32; 2], y: [f32; 2], out: f32) {
        for side in [1.0f32, -1.0] {
            // Its two faces, a little apart.
            let x = x + side * 0.015;
            let q = [[x, y[1], z[1]], [x + out, y[0], z[1] - 0.12], [x + out, y[0], z[0] + 0.12], [x, y[1], z[0]]];
            self.quad(METAL, if side > 0.0 { q } else { [q[3], q[2], q[1], q[0]] }, 0xDCE1E6, Part::Gear);
        }
    }
}

/// The landing gear, its wheels turned by `spin` radians: one leg under the nose, one under each
/// intake, each with a shock strut, a brace, an axle and doors. `down` is 1 with the gear out and 0 folded
/// away: the nose leg swings forward, the others in under the body.
pub fn gear(spin: f32, down: f32) -> Vec<Quad> {
    const PAINT: u32 = 0xE9ECEF;
    const CHROME: u32 = 0xB4BBC4;
    let mut s = Sheet(Vec::new());
    // The nose leg: a fork about its wheel.
    let (z, r) = (5.0f32, 0.30f32);
    s.wheel(0.0, z, r, 0.22, spin * 0.38 / r);
    for side in [1.0f32, -1.0] {
        s.bar([side * 0.16, r, z], [side * 0.10, 0.74, z + 0.03], 0.035, PAINT);
        s.door(side * 0.30, [z - 0.55, z + 0.55], [0.98, 1.42], side * 0.16);
    }
    s.bar([-0.18, r, z], [0.18, r, z], 0.04, CHROME);
    s.bar([0.0, 0.72, z + 0.03], [0.0, 1.02, z + 0.05], 0.05, CHROME);
    s.bar([0.0, 0.98, z + 0.05], [0.0, 1.5, z + 0.08], 0.085, PAINT);
    s.bar([0.0, 0.98, z + 0.05], [0.0, 1.45, z - 0.6], 0.035, PAINT);
    let fold = (1.0 - down) * 1.65;
    s.swing(0, [1, 2], [1.45, 5.05], fold);
    // The main legs lean out to their wheels, which sit outside them.
    for side in [1.0f32, -1.0] {
        let first = s.0.len();
        let (x, z, r) = (side * 1.32, -0.8f32, 0.38f32);
        let leg = x - side * 0.22;
        s.wheel(x, z, r, 0.28, spin);
        s.bar([leg - side * 0.05, r, z], [x + side * 0.02, r, z], 0.055, CHROME);
        s.bar([leg, r - 0.04, z], [leg - side * 0.05, 0.86, z], 0.055, CHROME);
        s.bar([leg - side * 0.05, 0.80, z], [leg - side * 0.12, 1.4, z], 0.10, PAINT);
        s.bar([leg - side * 0.05, 0.84, z], [leg - side * 0.12, 1.35, z + 0.75], 0.04, PAINT);
        s.bar([leg - side * 0.05, 0.84, z], [leg - side * 0.6, 1.3, z], 0.04, PAINT);
        s.door(side * 0.72, [z - 0.7, z + 0.7], [0.72, 1.12], -side * 0.10);
        s.swing(first, [0, 1], [side * 1.0, 1.4], -side * fold);
    }
    s.0
}

/// The engines' flames, for `throttle` 0 to 1 and a clock in ticks that makes them flicker:
/// short in dry power, long and white at the root with the afterburner. Empty at idle.
pub fn flames(look: &Look, thrust: [Option<Thrust>; 2], throttle: f32, burner: bool, time: f32) -> Vec<Quad> {
    let mut s = Sheet(Vec::new());
    if throttle < 0.03 {
        return s.0;
    }
    let (length, wide, tints) = if burner {
        (4.6 * look.burn[0] as f32, 1.08, [0xDCE8FF, 0xFFF2B8, 0xFFC848, 0xFF8E24, 0xE24A12])
    } else {
        (0.5 + 1.7 * throttle, 0.86, [0xFFE8B0, 0xFFC060, 0xFF9034, 0xDC5A1A, 0x9C3612])
    };
    const ALONG: [f32; 6] = [0.0, 0.12, 0.30, 0.55, 0.80, 1.0];
    const ROUND: [f32; 6] = [0.92, 1.0, 0.86, 0.60, 0.30, 0.04];
    let [broad, flat] = look.flame.map(|v| v as f32);
    let high = 0.30 * broad * (0.16 / 0.30 + (1.0 - 0.16 / 0.30) * (flat - 0.62) / 0.38);
    for t in thrust.into_iter().flatten() {
        let [root, back, up] = [t.root, t.back, t.up].map(|v| v.map(|v| v as f32));
        let x = root[0];
        let beat = 1.0 + 0.07 * (time * 2.7 + x * 5.0).sin() + 0.05 * (time * 5.3 + x).sin();
        let ring = |n: usize| -> [P; 8] {
            std::array::from_fn(|i| {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let r = ROUND[n] * wide;
                let (out, rise, far) = (a.cos() * 0.30 * broad * r, a.sin() * high * r, 0.04 + ALONG[n] * length * beat);
                std::array::from_fn(|k| root[k] + if k == 0 { out } else { 0.0 } + up[k] * rise + back[k] * far)
            })
        };
        for (n, tint) in tints.into_iter().enumerate() {
            let (f, b) = (ring(n), ring(n + 1));
            for i in 0..8 {
                let j = (i + 1) % 8;
                s.quad(WHITE, [f[i], b[i], b[j], f[j]], tint, Part::Flame);
            }
        }
    }
    s.0
}

/// Balls of fire and smoke: round, lumpy, mottled, lighter on top. Small ones are plainer.
pub fn burst(balls: &[super::effects::Ball]) -> Vec<Quad> {
    let mut s = Sheet(Vec::new());
    // Steady from one frame to the next: it goes by the ball's place in the list.
    let noise = |a: usize, b: usize, c: usize| {
        let n = (a.wrapping_mul(73_856_093) ^ b.wrapping_mul(19_349_663) ^ c.wrapping_mul(83_492_791)) as u32;
        let n = (n ^ n >> 13).wrapping_mul(0x5bd1_e995);
        ((n ^ n >> 15) & 1023) as f32 / 1023.0
    };
    for (which, b) in balls.iter().enumerate().filter(|(_, b)| b.r > 0.02) {
        let (sides, rows, lumps) = if b.r > 0.6 { (10, 6, 0.26) } else { (6, 4, 0.1) };
        let at = |n: usize, i: usize| -> P {
            let i = i % sides;
            let end = n == 0 || n == rows;
            let (up, out) = (n as f32 / rows as f32 * std::f32::consts::PI).sin_cos();
            let (up, out) = (-out, up.max(0.03));
            let lump = if end { 1.0 } else { 1.0 - lumps / 2.0 + lumps * noise(which, n, i) };
            let (sin, cos) = ((i as f32 + n as f32 * 0.5) * std::f32::consts::TAU / sides as f32 + which as f32).sin_cos();
            let r = b.r * lump;
            [b.at[0] + out * r * cos, b.at[1] + up * r, b.at[2] + out * r * sin]
        };
        for n in 0..rows {
            for i in 0..sides {
                let light = 0.70 + 0.26 * (n as f32 + 0.5) / rows as f32 + 0.16 * (noise(which + 99, n, i) - 0.5);
                let tint = [16, 8, 0].iter().map(|c| (((b.color >> c & 255) as f32 * light.min(1.0)) as u32) << c).sum();
                s.quad(WHITE, [at(n + 1, i + 1), at(n, i + 1), at(n, i), at(n + 1, i)], tint, Part::Flame);
            }
        }
    }
    s.0
}

/// A round body along the way it flies, from the nose back: how far ahead of the middle each ring
/// is, its radius, and the colour from there to the next.
pub fn tube(s: &mut Sheet, rings: &[(f32, f32, u32)], part: Part) {
    const SIDES: usize = 10;
    let ring = |z: f32, r: f32| -> [P; SIDES] {
        std::array::from_fn(|i| {
            let (sin, cos) = (i as f32 * std::f32::consts::TAU / SIDES as f32).sin_cos();
            [cos * r, sin * r, z]
        })
    };
    for w in rings.windows(2) {
        let (f, b) = (ring(w[0].0, w[0].1), ring(w[1].0, w[1].1));
        for i in 0..SIDES {
            let j = (i + 1) % SIDES;
            s.quad(WHITE, [f[i], b[i], b[j], f[j]], w[0].2, part);
        }
    }
}

/// Four fins about it, crossed aslant: where each begins and ends at the body, where at its tip, and
/// how far in and out it reaches.
pub fn cross(s: &mut Sheet, [front, back, tip, end]: [f32; 4], [foot, out]: [f32; 2], tint: u32) {
    for turn in 0..4 {
        let (sin, cos) = ((turn as f32 + 0.5) * std::f32::consts::FRAC_PI_2).sin_cos();
        let p = |r: f32, z: f32| [cos * r, sin * r, z];
        s.both([p(out, tip), p(foot, front), p(foot, back), p(out, end)], tint);
    }
}

/// The fire behind a missile whose motor ends at `z` and is so wide there.
pub fn motor(s: &mut Sheet, z: f32, r: f32, time: f32) {
    let beat = 1.0 + 0.2 * (time * 3.1).sin();
    tube(s, &[(z, r * 0.9, 0xFFFBE8), (z - 0.55 * beat, r * 0.62, 0xFFFBE8), (z - 1.5 * beat, 0.01, 0xFFFBE8)], Part::Flame);
    tube(s, &[(z, r, 0xFFE08A), (z - 0.7, r * 1.5 * beat, 0xFFA63C), (z - 1.7 * beat, r * 1.15, 0xFF7A1E), (z - 3.0 * beat, 0.02, 0xFF7A1E)], Part::Flame);
}

/// The F-22's missile about the origin, nose ahead, its motor burning: slim enough for its bay, with
/// a yellow band for the live warhead and a brown one for the motor.
pub fn missile(time: f32) -> Vec<Quad> {
    const GREY: u32 = 0xD5D9DC;
    let mut s = Sheet(Vec::new());
    tube(
        &mut s,
        &[
            (1.86, 0.012, 0xF1EFE6),
            (1.74, 0.052, 0xF1EFE6),
            (1.52, 0.096, 0xF1EFE6),
            (1.24, 0.128, 0x8F979D),
            (1.20, 0.130, GREY),
            (0.86, 0.130, 0xE2B52C),
            (0.79, 0.130, GREY),
            (0.10, 0.130, 0x9FA6AB),
            (0.07, 0.130, GREY),
            (-0.42, 0.130, 0x8A5A32),
            (-0.49, 0.130, GREY),
            (-1.40, 0.130, 0x55595D),
            (-1.52, 0.104, 0x2C2F32),
            (-1.52, 0.004, 0x2C2F32),
        ],
        Part::Body,
    );
    cross(&mut s, [0.30, -0.44, -0.22, -0.44], [0.12, 0.40], 0xB4BBC1);
    cross(&mut s, [-0.96, -1.42, -1.20, -1.42], [0.12, 0.43], 0xB4BBC1);
    motor(&mut s, -1.52, 0.10, time);
    s.0
}

/// A parachute over someone whose feet are at the origin, `open` from 0 to 1.
pub fn canopy(open: f32) -> Vec<Quad> {
    const GORES: usize = 12;
    let mut s = Sheet(Vec::new());
    let wide = 0.25 + 0.75 * open;
    // Out and up, from the rim to the crown.
    let rings = [[2.5, 4.6], [2.3, 5.3], [1.6, 5.95], [0.6, 6.25], [0.02, 6.3]];
    let at = |ring: [f32; 2], i: usize| -> P {
        let (sin, cos) = (i as f32 * std::f32::consts::TAU / GORES as f32).sin_cos();
        [ring[0] * wide * cos, ring[1], ring[0] * wide * sin]
    };
    for i in 0..GORES {
        let tint = if i % 2 == 0 { 0xF07A28 } else { 0xF6F4EE };
        for n in 0..4 {
            let q = [at(rings[n + 1], i), at(rings[n], i), at(rings[n], i + 1), at(rings[n + 1], i + 1)];
            s.both(q, tint);
        }
        if i % 2 == 0 {
            let side = if i < 3 || i > 9 { 0.25 } else { -0.25 };
            s.bar([side, 1.35, 0.0], at(rings[0], i), 0.012, 0xE8E8E8);
        }
    }
    s.0
}

#[cfg(test)]
mod tests {
    use super::{super::craft::Craft, *};

    /// The flames of a jet that flies straight on.
    fn fire(craft: Craft, throttle: f32, burner: bool, time: f32) -> Vec<Quad> {
        flames(&craft.frame().look, craft.thrust([0.0; 3]), throttle, burner, time)
    }

    fn normal(q: &Quad) -> P {
        let [a, b, c, d] = q.corners;
        let sub = |p: P, q: P| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
        let (u, v) = (sub(c, a), sub(d, b));
        // Counterclockwise corners seen from the front point the normal at the viewer.
        [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
    }

    #[test]
    fn every_quad_is_finite_on_the_sheet_and_not_empty() {
        for (craft, most) in [(Craft::Raptor, 1100), (Craft::Felon, 2300), (Craft::Falcon, 2500), (Craft::Blackbird, 3000)] {
            let mut jet = craft.shape().to_vec();
            jet.extend(craft.gear(0.7, 1.0));
            println!("{craft:?}: {} quads with the gear down", jet.len());
            jet.extend(fire(craft, 1.0, true, 3.0));
            assert!(jet.len() < most, "{}", jet.len());
            for q in &jet {
                assert!(q.corners.iter().flatten().all(|v| v.is_finite()));
                assert!(q.uv.iter().all(|v| (0.0..=16.0).contains(v)), "{q:?}");
                assert!(normal(q).iter().map(|v| v * v).sum::<f32>() > 1e-9, "{q:?}");
            }
        }
    }

    #[test]
    fn the_skin_faces_outwards() {
        for q in jet().iter().filter(|q| q.part == Part::Body) {
            let n = normal(q);
            let c: P = std::array::from_fn(|i| q.corners.iter().map(|p| p[i]).sum::<f32>() / 4.0);
            // Fins and wings are thin sheets, checked by eye; the body must face away from its axis.
            if c[0].abs() < 1.2 && c[1] < AXIS + 1.1 && c[1] > 1.0 && c[2] > 3.0 {
                assert!(n[0] * c[0] + n[1] * (c[1] - AXIS) > 0.0, "{q:?} {n:?}");
            }
        }
    }

    #[test]
    fn flames_face_outwards_and_grow_with_the_throttle() {
        let reach = |q: &[Quad]| q.iter().flat_map(|q| q.corners).map(|p| NOZZLE - p[2]).fold(0.0, f32::max);
        for craft in Craft::ALL {
            assert!(fire(craft, 0.0, false, 0.0).is_empty());
            let (low, dry, lit) = (fire(craft, 0.2, false, 0.0), fire(craft, 1.0, false, 0.0), fire(craft, 1.0, true, 0.0));
            assert!(reach(&low) < reach(&dry) && reach(&dry) * 1.5 < reach(&lit));
            for q in &lit {
                let n = normal(q);
                let c: P = std::array::from_fn(|i| q.corners.iter().map(|p| p[i]).sum::<f32>() / 4.0);
                let ends = craft.frame().look.nozzles;
                let [x, y, _] = ends[usize::from(c[0] < 0.0).min(ends.len() - 1)].map(|v| v as f32);
                assert!(n[0] * (c[0] - x) + n[1] * (c[1] - y) > 0.0, "{q:?}");
            }
        }
    }

    #[test]
    fn the_nozzles_throat_faces_back() {
        let throats: Vec<_> = jet().into_iter().filter(|q| q.part == Part::Glow).collect();
        assert_eq!(throats.len(), 2);
        assert!(throats.iter().all(|q| normal(q)[2] < 0.0));
        assert!(jet().iter().filter(|q| q.corners.iter().all(|p| (p[2] - TAIL).abs() < 1e-4)).all(|q| normal(q)[2] < 0.0));
    }

    #[test]
    fn a_burst_faces_outwards_and_is_no_burden() {
        let one = super::super::effects::Ball { at: [3.0, 2.0, 1.0], r: 2.0, color: 0xFF8020 };
        for q in burst(&[one]) {
            let n = normal(&q);
            let c: P = std::array::from_fn(|k| q.corners.iter().map(|p| p[k]).sum::<f32>() / 4.0 - one.at[k]);
            assert!((0..3).map(|k| n[k] * c[k]).sum::<f32>() > 0.0, "{q:?}");
        }
        let most = (0..240).map(|a| burst(&super::super::effects::balls(9, a as f32)).len()).max().unwrap();
        println!("at most {most} quads");
        assert!(most < 3500);
    }

    #[test]
    fn the_gear_folds_up_into_the_body_and_the_canopy_is_overhead() {
        let reach = |down: f32| gear(0.0, down).iter().flat_map(|q| q.corners).map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!(reach(1.0) < 0.02 && reach(0.5) > 0.1 && reach(0.0) > 0.7, "{} {}", reach(0.5), reach(0.0));
        for p in gear(0.0, 0.0).iter().flat_map(|q| q.corners) {
            assert!(p[0].abs() < 2.0 && p[1] < 2.4, "{p:?}");
        }
        let c = canopy(1.0);
        assert!(c.len() < 200 && c.iter().flat_map(|q| q.corners).all(|p| p[1] > 1.3 && p[1] < 6.4));
    }

    #[test]
    fn wheels_are_round_face_out_and_stand_on_the_ground() {
        for spin in [0.0, 0.2, 5.0] {
            let gear = gear(spin, 1.0);
            let low = gear.iter().flat_map(|q| q.corners).map(|p| p[1]).fold(f32::INFINITY, f32::min);
            assert!((0.0..0.012).contains(&low), "{low}");
            // A strut's bars face away from their own middles.
            for bar in gear.windows(6).filter(|w| w.iter().all(|q| q.tint == 0xE9ECEF) && w[0].corners[3] != w[5].corners[3]) {
                let mid = |k: usize| bar.iter().map(|q| q.corners[0][k]).sum::<f32>() / 6.0;
                if bar[5].corners[3].iter().zip(bar[0].corners[0]).all(|(a, b)| (a - b).abs() < 1e-5) {
                    let (q, m) = (&bar[0], [mid(0), mid(1), mid(2)]);
                    let n = normal(q);
                    let c: P = std::array::from_fn(|k| (q.corners[0][k] + q.corners[3][k]) / 2.0 - m[k]);
                    assert!((0..3).map(|k| n[k] * c[k]).sum::<f32>() > 0.0, "{q:?}");
                }
            }
            // The tyres' quads face away from their axles.
            for q in gear.iter().filter(|q| q.tint == RUBBER_EDGE || q.tint == 0x1B1C1E) {
                let n = normal(q);
                let c: P = std::array::from_fn(|i| q.corners.iter().map(|p| p[i]).sum::<f32>() / 4.0);
                let (x, z, r) = if c[2] > 2.0 { (0.0, 5.0, 0.30) } else { (1.32f32.copysign(c[0]), -0.8, 0.38) };
                let side = if q.tint == RUBBER_EDGE { n[0] * (c[0] - x) } else { 0.0 };
                assert!(n[1] * (c[1] - r) + n[2] * (c[2] - z) + side > 0.0, "{q:?}");
            }
        }
    }

    #[test]
    fn dump() {
        let Ok(path) = std::env::var("MF_DUMP") else { return };
        let down: f32 = std::env::var("MF_GEAR").map_or(1.0, |v| v.parse().unwrap());
        let kind = std::env::var("MF_JET").unwrap_or_default();
        let craft = Craft::ALL.into_iter().find(|c| c.frame().key == kind).unwrap_or_default();
        // How it stands in a pull, a roll and a turn, such as MF_SWING=15,0,0.
        let way: Vec<f32> = std::env::var("MF_SWING").map_or(vec![0.0; 3], |v| v.split(',').map(|v| v.parse().unwrap()).collect());
        let way = [way[0], way[1], way[2]];
        let mut all = if down < -1.0 { burst(&super::super::effects::balls(9, -down)) } else if down < 0.0 { canopy(1.0) } else { craft.shape().to_vec() };
        for q in &mut all {
            if let Some(s) = craft.swung(q.limb, way) {
                q.corners = q.corners.map(|p| {
                    let off = s.turned(std::array::from_fn(|i| f64::from(p[i] - s.about[i])));
                    std::array::from_fn(|i| off[i] as f32 + s.about[i])
                });
            }
        }
        all.extend(craft.gear(0.4, down.max(0.0)));
        if std::env::var("MF_BRAKES").is_ok() {
            all.extend(super::super::su57::brakes(1.0, 3.0));
        }
        all.extend(flames(&craft.frame().look, craft.thrust(way), 1.0, std::env::var("MF_DRY").is_err(), 3.0));
        // One of its missiles, and nothing else: MF_MISSILE=0 the last to go.
        if let Ok(n) = std::env::var("MF_MISSILE") {
            all = craft.missile(n.parse().unwrap(), 3.0);
        }
        let text: String = all
            .iter()
            .map(|q| {
                let nums: Vec<String> = q.corners.iter().flatten().chain(&q.uv).map(f32::to_string).collect();
                format!("{} {} {:?}\n", nums.join(" "), q.tint, q.part)
            })
            .collect();
        std::fs::write(path, text).unwrap();
    }
}
