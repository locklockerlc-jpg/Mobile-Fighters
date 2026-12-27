//! What the shapes of jets are put together from: hulls between rings of points, thin surfaces,
//! round nozzles, bubbles of glass. Each piece takes its paint from its place on the jet's drawings,
//! which its own tools/paint_*.py lays out the same way. Blocks, as in src/model.rs. No game types.

use super::model::{Limb, P, Part, Sheet};
use std::f32::consts::{PI, TAU};

/// The height of a jet's middle, from which heights on it count.
pub const AXIS: f32 = 1.75;
const SHEET: f32 = 1024.0;

/// A rectangle of the sheet, in its pixels: left, top, right, bottom.
pub type Patch = [f32; 4];

/// Plain ones, where the F-22's sheet has them too: every jet's wheels are painted from the same.
pub const DARK: Patch = [700.0, 900.0, 740.0, 940.0];
pub const WHITE: Patch = [820.0, 900.0, 860.0, 940.0];

/// Where a jet's nose is ahead of its middle, and where on its sheet the long drawings of its body
/// are, which run down it: from above and from below by their middles, and the sides on their sides,
/// their upper edges to the right on the left one and to the left on the right one. Of those, where
/// one begins and how far under the axis, and where the other and how far above.
///
/// A jet too long for that has them lying, the nose to the left, with so many texels for a block
/// across as `lying` says: from above and from below again by their middles, how far down those are,
/// and the sides by their upper edges, how far down and how far above the axis.
pub struct Plan {
    pub nose: f32,
    pub texels: f32,
    pub top: f32,
    pub bottom: f32,
    pub left: [f32; 2],
    pub right: [f32; 2],
    pub lying: Option<f32>,
}

#[derive(Clone, Copy)]
enum View {
    Top,
    Bottom,
    Left,
    Right,
}

impl Plan {
    fn pixel(&self, view: View, p: P) -> [f32; 2] {
        let (down, up) = (6.0 + (self.nose - p[2]) * self.texels, p[1] - AXIS);
        if let Some(texels) = self.lying {
            let across = match view {
                View::Top => self.top + p[0] * texels,
                View::Bottom => self.bottom - p[0] * texels,
                View::Left => self.left[0] + (self.left[1] - up) * texels,
                View::Right => self.right[0] + (self.right[1] - up) * texels,
            };
            return [down, across];
        }
        match view {
            View::Top => [self.top - p[0] * self.texels, down],
            View::Bottom => [self.bottom + p[0] * self.texels, down],
            View::Left => [self.left[0] + (up + self.left[1]) * self.texels, down],
            View::Right => [self.right[0] + (self.right[1] - up) * self.texels, down],
        }
    }
}

/// A place on a patch, by how far across and down it is.
pub fn within(p: Patch, [a, b]: [f32; 2], [c, d]: [f32; 2]) -> Patch {
    [p[0] + (p[2] - p[0]) * a, p[1] + (p[3] - p[1]) * c, p[0] + (p[2] - p[0]) * b, p[1] + (p[3] - p[1]) * d]
}

fn normal([a, b, c, d]: [P; 4]) -> P {
    let sub = |p: P, q: P| -> P { std::array::from_fn(|i| p[i] - q[i]) };
    let (u, v) = (sub(c, a), sub(d, b));
    [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
}

/// A ring about a middle so far across and above the axis: wide and high, and square by `n`, 2 being
/// round. `along` says how far behind the `nose` each of its points is.
pub fn ring<const N: usize>(nose: f32, x: f32, y: f32, [wide, high]: [f32; 2], n: f32, along: impl Fn(P) -> f32) -> [P; N] {
    std::array::from_fn(|i| {
        let (s, c) = (i as f32 / N as f32 * TAU).sin_cos();
        let round = |v: f32| v.abs().powf(2.0 / n).copysign(v);
        // From the top round by the left.
        let p = [x + wide * round(s), AXIS + y + high * round(c), 0.0];
        [p[0], p[1], nose - along(p)]
    })
}

/// The `n`th of `long` steps along a smooth curve through `through`.
fn curve<const M: usize>(through: &[[f32; M]], n: usize, long: usize) -> [f32; M] {
    let last = through.len() as i32 - 1;
    let t = n as f32 / long as f32 * last as f32;
    let i = (t as usize).min(last as usize - 1);
    let f = t - i as f32;
    let h = |k: i32| through[(i as i32 + k).clamp(0, last) as usize];
    std::array::from_fn(|k| {
        let (a, b, c, d) = (h(-1)[k], h(0)[k], h(1)[k], h(2)[k]);
        b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)))
    })
}

/// A shape in the making.
pub struct Kit {
    pub sheet: Sheet,
    plan: &'static Plan,
}

impl Kit {
    pub fn new(plan: &'static Plan) -> Self {
        Self { sheet: Sheet::default(), plan }
    }

    pub fn patch(&mut self, on: Patch, corners: [P; 4], tint: u32, part: Part, limb: Limb) {
        self.sheet.add(on.map(|v| v.clamp(1.0, SHEET - 1.0) * 16.0 / SHEET), corners, tint, part, limb);
    }

    /// A piece of the skin with the paint of its place, from whichever side it faces most.
    pub fn skin(&mut self, corners: [P; 4]) {
        let n = normal(corners);
        let long = n.iter().map(|v| v * v).sum::<f32>().sqrt();
        if long < 1.0e-4 {
            return;
        }
        let view = match () {
            () if n[1] > 0.5 * long => View::Top,
            () if n[1] < -0.5 * long => View::Bottom,
            () if n[0] > 0.0 => View::Left,
            () => View::Right,
        };
        // A patch runs down with the first two corners, and so along the jet unless that lies.
        let [a, b, c, d] = corners;
        let corners = if self.plan.lying.is_some() { [d, a, b, c] } else { corners };
        let [a, b, c, d] = corners.map(|p| self.plan.pixel(view, p));
        let on = [(a[0] + b[0]) / 2.0, (a[1] + d[1]) / 2.0, (c[0] + d[0]) / 2.0, (b[1] + c[1]) / 2.0];
        self.patch(on, corners, 0xFFFFFF, Part::Body, Limb::Still);
    }

    /// A hull between rings of points from the nose back. Each ring goes from the top round the left
    /// side to the bottom, and with `closed` on up the other side, or else that is its mirror image.
    pub fn hull<const N: usize>(&mut self, rings: &[[P; N]], closed: bool) {
        for pair in rings.windows(2) {
            let (f, b) = (pair[0], pair[1]);
            for i in 0..if closed { N } else { N - 1 } {
                let j = (i + 1) % N;
                // Where the edge runs out aslant, the straight cut paint only fits short pieces.
                let slant = (b[i][0] - f[i][0]).abs().max((b[j][0] - f[j][0]).abs());
                let cuts = if closed || slant < 0.16 || f[i][0].min(f[j][0]) < 0.6 { 1 } else { (slant / 0.15).ceil() as usize };
                let at = |n: usize, k: usize| -> P { std::array::from_fn(|c| f[k][c] + (b[k][c] - f[k][c]) * n as f32 / cuts as f32) };
                for n in 0..cuts {
                    let q = [at(n, j), at(n + 1, j), at(n + 1, i), at(n, i)];
                    self.skin(q);
                    if !closed {
                        let [a, b, c, d] = q.map(|p| [-p[0], p[1], p[2]]);
                        self.skin([d, c, b, a]);
                    }
                }
            }
        }
    }

    /// The same on both sides of the jet.
    pub fn pair<const N: usize>(&mut self, rings: &[[P; N]]) {
        self.hull(rings, true);
        // Mirrored it would go round the other way.
        let other: Vec<[P; N]> =
            rings.iter().map(|r| std::array::from_fn(|i| { let p = r[(N - i) % N]; [-p[0], p[1], p[2]] })).collect();
        self.hull(&other, true);
    }

    /// A flat surface on both sides, between chords from its root to its tip: across, leading edge
    /// and trailing edge, in blocks. `rise` gives its height across. Its paint is laid out straight,
    /// for the left and the right one from above, then from below. `limb` says what each piece moves
    /// with, by its place across, along, and which side it is on, 0 being the left.
    pub fn plane(
        &mut self,
        chords: &[[f32; 3]],
        rise: impl Fn(f32) -> f32,
        thick: [f32; 2],
        on: &[Patch; 4],
        limb: impl Fn(usize, usize, usize) -> Limb,
        cuts: &[[f32; 2]],
    ) {
        let (root, tip) = (chords[0][0], chords[chords.len() - 1][0]);
        let part = |x: f32| (x - root) / (tip - root);
        for (which, side) in [1.0f32, -1.0].into_iter().enumerate() {
            for (across, pair) in chords.windows(2).enumerate() {
                for (along, cut) in cuts.windows(2).enumerate() {
                    for (face, up) in [1.0f32, -1.0].into_iter().enumerate() {
                        let at = |c: [f32; 3], [back, full]: [f32; 2]| -> P {
                            let fat = thick[0] + (thick[1] - thick[0]) * part(c[0]);
                            [side * c[0], AXIS + rise(c[0]) + up * fat * full, self.plan.nose - c[1] - (c[2] - c[1]) * back]
                        };
                        let [inner, outer] = [pair[0], pair[1]].map(|c| [at(c, cut[0]), at(c, cut[1])]);
                        let (a, b) = (part(pair[0][0]), part(pair[1][0]));
                        let down = [cut[0][0], cut[1][0]];
                        let on = on[face * 2 + which];
                        // The left wing's tip is to the left from above, and to the right from below.
                        let (corners, on) = if side * up > 0.0 {
                            ([outer[0], outer[1], inner[1], inner[0]], within(on, [1.0 - b, 1.0 - a], down))
                        } else {
                            ([inner[0], inner[1], outer[1], outer[0]], within(on, [a, b], down))
                        };
                        self.patch(on, corners, 0xFFFFFF, Part::Body, limb(across, along, which));
                    }
                }
            }
        }
    }

    /// An upright surface, from its top down: heights above the axis, leading edge and trailing edge.
    /// `out` gives how far to the left it is at a height, `thick` half its thickness. Its paint is laid
    /// out straight, for its left and its right face. `limb` goes by the place along.
    pub fn blade(&mut self, chords: &[[f32; 3]], out: impl Fn(f32) -> f32, thick: impl Fn(f32) -> f32, on: [Patch; 2], limb: impl Fn(usize, usize) -> Limb, cuts: &[[f32; 2]]) {
        let (top, foot) = (chords[0][0], chords[chords.len() - 1][0]);
        let part = |up: f32| (top - up) / (top - foot);
        for (row, pair) in chords.windows(2).enumerate() {
            for (along, cut) in cuts.windows(2).enumerate() {
                for (which, face) in [1.0f32, -1.0].into_iter().enumerate() {
                    let at = |c: [f32; 3], [back, full]: [f32; 2]| -> P { [out(c[0]) + face * thick(c[0]) * full, AXIS + c[0], self.plan.nose - c[1] - (c[2] - c[1]) * back] };
                    let down = [part(pair[0][0]), part(pair[1][0])];
                    let (a, b) = (cut[0], cut[1]);
                    // Seen from the left the nose is to the left.
                    let (corners, on) = if which == 0 {
                        ([at(pair[0], a), at(pair[1], a), at(pair[1], b), at(pair[0], b)], within(on[0], [a[0], b[0]], down))
                    } else {
                        ([at(pair[0], b), at(pair[1], b), at(pair[1], a), at(pair[0], a)], within(on[1], [1.0 - b[0], 1.0 - a[0]], down))
                    };
                    self.patch(on, corners, 0xFFFFFF, Part::Body, limb(row, along));
                }
            }
        }
    }

    /// A round nozzle of `N` petals that ends in teeth `tooth` long: blocks from the nose and radius of
    /// its rings. Each half of it takes the whole of the patch `petals`, whose foot is for the teeth.
    pub fn nozzle<const N: usize>(&mut self, [x, y]: [f32; 2], rings: &[[f32; 2]], tooth: f32, petals: Patch, limb: Limb) {
        let nose = self.plan.nose;
        let hoop = |along: f32, r: f32| -> [P; N] { ring(nose, x, y, [r, r], 2.0, move |_| along) };
        let (first, [end, r]) = (rings[0][0], rings[rings.len() - 1]);
        let long = end - first;
        for pair in rings.windows(2) {
            let (f, b) = (hoop(pair[0][0], pair[0][1]), hoop(pair[1][0], pair[1][1]));
            let down = [pair[0][0], pair[1][0]].map(|a| (a - first) / long * 0.9);
            for i in 0..N {
                let j = (i + 1) % N;
                // A petal to each side of it, and again on the other half.
                let a = (i % (N / 2)) as f32 / (N / 2) as f32;
                self.patch(within(petals, [a, a + 2.0 / N as f32], down), [f[j], b[j], b[i], f[i]], 0xFFFFFF, Part::Nozzle, limb);
            }
        }
        // The petals end in teeth.
        let (edge, tips) = (hoop(end, r), hoop(end + tooth, r - 0.035));
        let (lip, deep) = (hoop(end + 0.005, r - 0.022), hoop(end - 1.05, 0.30));
        for i in 0..N {
            let j = (i + 1) % N;
            let tip: P = std::array::from_fn(|n| (tips[i][n] + tips[j][n]) / 2.0);
            for q in [[edge[j], tip, tip, edge[i]], [edge[i], tip, tip, edge[j]]] {
                self.patch(within(petals, [0.02, 0.10], [0.92, 1.0]), q, 0xFFFFFF, Part::Nozzle, limb);
            }
            // The inside: walls that the fire lights, and the fire at their end.
            self.patch(WHITE, [lip[j], deep[j], deep[i], lip[i]], 0xFFFFFF, Part::Throat, limb);
        }
        for i in 1..=N / 2 {
            self.patch(WHITE, [deep[i - 1], deep[i], deep[N - i], deep[(N - i + 1) % N]], 0xFFFFFF, Part::Glow, limb);
        }
    }

    /// A canopy, one smooth bubble through `hoops`: blocks from the nose, half its width, and its height
    /// above the axis. It stands on a sill at that height, in so many pieces along and across.
    pub fn bubble(&mut self, hoops: &[[f32; 3]], sill: f32, [long, round]: [usize; 2], glass: Patch) {
        let nose = self.plan.nose;
        let at = |n: usize, i: usize| -> P {
            let [back, wide, high] = curve(hoops, n, long);
            let (sin, cos) = (i as f32 / round as f32 * PI).sin_cos();
            [wide.max(0.02) * cos, AXIS + sill + (high - sill) * sin.max(0.0).powf(0.85), nose - back]
        };
        for n in 0..long {
            // Down the patch from the front to the back, and across it from sill to sill.
            let down = [n, n + 1].map(|n| n as f32 / long as f32);
            for i in 0..round {
                let across = [i as f32 / round as f32, (i + 1) as f32 / round as f32];
                let (f, b) = ([at(n, i), at(n, i + 1)], [at(n + 1, i), at(n + 1, i + 1)]);
                self.patch(within(glass, across, down), [f[0], b[0], b[1], f[1]], 0xFFFFFF, Part::Body, Limb::Still);
            }
        }
    }

    /// A ball, or its upper half.
    pub fn ball(&mut self, at: P, r: f32, on: Patch, tint: u32, whole: bool) {
        const SIDES: usize = 8;
        let rows = if whole { 4 } else { 2 };
        let p = |n: usize, i: usize| -> P {
            let (out, up) = (n as f32 / 4.0 * PI).sin_cos();
            let (s, c) = (i as f32 / SIDES as f32 * TAU).sin_cos();
            let out = out.max(0.02);
            [at[0] + s * out * r, at[1] + up * r, at[2] + c * out * r]
        };
        for n in 0..rows {
            for i in 0..SIDES {
                self.patch(on, [p(n, i), p(n + 1, i), p(n + 1, i + 1), p(n, i + 1)], tint, Part::Body, Limb::Still);
            }
        }
    }
}
