//! The F-16's shape, laid out from drawings of it from above, below, the front and the side: 15 by
//! 10 metres with the missiles on its wing tips, at 12.4 blocks long. As with the F-22's
//! (src/model.rs), nose along +z, left wing along +x, wheels at y = 0, and each quad takes its texels
//! from its place on the sheet (tools/paint_f16.py). No game types.

use super::{
    craft::Swing,
    kit::{self, AXIS, DARK, Kit, Patch, Plan, WHITE, within},
    model::{self, Limb, P, Part, Quad, Sheet},
};

/// How far ahead of the entity the nose is. Places along the jet are blocks back from it.
const NOSE: f32 = 7.0;

/// Middle and half size of each box, as in src/hitbox.rs.
pub const BOXES: [[super::hitbox::P; 2]; 28] = [
    // Nose, cockpit, the body with the intake under it, and the engine.
    [[0.000, 1.550, 6.150], [0.300, 0.260, 0.850]],
    [[0.000, 1.720, 4.150], [0.540, 0.380, 1.150]],
    [[0.000, 1.420, 1.900], [0.640, 0.520, 1.700]],
    [[0.000, 1.590, -1.600], [0.660, 0.700, 1.900]],
    [[0.000, 1.720, -4.200], [0.520, 0.520, 0.850]],
    // The canopy and the spine.
    [[0.000, 2.340, 3.700], [0.340, 0.340, 1.250]],
    [[0.000, 2.200, 0.500], [0.420, 0.140, 2.000]],
    // The strakes, and the shelves the tail is on.
    [[0.850, 1.760, 1.300], [0.320, 0.120, 1.500]],
    [[-0.850, 1.760, 1.300], [0.320, 0.120, 1.500]],
    [[0.740, 1.740, -3.300], [0.150, 0.110, 1.350]],
    [[-0.740, 1.740, -3.300], [0.150, 0.110, 1.350]],
    // Wings, in three steps out to the tip, and what hangs there.
    [[1.600, 1.750, -0.550], [0.480, 0.110, 1.400]],
    [[-1.600, 1.750, -0.550], [0.480, 0.110, 1.400]],
    [[2.520, 1.750, -0.950], [0.440, 0.100, 1.000]],
    [[-2.520, 1.750, -0.950], [0.440, 0.100, 1.000]],
    [[3.420, 1.750, -1.300], [0.460, 0.090, 0.650]],
    [[-3.420, 1.750, -1.300], [0.460, 0.090, 0.650]],
    [[4.030, 1.750, -0.800], [0.110, 0.110, 1.550]],
    [[-4.030, 1.750, -0.800], [0.110, 0.110, 1.550]],
    // Tailplanes.
    [[1.600, 1.640, -4.150], [0.720, 0.140, 0.700]],
    [[-1.600, 1.640, -4.150], [0.720, 0.140, 0.700]],
    // The fin, and what it stands on.
    [[0.000, 2.750, -3.750], [0.100, 0.500, 1.150]],
    [[0.000, 3.850, -4.750], [0.080, 0.620, 0.700]],
    // The two small fins below.
    [[0.000, 0.740, -2.250], [0.560, 0.200, 0.450]],
    // What hangs under the wings.
    [[2.605, 1.190, -0.430], [0.440, 0.230, 1.630]],
    [[-2.605, 1.190, -0.430], [0.440, 0.230, 1.630]],
    [[3.360, 1.530, -0.860], [0.120, 0.110, 1.240]],
    [[-3.360, 1.530, -0.860], [0.120, 0.110, 1.240]],
];

/// The points that feel for blocks as the jet moves, as in src/hitbox.rs.
pub const PROBES: [super::hitbox::P; 14] = [
    [0.00, 1.50, 7.30],
    [4.03, 1.75, 0.70],
    [-4.03, 1.75, 0.70],
    [3.85, 1.75, -1.90],
    [-3.85, 1.75, -1.90],
    [2.95, 1.75, -0.16],
    [-2.95, 1.75, -0.16],
    [2.10, 1.75, 0.56],
    [-2.10, 1.75, 0.56],
    [1.15, 1.75, 1.35],
    [-1.15, 1.75, 1.35],
    [2.30, 1.50, -4.70],
    [-2.30, 1.50, -4.70],
    [0.00, 4.45, -5.00],
];

// ------------------------------------------------------------------------------------- the sheet

/// Where the drawings of the body are on the sheet. tools/paint_f16.py has the same, and the same
/// rectangles.
const PLAN: Plan = Plan { nose: NOSE, texels: 72.0, top: 92.0, bottom: 272.0, left: [364.0, 0.92], right: [492.0, 0.80], lying: None };

const WINGS: [Patch; 4] =
    [[622.0, 6.0, 818.0, 236.0], [822.0, 6.0, 1018.0, 236.0], [622.0, 240.0, 818.0, 470.0], [822.0, 240.0, 1018.0, 470.0]];
const TAILS: [Patch; 4] =
    [[622.0, 474.0, 768.0, 600.0], [772.0, 474.0, 918.0, 600.0], [622.0, 604.0, 768.0, 730.0], [772.0, 604.0, 918.0, 730.0]];
/// The small fins below, from the left and from the right.
const KEELS: [Patch; 2] = [[922.0, 474.0, 1018.0, 600.0], [922.0, 604.0, 1018.0, 730.0]];
/// The fin, from the left and from the right.
const FINS: [Patch; 2] = [[622.0, 734.0, 818.0, 886.0], [822.0, 734.0, 1018.0, 886.0]];
const PETALS: Patch = [6.0, 900.0, 206.0, 1018.0];
const GLASS: Patch = [212.0, 900.0, 372.0, 1018.0];
const DUCT: Patch = [378.0, 900.0, 506.0, 1018.0];
/// The skins of what hangs under it: slim missiles, fat ones, and the pod with the camera.
const STORES: [Patch; 3] = [[512.0, 900.0, 566.0, 1018.0], [570.0, 900.0, 624.0, 1018.0], [628.0, 900.0, 682.0, 1018.0]];
/// The grey of its underside, and the glass of its eyes.
const GREY: Patch = [880.0, 900.0, 920.0, 940.0];

// ------------------------------------------------------------------------------------- the shape

/// The upper body: blocks from the nose, half width of its round part and out to the edge of the
/// strake, then heights from the axis: the top, the shoulder, that edge, the underside there and the
/// belly.
const BODY: [[f32; 8]; 21] = [
    [0.00, 0.010, 0.012, -0.236, -0.244, -0.247, -0.250, -0.258],
    [0.22, 0.082, 0.084, -0.148, -0.205, -0.222, -0.238, -0.292],
    [0.60, 0.190, 0.194, 0.006, -0.120, -0.160, -0.200, -0.338],
    [1.05, 0.306, 0.312, 0.138, -0.060, -0.118, -0.170, -0.376],
    [1.48, 0.392, 0.402, 0.246, -0.010, -0.080, -0.145, -0.392],
    [2.03, 0.450, 0.480, 0.350, 0.050, -0.040, -0.120, -0.388],
    [2.60, 0.484, 0.570, 0.420, 0.090, -0.014, -0.100, -0.378],
    [3.20, 0.508, 0.685, 0.450, 0.115, 0.000, -0.088, -0.370],
    [3.80, 0.524, 0.810, 0.470, 0.135, 0.000, -0.085, -0.370],
    [4.40, 0.538, 0.935, 0.540, 0.155, 0.000, -0.085, -0.370],
    [4.80, 0.545, 1.015, 0.630, 0.165, 0.000, -0.085, -0.372],
    [5.30, 0.552, 1.100, 0.612, 0.175, 0.000, -0.085, -0.375],
    [5.67, 0.560, 1.170, 0.588, 0.182, 0.000, -0.085, -0.380],
    [6.50, 0.570, 1.170, 0.556, 0.190, 0.000, -0.085, -0.390],
    [7.60, 0.574, 1.130, 0.545, 0.190, 0.000, -0.085, -0.400],
    [8.60, 0.570, 1.080, 0.545, 0.180, 0.000, -0.080, -0.400],
    [8.95, 0.566, 0.960, 0.545, 0.172, 0.000, -0.075, -0.400],
    [9.20, 0.562, 0.890, 0.545, 0.166, 0.000, -0.070, -0.400],
    [10.10, 0.545, 0.880, 0.540, 0.140, 0.000, -0.060, -0.400],
    [10.70, 0.515, 0.872, 0.510, 0.100, 0.000, -0.050, -0.390],
    [10.98, 0.450, 0.868, 0.420, 0.070, 0.000, -0.040, -0.320],
];
/// The shelves beside the engine go on from there: blocks from the nose, how far across their middles
/// are, and half their width and height.
const SHELF: [[f32; 4]; 4] = [[10.90, 0.640, 0.226, 0.074], [11.20, 0.650, 0.216, 0.056], [11.56, 0.656, 0.206, 0.024], [11.62, 0.656, 0.200, 0.008]];

/// Whether a place is well inside the body, where nothing of what is there can be seen.
fn hidden(p: P) -> bool {
    let along = NOSE - p[2];
    let Some(n) = BODY.windows(2).position(|w| (w[0][0]..=w[1][0]).contains(&along)) else { return false };
    let t = (along - BODY[n][0]) / (BODY[n + 1][0] - BODY[n][0]);
    let ring = body(std::array::from_fn(|i| BODY[n][i] + (BODY[n + 1][i] - BODY[n][i]) * t));
    // Below the skin's upper half and above its lower one.
    let at = |half: &[P]| {
        half.windows(2).find_map(|w| {
            let (a, b) = if w[0][0] <= w[1][0] { (w[0], w[1]) } else { (w[1], w[0]) };
            let x = p[0].abs();
            (a[0]..=b[0]).contains(&x).then(|| a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]).max(1.0e-6))
        })
    };
    at(&ring[..6]).zip(at(&ring[5..])).is_some_and(|(top, belly)| p[1] < top - 0.02 && p[1] > belly + 0.02)
}

fn body([along, round, wide, top, shoulder, edge, under, belly]: [f32; 8]) -> [P; 11] {
    let p = |x: f32, up: f32| [x, AXIS + up, NOSE - along];
    let out = |by: f32| round + (wide - round) * by;
    let (tall, deep) = (top - shoulder, under - belly);
    [
        p(0.0, top),
        p(round * 0.46, top - tall * 0.115),
        p(round * 0.82, top - tall * 0.44),
        p(round, shoulder),
        // The body runs out into the wing in a hollow curve.
        p(out(0.36), edge + (shoulder - edge) * 0.46),
        p(wide, edge),
        p(out(0.45), edge + (under - edge) * 0.62),
        p(round * 0.985, under),
        p(round * 0.82, under - deep * 0.58),
        p(round * 0.46, under - deep * 0.90),
        p(0.0, belly),
    ]
}

/// The intake under the cockpit, the belly behind it and the engine in the end: blocks from the nose,
/// top, bottom, half width, and how square it is, 2 being round.
const TRUNK: [[f32; 5]; 13] = [
    [3.52, -0.432, -0.842, 0.585, 2.7],
    [3.66, -0.424, -0.860, 0.610, 2.8],
    [4.10, -0.404, -0.872, 0.634, 2.9],
    [4.70, -0.350, -0.876, 0.648, 3.0],
    [5.60, -0.100, -0.876, 0.656, 3.0],
    [6.80, 0.180, -0.872, 0.658, 2.9],
    [8.00, 0.360, -0.860, 0.656, 2.7],
    [9.00, 0.460, -0.826, 0.646, 2.5],
    [9.80, 0.505, -0.764, 0.624, 2.3],
    [10.35, 0.512, -0.694, 0.594, 2.12],
    [10.80, 0.496, -0.620, 0.556, 2.0],
    [11.20, 0.452, -0.556, 0.504, 2.0],
    [11.40, 0.428, -0.528, 0.478, 2.0],
];
const TRUNK_SIDES: usize = 20;

/// The engine's middle above the axis, and the rings of its nozzle: blocks from the nose, and radius.
const JET: f32 = -0.05;
const NOZZLE: [[f32; 2]; 5] = [[11.36, 0.462], [11.44, 0.490], [11.62, 0.488], [11.88, 0.430], [12.06, 0.372]];
const PETALS_ROUND: usize = 16;

/// The wing's chords, root to tip: across, leading edge, trailing edge. Swept 40 degrees in front and
/// straight behind.
const WING: [[f32; 3]; 8] = [
    [0.850, 5.401, 8.950],
    [1.250, 5.737, 8.950],
    [1.750, 6.157, 8.950],
    [2.250, 6.576, 8.950],
    [2.750, 6.996, 8.950],
    [3.120, 7.306, 8.950],
    [3.500, 7.625, 8.950],
    [3.870, 7.936, 8.950],
];
/// Across the wing: the flap along its leading edge, two parts that stand still, and the one behind,
/// which is flap and aileron in one.
const CUTS: [[f32; 2]; 5] = [[0.0, 0.0], [0.15, 0.74], [0.42, 1.0], [0.785, 0.52], [1.0, 0.0]];
/// The strips of the wing that have the one behind, from the root.
const FLAPS: usize = 5;
const TAIL: [[f32; 3]; 6] =
    [[0.880, 9.890, 11.880], [1.240, 10.200, 11.880], [1.600, 10.514, 11.880], [1.960, 10.828, 11.880], [2.150, 10.994, 11.880], [2.364, 11.180, 11.730]];

/// The fin and the ridge ahead of it, from the top down: heights, leading edge, trailing edge.
const FIN: [[f32; 3]; 9] = [
    [2.720, 11.430, 12.330],
    [2.600, 11.300, 12.290],
    [2.200, 10.890, 12.130],
    [1.800, 10.478, 11.970],
    [1.400, 10.066, 11.810],
    [1.000, 9.655, 11.650],
    [0.800, 9.300, 11.570],
    [0.640, 8.600, 11.500],
    [0.500, 7.700, 11.440],
];
const FIN_CUTS: [[f32; 2]; 5] = [[0.0, 0.0], [0.12, 0.80], [0.40, 1.0], [0.72, 0.66], [1.0, 0.0]];
/// The rows of the fin that have the rudder.
const RUDDER: std::ops::Range<usize> = 1..5;
const KEEL: [[f32; 3]; 3] = [[-0.700, 8.660, 9.760], [-0.960, 8.810, 9.730], [-1.210, 8.960, 9.700]];

/// The canopy, one smooth bubble: blocks from the nose, half its width, and its height above the axis.
const HOOPS: [[f32; 3]; 8] =
    [[1.93, 0.030, 0.310], [2.30, 0.235, 0.545], [2.72, 0.345, 0.775], [3.15, 0.392, 0.905], [3.62, 0.400, 0.950], [4.10, 0.372, 0.900], [4.58, 0.285, 0.790], [5.02, 0.150, 0.655]];

/// What hangs under it, in pairs, left and right: how far across and above the axis, where its nose
/// is, and which kind. The last ones are let go first. As on the real one's drawing: slim missiles on
/// the wing tips, smaller ones next to them, and two pairs of big ones for the ground.
pub const STORES_AT: [([f32; 3], Store); 4] = [
    ([4.040, 0.000, 6.230], Store::Slim),
    ([3.360, -0.235, 6.620], Store::Small),
    ([2.880, -0.590, 5.800], Store::Fat),
    ([2.330, -0.590, 5.800], Store::Fat),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Store {
    Slim,
    Small,
    Fat,
}

impl Store {
    /// Its rings: blocks from its nose, and radius. Then its fins: where they begin and end, and how
    /// far out they reach.
    fn shape(self) -> (&'static [[f32; 2]], [[f32; 3]; 2]) {
        match self {
            Self::Slim => (&[[0.0, 0.008], [0.10, 0.034], [0.42, 0.076], [3.12, 0.076]], [[1.42, 1.86, 0.225], [2.66, 3.08, 0.235]]),
            Self::Small => (&[[0.0, 0.012], [0.07, 0.036], [0.20, 0.054], [2.48, 0.054]], [[0.26, 0.42, 0.135], [2.06, 2.46, 0.190]]),
            Self::Fat => (&[[0.0, 0.010], [0.22, 0.085], [0.62, 0.162], [2.60, 0.166], [3.26, 0.096]], [[1.10, 2.30, 0.225], [2.78, 3.22, 0.310]]),
        }
    }
}

pub fn jet() -> Vec<Quad> {
    let mut k = Kit::new(&PLAN);
    k.hull(&BODY.map(body), false);
    let first = k.sheet.0.len();
    trunk(&mut k);
    let mut n = 0;
    k.sheet.0.retain(|q| {
        n += 1;
        n <= first || !q.corners.iter().all(|p| hidden(*p))
    });
    k.pair::<8>(&SHELF.map(|[along, x, w, h]| ring(x, 0.0, [w, h], 3.0, move |_| along)));
    k.nozzle::<PETALS_ROUND>([0.0, JET], &NOZZLE, 0.030, PETALS, Limb::NozzleLeft);
    planes(&mut k);
    fins(&mut k);
    hinges(&mut k);
    k.bubble(&HOOPS, 0.26, [15, 10], GLASS);
    feelers(&mut k);
    hung(&mut k);
    for q in k.sheet.0.iter_mut().filter(|q| q.part == Part::Gear) {
        q.part = Part::Body;
    }
    k.sheet.0
}

/// A ring about a place on it.
fn ring<const N: usize>(x: f32, y: f32, size: [f32; 2], n: f32, along: impl Fn(P) -> f32) -> [P; N] {
    kit::ring(NOSE, x, y, size, n, along)
}

/// The intake with its lip, the way in, and the body that goes on from there to the engine.
fn trunk(k: &mut Kit) {
    const N: usize = TRUNK_SIDES;
    // Its upper lip is a little ahead of the lower.
    let lip = |p: P| ((-0.43 - (p[1] - AXIS)) / 0.41).clamp(0.0, 1.0) * 0.13;
    let hull: Vec<[P; N]> = TRUNK
        .iter()
        .map(|&[along, top, bottom, wide, n]| {
            // Its top is hollow, like a smile, where the nose is over it.
            let sag = (1.0 - (along - 3.52) / 1.4).clamp(0.0, 1.0) * 0.055;
            let first = f32::from(u8::from(along < 3.7));
            ring::<N>(0.0, (top + bottom) / 2.0, [wide, (top - bottom) / 2.0], n, move |p| along + lip(p) * first).map(|p| {
                let up = p[1] - AXIS > (top + bottom) / 2.0;
                [p[0], p[1] + if up { sag * ((p[0] / wide).powi(2) - 0.45) } else { 0.0 }, p[2]]
            })
        })
        .collect();
    k.hull(&hull, true);
    // The way in, dark, and the first of the engine's blades at the end.
    let lips = hull[0];
    let mid = AXIS + (TRUNK[0][1] + TRUNK[0][2]) / 2.0;
    let deep = lips.map(|p| [p[0] * 0.80, mid + (p[1] - mid) * 0.78, NOSE - 4.75]);
    let rim = lips.map(|p| [p[0] * 0.955, mid + (p[1] - mid) * 0.935, p[2] - 0.012]);
    for i in 0..N {
        let j = (i + 1) % N;
        k.patch(GREY, [lips[i], rim[i], rim[j], lips[j]], 0xE8ECF0, Part::Body, Limb::Still);
        let on = within(DUCT, [i as f32 / N as f32, (i + 1) as f32 / N as f32], [0.0, 0.8]);
        k.patch(on, [rim[i], deep[i], deep[j], rim[j]], 0xFFFFFF, Part::Body, Limb::Still);
    }
    for i in 1..=N / 2 {
        k.patch(DARK, [deep[(N - i + 1) % N], deep[N - i], deep[i], deep[i - 1]], 0x9098A0, Part::Body, Limb::Still);
    }
    // The plate that keeps the nose's slow air out of it.
    for side in [1.0f32, -1.0] {
        let p = |x: f32, up: f32, along: f32| [side * x, AXIS + up, NOSE - along];
        let q = [p(0.05, -0.360, 3.50), p(0.05, -0.450, 3.56), p(0.09, -0.450, 4.60), p(0.09, -0.350, 4.60)];
        k.patch(DARK, if side > 0.0 { q } else { [q[3], q[2], q[1], q[0]] }, 0xC8D0D8, Part::Body, Limb::Still);
    }
}

fn planes(k: &mut Kit) {
    k.plane(&WING, |_| 0.0, [0.078, 0.022], &WINGS, |across, along, side| match along {
        0 => [Limb::VaneLeft, Limb::VaneRight][side],
        3 if across < FLAPS => [Limb::FlapLeft, Limb::FlapRight][side],
        _ => Limb::Still,
    }, &CUTS);
    k.plane(&TAIL, sinks, [0.060, 0.018], &TAILS, |_, _, side| [Limb::TailLeft, Limb::TailRight][side], &[[0.0, 0.0], [0.38, 1.0], [1.0, 0.0]]);
}

/// Rods in the hinges, so that nothing shows through where a part is turned.
fn hinges(k: &mut Kit) {
    let at = |x: f32, up: f32, along: f32| [x, AXIS + up, NOSE - along];
    let foot = |[up, front, end]: [f32; 3]| at(0.0, up, front + (end - front) * FIN_CUTS[3][0]);
    k.sheet.bar(foot(FIN[RUDDER.start]), foot(FIN[RUDDER.end]), 0.030, 0x4A5157);
    for side in [1.0f32, -1.0] {
        for (from, to, back, r) in [(1, 4, CUTS[1][0], 0.040), (4, 7, CUTS[1][0], 0.022), (1, 3, CUTS[3][0], 0.032), (3, FLAPS, CUTS[3][0], 0.020)] {
            let end = |[x, front, end]: [f32; 3]| at(side * x, 0.0, front + (end - front) * back);
            k.sheet.bar(end(WING[from]), end(WING[to]), r, 0x5C646B);
        }
    }
}

/// How far the tailplanes go down towards their tips: ten degrees.
fn sinks(x: f32) -> f32 {
    (0.880 - x) * 0.176
}

fn fins(k: &mut Kit) {
    let thick = |up: f32| 0.018 + (2.72 - up) * 0.030;
    k.blade(&FIN, |_| 0.0, thick, FINS, |row, along| if along == 3 && RUDDER.contains(&row) { Limb::FinLeft } else { Limb::Still }, &FIN_CUTS);
    // The cut at its top, and what listens there, ahead and behind.
    for half in [[0, 1], [1, 2], [2, 3], [3, 4]] {
        let p = |n: usize, side: f32| -> P {
            let [back, full] = FIN_CUTS[n];
            [side * thick(2.72) * full, AXIS + 2.72, NOSE - 11.43 - 0.90 * back]
        };
        k.patch(DARK, [p(half[0], 1.0), p(half[1], 1.0), p(half[1], -1.0), p(half[0], -1.0)], 0xD8DCE0, Part::Body, Limb::Still);
    }
    tube(k, 0.0, 2.55, &[[11.20, 0.008], [11.34, 0.040], [11.60, 0.046], [11.90, 0.020]], DARK, 0xE0E4E8, Limb::Still);
    tube(k, 0.0, 2.63, &[[12.12, 0.030], [12.34, 0.046], [12.47, 0.034], [12.50, 0.006]], DARK, 0xE0E4E8, Limb::Still);
    // The housing at the rudder's foot, with the brake parachute and more ears in it.
    let housing: Vec<[P; 8]> = [[9.60, 0.70, 0.030, 0.080], [10.30, 0.72, 0.100, 0.160], [11.60, 0.74, 0.125, 0.165], [12.10, 0.75, 0.115, 0.140], [12.22, 0.75, 0.085, 0.100]]
        .map(|[along, y, w, h]| ring(0.0, y, [w, h], 2.6, move |_| along))
        .to_vec();
    k.hull(&housing, true);
    let end = housing[4];
    for i in 1..=4 {
        k.patch(DARK, [end[i - 1], end[i], end[8 - i], end[(9 - i) % 8]], 0xC0C8D0, Part::Body, Limb::Still);
    }
    tube(k, 0.0, 0.75, &[[12.20, 0.040], [12.40, 0.034], [12.41, 0.004]], DARK, 0xFFFFFF, Limb::Still);
    // The small fins below, which lean out.
    for side in [1.0f32, -1.0] {
        let out = |up: f32| side * (0.400 + (-0.70 - up) * 0.27);
        k.blade(&KEEL, out, |up| 0.014 + (up + 1.21) * 0.030, KEELS, |_, _| Limb::Still, &[[0.0, 0.0], [0.35, 1.0], [1.0, 0.0]]);
    }
}

/// A round thing in one paint: blocks from the nose and radius of its rings, so far across and above
/// the axis.
fn tube(k: &mut Kit, x: f32, y: f32, rings: &[[f32; 2]], on: Patch, tint: u32, limb: Limb) {
    const N: usize = 6;
    round::<N>(k, x, y, rings, on, tint, limb);
}

fn round<const N: usize>(k: &mut Kit, x: f32, y: f32, rings: &[[f32; 2]], on: Patch, tint: u32, limb: Limb) {
    let long = rings[rings.len() - 1][0] - rings[0][0];
    for pair in rings.windows(2) {
        let [f, b]: [[P; N]; 2] = [pair[0], pair[1]].map(|[along, r]| ring(x, y, [r, r], 2.0, move |_| along));
        let down = [pair[0][0], pair[1][0]].map(|a| (a - rings[0][0]) / long);
        for i in 0..N {
            let j = (i + 1) % N;
            k.patch(within(on, [i as f32 / N as f32, (i + 1) as f32 / N as f32], down), [f[j], b[j], b[i], f[i]], tint, Part::Body, limb);
        }
    }
}

/// The probe on the nose and those beside it, the row of blades ahead of the canopy, and the antennas.
fn feelers(k: &mut Kit) {
    let at = |x: f32, up: f32, along: f32| [x, AXIS + up, NOSE - along];
    k.sheet.bar(at(0.0, -0.247, -0.44), at(0.0, -0.247, 0.05), 0.011, 0x8E959C);
    k.sheet.bar(at(0.0, -0.247, -0.12), at(0.0, -0.247, 0.05), 0.020, 0x6E757C);
    for side in [1.0f32, -1.0] {
        k.sheet.bar(at(side * 0.33, -0.10, 1.22), at(side * 0.42, -0.10, 1.12), 0.012, 0x9CA2A8);
    }
    for x in [-0.105f32, -0.035, 0.035, 0.105] {
        k.sheet.both([at(x, 0.36, 1.70), at(x, 0.27, 1.62), at(x, 0.29, 1.76), at(x, 0.36, 1.77)], 0x3C4248);
    }
    // One on the spine, one under the intake.
    k.sheet.both([at(0.0, 0.73, 7.30), at(0.0, 0.53, 7.02), at(0.0, 0.53, 7.30), at(0.0, 0.73, 7.38)], 0x4A5158);
    k.sheet.both([at(0.0, -1.00, 6.52), at(0.0, -0.86, 6.25), at(0.0, -0.86, 6.52), at(0.0, -1.00, 6.60)], 0x4A5158);
    // The light on the spine behind the canopy, and those on the intake.
    k.ball(at(0.0, 0.550, 6.60), 0.050, WHITE, 0xF4F4F0, false);
}

/// What it carries: the rails and pylons, which stay, and on them what is let go; and the pod with
/// the camera, under the intake on the right.
fn hung(k: &mut Kit) {
    for side in [1.0f32, -1.0] {
        // Rails at the wing's tips.
        let rail: [[P; 6]; 4] = [[6.78, 0.012], [6.98, 0.050], [8.92, 0.050], [9.06, 0.020]].map(|[along, r]| ring(side * 3.905, 0.0, [r, r * 0.9], 3.0, move |_| along));
        for pair in rail.windows(2) {
            for i in 0..6 {
                let j = (i + 1) % 6;
                k.patch(GREY, [pair[0][j], pair[1][j], pair[1][i], pair[0][i]], 0xD4D8DC, Part::Body, Limb::Still);
            }
        }
        let cuts = [[0.0, 0.0], [0.14, 1.0], [0.80, 1.0], [1.0, 0.0]];
        for (x, foot, front, back, wide) in [(3.360, -0.170, 7.20, 8.80, 0.022), (2.605, -0.400, 6.50, 8.60, 0.042)] {
            let chords = [[-0.020, front + 0.32, back], [foot, front, back - 0.14]];
            k.blade(&chords, |_| side * x, |_| wide, [GREY; 2], |_, _| Limb::Still, &cuts);
        }
        // The rack under the inner one, with an arm to either side.
        tube(k, side * 2.605, -0.430, &[[6.62, 0.010], [6.74, 0.060], [8.36, 0.060], [8.46, 0.012]], GREY, 0xB4BABF, Limb::Still);
        for along in [6.98, 8.02] {
            for (x, inner) in [(2.330, 2.58), (2.880, 2.63)] {
                k.sheet.bar([side * inner, AXIS - 0.43, NOSE - along], [side * x, AXIS - 0.48, NOSE - along], 0.032, 0x8E959C);
            }
        }
    }
    for (n, &([x, up, along], kind)) in STORES_AT.iter().enumerate() {
        for (which, side) in [1.0f32, -1.0].into_iter().enumerate() {
            store(k, [side * x, up, along], kind, Limb::Store((n * 2 + which) as u8));
        }
    }
    // The pod: a ball of glass that looks about, and a body with fins for its heat.
    let (x, up) = (-0.600, -0.990);
    tube(k, x, up, &[[3.92, 0.020], [3.98, 0.100], [4.12, 0.138], [5.62, 0.138], [5.78, 0.060], [5.80, 0.006]], STORES[2], 0xFFFFFF, Limb::Still);
    k.blade(&[[-0.780, 4.30, 5.40], [-0.880, 4.24, 5.46]], |_| x, |_| 0.030, [GREY; 2], |_, _| Limb::Still, &[[0.0, 0.0], [0.15, 1.0], [0.85, 1.0], [1.0, 0.0]]);
}

/// One missile, its fins crossed aslant.
fn store(k: &mut Kit, [x, up, along]: P, kind: Store, limb: Limb) {
    let (rings, fins) = kind.shape();
    let on = STORES[usize::from(kind == Store::Fat)];
    let rings: Vec<[f32; 2]> = rings.iter().map(|[back, r]| [along + back, *r]).collect();
    round::<8>(k, x, up, &rings, on, 0xFFFFFF, limb);
    // Its motor's end.
    let [end, r] = rings[rings.len() - 1];
    let back: [P; 8] = ring(x, up, [r, r], 2.0, |_| end);
    for [a, b, c, d] in [[0, 1, 2, 3], [0, 3, 4, 7], [7, 4, 5, 6]] {
        k.patch(DARK, [back[a], back[b], back[c], back[d]], 0x807870, Part::Body, limb);
    }
    let r = rings.iter().map(|r| r[1]).fold(0.0, f32::max) * 0.7;
    let first = k.sheet.0.len();
    for [front, back, out] in fins {
        for turn in 0..4 {
            let (s, c) = ((turn as f32 + 0.5) * std::f32::consts::FRAC_PI_2).sin_cos();
            let p = |out: f32, back: f32| [x + c * out, AXIS + up + s * out, NOSE - along - back];
            k.sheet.both([p(out, front + (back - front) * 0.62), p(r, front), p(r, back), p(out, back)], if kind == Store::Fat { 0x454B50 } else { 0x9EA5AB });
        }
    }
    for q in &mut k.sheet.0[first..] {
        q.limb = limb;
    }
}

/// How far ahead of its middle a missile's nose is.
const HALF: f32 = 1.62;

/// Where the `n`th missile hangs, from the middle of the jet on the ground to its own.
pub fn rail(n: u8) -> Option<[f64; 3]> {
    let ([x, up, along], _) = STORES_AT.get(usize::from(n / 2))?;
    let side = if n % 2 == 0 { 1.0 } else { -1.0 };
    Some([side * x, AXIS + up, NOSE - along - HALF].map(f64::from))
}

/// The same one in flight, about its own middle, nose ahead, its motor burning.
pub fn missile(n: u8, time: f32) -> Vec<Quad> {
    let kind = STORES_AT[usize::from(n / 2).min(STORES_AT.len() - 1)].1;
    let mut k = Kit::new(&PLAN);
    store(&mut k, [0.0, -AXIS, NOSE - HALF], kind, Limb::Still);
    let [end, r] = *kind.shape().0.last().expect("its end");
    model::motor(&mut k.sheet, HALF - end, r * 0.85, time);
    k.sheet.0
}

// ------------------------------------------------------------------------------- what moves on it

/// How its parts stand in a pull up, a roll to the right and a turn of the nose to the left, in degrees.
/// Its one nozzle stands still.
pub fn swung(limb: Limb, [pull, roll, turn]: [f32; 3]) -> Option<Swing> {
    let at = |x: f32, up: f32, along: f32| [x, AXIS + up, NOSE - along];
    let side = if matches!(limb, Limb::TailRight | Limb::VaneRight | Limb::FlapRight) { -1.0 } else { 1.0 };
    let line = |a: P, b: P| {
        let d: P = std::array::from_fn(|i| b[i] - a[i]);
        let long = d.iter().map(|v| v * v).sum::<f32>().sqrt();
        d.map(|v| v / long)
    };
    // Where a wing's piece is hung: along the chord so far back, always from the right to the left.
    let hinge = |back: f32| {
        let [a, b] = [WING[0], WING[WING.len() - 1]].map(|[x, front, end]| at(side * x, 0.0, front + (end - front) * back));
        (if side > 0.0 { line(a, b) } else { line(b, a) }, a)
    };
    let (axis, angle, most, about) = match limb {
        // Each tailplane turns as a whole, about a stalk square to the body.
        Limb::TailLeft | Limb::TailRight => (line(at(0.0, 0.0, 0.0), at(0.985, -0.173 * side, 0.0)), pull * 1.1 - side * roll * 0.8, 25.0, at(side * 0.88, 0.0, 11.02)),
        // The rudder.
        Limb::FinLeft => {
            let foot = |[up, front, end]: [f32; 3]| at(0.0, up, front + (end - front) * 0.72);
            (line(foot(FIN[RUDDER.end]), foot(FIN[RUDDER.start])), turn * 1.4 + roll * 0.4, 24.0, foot(FIN[RUDDER.end]))
        }
        // Along the leading edge, down as the nose comes up.
        Limb::VaneLeft | Limb::VaneRight => {
            let (axis, about) = hinge(CUTS[1][0]);
            (axis, pull.clamp(-1.0, 14.0) * 1.2, 20.0, about)
        }
        // Behind, the one down and the other up in a roll.
        Limb::FlapLeft | Limb::FlapRight => {
            let (axis, about) = hinge(CUTS[3][0]);
            (axis, pull * 0.25 - side * roll * 1.3, 20.0, about)
        }
        _ => return None,
    };
    Some(Swing { axis, angle: angle.clamp(-most, most), about })
}

/// The landing gear, its wheels turned by `spin` radians: one small wheel behind the intake's lip, and
/// two big ones that lean out from the belly. `down` is 1 with the gear out and 0 folded away: the nose
/// leg swings back, the others forward.
pub fn gear(spin: f32, down: f32) -> Vec<Quad> {
    const PAINT: u32 = 0xE4E8EB;
    const CHROME: u32 = 0xB4BBC4;
    let mut s = Sheet::default();
    let fold = (1.0 - down) * 1.55;
    let (z, r) = (NOSE - 4.02, 0.205f32);
    s.wheel(0.0, z, r, 0.150, spin * TYRE / r);
    // A fork on one side only, and the leg, which leans back.
    s.bar([-0.02, r, z], [0.120, r, z], 0.030, CHROME);
    s.bar([0.120, r - 0.02, z], [0.100, 0.52, z - 0.06], 0.030, PAINT);
    s.bar([0.110, 0.49, z - 0.05], [0.0, 0.56, z - 0.08], 0.040, PAINT);
    s.bar([0.0, 0.50, z - 0.06], [0.0, 1.02, z - 0.22], 0.050, PAINT);
    s.bar([0.0, 0.62, z - 0.10], [0.0, 0.98, z - 0.78], 0.026, PAINT);
    s.bar([-0.05, 0.70, z + 0.02], [0.05, 0.70, z + 0.02], 0.045, 0xF6F2E0);
    s.door(0.215, [z - 0.95, z - 0.05], [0.58, 0.92], 0.05);
    s.swing(0, [1, 2], [1.18, z + 0.05], fold);
    for side in [1.0f32, -1.0] {
        let first = s.0.len();
        let (x, z, r) = (side * 1.030, NOSE - 7.44, TYRE);
        let foot = [x - side * 0.150, r + 0.02, z];
        let top = [side * 0.400, 1.00, z + 0.44];
        let mid = |t: f32| -> P { std::array::from_fn(|i| foot[i] + (top[i] - foot[i]) * t) };
        s.wheel(x, z, r, 0.225, spin);
        s.bar([x - side * 0.190, r, z], [x + side * 0.02, r, z], 0.048, CHROME);
        s.bar(foot, mid(0.45), 0.042, CHROME);
        s.bar(mid(0.36), top, 0.066, PAINT);
        // The brace straight across and the one that runs back.
        s.bar(mid(0.24), [side * 0.340, 0.95, z + 0.02], 0.034, PAINT);
        s.bar(mid(0.30), [side * 0.420, 0.96, z - 0.42], 0.028, PAINT);
        s.door(side * 0.600, [z - 0.20, z + 0.95], [0.62, 0.98], side * 0.16);
        s.swing(first, [1, 2], [1.38, z - 0.05], -fold);
        // They draw in under the belly on the way.
        for p in s.0[first..].iter_mut().flat_map(|q| &mut q.corners) {
            p[0] = side * (0.34 + (p[0] * side - 0.34) * (0.16 + 0.84 * down));
        }
    }
    s.0
}

/// The radius of its main wheels.
pub const TYRE: f32 = 0.30;
