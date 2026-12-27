//! The SR-71's shape, laid out from a drawing of it from above, below, the front and the side: 32.7 by
//! 16.9 metres, at 27.6 blocks long the biggest by far. As with the F-22's (src/model.rs), nose along
//! +z, left wing along +x, wheels at y = 0, and each quad takes its texels from its place on the sheet
//! (tools/paint_sr71.py). No game types.

use super::{
    craft::Swing,
    kit::{self, AXIS, DARK, Kit, Patch, Plan, WHITE, within},
    model::{Limb, P, Part, Quad, Sheet},
};
use std::f32::consts::TAU;

/// How far ahead of the entity the nose is: that is over the main wheels, far back, as its weight is.
/// Places along the jet are blocks back from it.
const NOSE: f32 = 16.6;

/// Middle and half size of each box, as in src/hitbox.rs.
pub const BOXES: [[super::hitbox::P; 2]; 26] = [
    // The nose, the flat body with its edges, and the round one on it.
    [[0.000, 1.560, 17.200], [0.060, 0.080, 0.600]],
    [[0.000, 1.660, 15.850], [0.400, 0.300, 0.800]],
    [[0.000, 1.600, 14.150], [0.950, 0.260, 0.950]],
    [[0.000, 1.740, 14.150], [0.500, 0.560, 0.950]],
    [[0.000, 1.660, 8.300], [1.400, 0.220, 4.900]],
    [[0.000, 1.980, 8.300], [0.660, 0.800, 4.900]],
    [[0.000, 2.000, -2.250], [0.860, 0.760, 5.650]],
    [[0.000, 2.150, -9.450], [0.360, 0.380, 1.550]],
    // The wings between the engines.
    [[1.250, 1.750, -3.100], [0.410, 0.190, 6.300]],
    [[-1.250, 1.750, -3.100], [0.410, 0.190, 6.300]],
    [[2.100, 1.750, -3.650], [0.450, 0.170, 5.650]],
    [[-2.100, 1.750, -3.650], [0.450, 0.170, 5.650]],
    // The engines and their spikes.
    [[3.390, 2.000, -3.140], [0.800, 0.880, 5.240]],
    [[-3.390, 2.000, -3.140], [0.800, 0.880, 5.240]],
    [[3.280, 1.690, 3.050], [0.240, 0.260, 0.950]],
    [[-3.280, 1.690, 3.050], [0.240, 0.260, 0.950]],
    // Outside them.
    [[4.600, 1.760, -4.000], [0.420, 0.170, 4.600]],
    [[-4.600, 1.760, -4.000], [0.420, 0.170, 4.600]],
    [[5.500, 1.750, -6.200], [0.500, 0.110, 2.200]],
    [[-5.500, 1.750, -6.200], [0.500, 0.110, 2.200]],
    [[6.450, 1.750, -6.950], [0.480, 0.090, 1.150]],
    [[-6.450, 1.750, -6.950], [0.480, 0.090, 1.150]],
    // The fins, which lean in.
    [[3.230, 3.350, -6.500], [0.200, 0.480, 2.100]],
    [[-3.230, 3.350, -6.500], [0.200, 0.480, 2.100]],
    [[2.980, 4.380, -6.900], [0.220, 0.560, 1.500]],
    [[-2.980, 4.380, -6.900], [0.220, 0.560, 1.500]],
];

/// The points that feel for blocks as the jet moves, as in src/hitbox.rs.
pub const PROBES: [super::hitbox::P; 20] = [
    [0.00, 1.57, 17.30],
    [1.40, 1.65, 9.00],
    [-1.40, 1.65, 9.00],
    [2.15, 1.75, 1.95],
    [-2.15, 1.75, 1.95],
    [3.05, 1.62, 3.70],
    [-3.05, 1.62, 3.70],
    [3.95, 1.80, 1.80],
    [-3.95, 1.80, 1.80],
    [4.85, 1.75, -1.20],
    [-4.85, 1.75, -1.20],
    [5.75, 1.75, -4.70],
    [-5.75, 1.75, -4.70],
    [6.65, 1.75, -6.40],
    [-6.65, 1.75, -6.40],
    [6.95, 1.75, -7.50],
    [-6.95, 1.75, -7.50],
    [2.83, 4.90, -7.50],
    [-2.83, 4.90, -7.50],
    [0.00, 2.20, -11.00],
];

// ------------------------------------------------------------------------------------- the sheet

/// Where the drawings of the body are on the sheet, on which they lie: tools/paint_sr71.py has the
/// same, and the same rectangles. The sheet has four times the pixels of the others', which is more
/// than the game takes in one picture: it comes in quarters, so that nothing may lie across its middle.
const PLAN: Plan = Plan { nose: NOSE, texels: 36.6, top: 78.0, bottom: 226.0, left: [302.0, 1.16], right: [394.0, 1.16], lying: Some(48.0) };
/// The left half of the sheet above, its right half, and the same below.
pub const QUARTERS: [&str; 4] =
    ["mobile_fighters:entity/sr71_1", "mobile_fighters:entity/sr71_2", "mobile_fighters:entity/sr71_3", "mobile_fighters:entity/sr71_4"];
/// How far from the nose the middle of the sheet is.
const HALF: f32 = (512.0 - 6.0) / 36.6;

const INNERS: [Patch; 4] =
    [[6.0, 516.0, 92.0, 900.0], [96.0, 516.0, 182.0, 900.0], [186.0, 516.0, 272.0, 900.0], [276.0, 516.0, 362.0, 900.0]];
/// The skins of the engines, unrolled: from above, the way round to the right, begun at the top.
const NACELLES: [Patch; 2] = [[368.0, 516.0, 486.0, 900.0], [516.0, 516.0, 634.0, 900.0]];
const OUTERS: [Patch; 4] =
    [[640.0, 516.0, 748.0, 668.0], [752.0, 516.0, 860.0, 668.0], [640.0, 672.0, 748.0, 824.0], [752.0, 672.0, 860.0, 824.0]];
const FLAPS: [Patch; 4] =
    [[640.0, 956.0, 692.0, 1018.0], [696.0, 956.0, 748.0, 1018.0], [752.0, 956.0, 804.0, 1018.0], [808.0, 956.0, 860.0, 1018.0]];
/// The fins, from the left and from the right.
const FINS: [Patch; 2] = [[866.0, 516.0, 1018.0, 628.0], [866.0, 632.0, 1018.0, 744.0]];
const GLASS: Patch = [866.0, 748.0, 1018.0, 884.0];
const PETALS: Patch = [6.0, 906.0, 180.0, 1018.0];
const DUCT: Patch = [186.0, 906.0, 260.0, 1018.0];
const SPIKE: Patch = [266.0, 906.0, 340.0, 1018.0];
/// Its own dark skin, plain.
const SKIN: Patch = [880.0, 900.0, 920.0, 940.0];

// ------------------------------------------------------------------------------------- the shape

/// The body: blocks from the nose, half width of its round part and out to its sharp edge, then
/// heights from the axis: the top, the shoulder, that edge, the underside there and the belly.
const BODY: [[f32; 8]; 30] = [
    [0.00, 0.010, 0.012, -0.170, -0.176, -0.180, -0.184, -0.190],
    [0.25, 0.088, 0.195, -0.015, -0.110, -0.155, -0.190, -0.275],
    [0.76, 0.235, 0.508, 0.127, -0.040, -0.150, -0.220, -0.420],
    [1.27, 0.345, 0.703, 0.246, 0.020, -0.146, -0.235, -0.515],
    [1.78, 0.430, 0.856, 0.350, 0.062, -0.142, -0.243, -0.550],
    [2.29, 0.500, 0.990, 0.462, 0.092, -0.138, -0.247, -0.568],
    [2.80, 0.550, 1.110, 0.548, 0.112, -0.134, -0.248, -0.574],
    [3.31, 0.586, 1.195, 0.610, 0.126, -0.130, -0.248, -0.575],
    [3.81, 0.612, 1.280, 0.670, 0.138, -0.126, -0.247, -0.575],
    [4.32, 0.632, 1.347, 0.735, 0.147, -0.122, -0.246, -0.573],
    [4.83, 0.650, 1.398, 0.805, 0.154, -0.118, -0.244, -0.570],
    [5.40, 0.664, 1.420, 0.885, 0.160, -0.114, -0.242, -0.567],
    [6.00, 0.676, 1.432, 0.955, 0.165, -0.108, -0.240, -0.564],
    [6.80, 0.688, 1.432, 0.995, 0.170, -0.100, -0.238, -0.560],
    [8.60, 0.704, 1.432, 1.010, 0.177, -0.084, -0.232, -0.553],
    [10.80, 0.720, 1.432, 1.010, 0.186, -0.060, -0.224, -0.546],
    [13.18, 0.736, 1.432, 1.010, 0.200, -0.020, -0.210, -0.540],
    [HALF, 0.755, 1.313, 1.010, 0.208, 0.000, -0.200, -0.536],
    [15.00, 0.772, 1.150, 1.010, 0.214, 0.000, -0.190, -0.530],
    [17.00, 0.786, 1.080, 1.008, 0.218, 0.000, -0.180, -0.516],
    [19.40, 0.784, 1.060, 1.004, 0.220, 0.000, -0.172, -0.492],
    [21.60, 0.736, 0.980, 0.980, 0.224, 0.000, -0.160, -0.446],
    [23.40, 0.646, 0.850, 0.925, 0.234, 0.010, -0.140, -0.376],
    [24.80, 0.530, 0.690, 0.850, 0.254, 0.040, -0.110, -0.268],
    [25.68, 0.440, 0.540, 0.780, 0.280, 0.090, -0.055, -0.140],
    [26.20, 0.360, 0.410, 0.725, 0.312, 0.170, 0.040, -0.020],
    [26.69, 0.246, 0.262, 0.645, 0.350, 0.300, 0.190, 0.120],
    [27.20, 0.200, 0.206, 0.565, 0.385, 0.365, 0.300, 0.270],
    [27.56, 0.090, 0.092, 0.485, 0.420, 0.416, 0.405, 0.365],
    [27.66, 0.002, 0.002, 0.421, 0.420, 0.420, 0.420, 0.419],
];

fn body([along, round, wide, top, shoulder, edge, under, belly]: [f32; 8]) -> [P; 11] {
    let p = |x: f32, up: f32| [x, AXIS + up, NOSE - along];
    let out = |by: f32| round + (wide - round) * by;
    let (tall, deep) = (top - shoulder, under - belly);
    [
        p(0.0, top),
        p(round * 0.40, top - tall * 0.095),
        p(round * 0.76, top - tall * 0.38),
        p(round * 0.965, top - tall * 0.74),
        p(round * 1.02, shoulder),
        // The round body runs out to the sharp edge in a hollow curve.
        p(out(0.42), edge + (shoulder - edge) * 0.42),
        p(wide, edge),
        p(out(0.40), edge + (under - edge) * 0.74),
        p(round * 0.90, under - deep * 0.20),
        p(round * 0.52, under - deep * 0.72),
        p(0.0, belly),
    ]
}

/// The engines' housings: blocks from the nose, their middles across, half their width, top, bottom,
/// and how far out the edge goes that they have towards the outer wings.
const NACELLE: [[f32; 6]; 13] = [
    [14.50, 3.310, 0.640, 0.665, -0.605, 3.950],
    [14.60, 3.315, 0.705, 0.735, -0.655, 4.020],
    [14.90, 3.335, 0.765, 0.850, -0.690, 4.210],
    [15.35, 3.360, 0.812, 0.965, -0.700, 4.370],
    [16.20, 3.385, 0.840, 1.070, -0.700, 4.635],
    [17.00, 3.390, 0.845, 1.120, -0.690, 4.770],
    [18.30, 3.390, 0.845, 1.165, -0.670, 4.890],
    [19.90, 3.390, 0.845, 1.190, -0.640, 4.950],
    [21.30, 3.390, 0.845, 1.195, -0.610, 4.820],
    [22.46, 3.390, 0.840, 1.185, -0.580, 4.600],
    [22.98, 3.390, 0.830, 1.170, -0.560, 4.450],
    [23.50, 3.390, 0.805, 1.135, -0.525, 4.280],
    [23.96, 3.390, 0.785, 1.100, -0.500, 4.180],
];
/// The points of a ring about one: degrees from its top, the way round outside.
const ROUND: [f32; 18] = [0.0, 22.0, 44.0, 63.0, 80.0, 95.0, 105.0, 116.0, 132.0, 155.0, 180.0, 205.0, 228.0, 250.0, 270.0, 290.0, 312.0, 336.0];

/// The middle of the nozzles above the axis, and their rings: blocks from the nose, and radius.
const JET: f32 = 0.30;
const NOZZLE: [[f32; 2]; 5] = [[23.90, 0.735], [24.00, 0.762], [24.30, 0.765], [24.66, 0.738], [24.94, 0.700]];
const PETALS_ROUND: usize = 16;

/// The cones ahead of them, whose points are drawn in and down a little: blocks from the nose, middle
/// across and up, and radius.
const CONE: [[f32; 4]; 7] = [
    [12.45, 3.250, -0.170, 0.004],
    [12.90, 3.263, -0.127, 0.104],
    [13.45, 3.279, -0.074, 0.235],
    [14.00, 3.295, -0.022, 0.374],
    [14.50, 3.310, 0.026, 0.505],
    [14.85, 3.318, 0.036, 0.525],
    [15.50, 3.335, 0.045, 0.440],
];

/// The wing between body and engine, root to tip: across, leading edge, trailing edge, swept 60
/// degrees; and the one outside the engine, with its round tip, up to where its flap begins.
const INNER: [[f32; 3]; 9] = [
    [0.360, 11.077, 26.415],
    [0.800, 11.949, 26.308],
    [1.120, 12.582, 26.231],
    [1.430, 13.196, 26.156],
    [1.680, 13.691, 26.095],
    [1.940, 14.206, 26.032],
    [2.195, 14.711, 25.970],
    [2.400, 15.117, 25.302],
    [2.600, 15.513, 24.650],
];
const OUTER: [[f32; 3]; 12] = [
    [4.150, 18.379, HINGE],
    [4.550, 19.120, HINGE],
    [4.900, 19.768, HINGE],
    [5.200, 20.324, HINGE],
    [5.500, 20.879, HINGE],
    [5.800, 21.435, HINGE],
    [6.100, 21.990, HINGE],
    [6.350, 22.453, HINGE],
    [6.600, 22.916, HINGE],
    [6.800, 23.286, HINGE],
    [6.930, 23.530, HINGE],
    [7.030, 23.700, HINGE],
];
const FLAP: [[f32; 3]; 9] = [
    [4.170, HINGE, 24.830],
    [4.517, HINGE, 25.310],
    [4.900, HINGE, 25.200],
    [5.500, HINGE, 25.029],
    [6.100, HINGE, 24.858],
    [6.600, HINGE, 24.710],
    [6.800, HINGE, 24.535],
    [6.930, HINGE, 24.310],
    [7.030, HINGE, 23.980],
];
/// Where the outer flaps turn, straight across.
const HINGE: f32 = 23.73;
/// Across the inner wing: to its thickest and on to the flap, which is flap and aileron in one.
const CUTS: [[f32; 2]; 6] = [[0.0, 0.0], [0.045, 0.42], [0.20, 0.88], [0.55, 1.0], [FLAPS_AT, 0.30], [1.0, 0.0]];
const FLAPS_AT: f32 = 0.948;

/// A fin, from its top down: heights, leading edge, trailing edge. All of it turns but its foot.
const FIN: [[f32; 3]; 8] = [
    [3.200, 22.630, 24.760],
    [2.900, 22.350, 24.854],
    [2.600, 22.070, 24.949],
    [2.300, 21.790, 25.043],
    [1.960, 21.473, 25.150],
    [1.620, 21.156, 25.257],
    [1.420, 20.969, 25.320],
    [1.000, 20.577, 24.560],
];
const FIN_CUTS: [[f32; 2]; 5] = [[0.0, 0.0], [0.10, 0.66], [0.36, 1.0], [0.74, 0.66], [1.0, 0.0]];
/// The rows of it that turn, and how far back along it that is.
const TURNS: usize = 5;
const POST: f32 = 0.42;
/// How far to the left the left one is at a height: it leans in by fifteen degrees.
fn leans(up: f32) -> f32 {
    3.390 - (up - 1.10) * 0.268
}

/// The cockpits, one behind the other under one roof: blocks from the nose, half width, height above
/// the axis, and how it is shaped there: 0 where two flat panes meet in the middle, 1 with a roof over
/// the windows, 2 round as the body that it runs out into.
const ROOF: [[f32; 4]; 12] = [
    [2.72, 0.020, 0.520, 0.00],
    [2.98, 0.190, 0.680, 0.00],
    [3.22, 0.330, 0.850, 0.20],
    [3.48, 0.420, 0.990, 0.60],
    [3.80, 0.462, 1.035, 1.00],
    [4.20, 0.480, 1.062, 1.00],
    [4.70, 0.490, 1.074, 1.00],
    [5.15, 0.490, 1.072, 1.00],
    [5.55, 0.480, 1.062, 1.00],
    [5.95, 0.440, 1.045, 1.40],
    [6.30, 0.360, 1.025, 1.80],
    [6.70, 0.200, 1.002, 2.00],
];
const SILL: f32 = 0.420;

pub fn jet() -> Vec<Quad> {
    let mut k = Kit::new(&PLAN);
    k.hull(&BODY.map(body), false);
    engines(&mut k);
    planes(&mut k);
    fins(&mut k);
    roof(&mut k);
    feelers(&mut k);
    for q in k.sheet.0.iter_mut().filter(|q| q.part == Part::Gear) {
        q.part = Part::Body;
    }
    k.sheet.0
}

/// A ring about a place on it.
fn ring<const N: usize>(x: f32, y: f32, r: f32, along: f32) -> [P; N] {
    kit::ring(NOSE, x, y, [r, r], 2.0, move |_| along)
}

/// The housings with their edges, the cones, the way in round them, and the nozzles.
fn engines(k: &mut Kit) {
    const N: usize = ROUND.len();
    let hoop = |[along, x, wide, top, bottom, edge]: [f32; 6]| -> [P; N] {
        let (mid, high) = ((top + bottom) / 2.0, (top - bottom) / 2.0);
        std::array::from_fn(|i| {
            let (s, c) = ROUND[i].to_radians().sin_cos();
            let (px, up) = (x + wide * s, mid + high * c);
            // Outside, the skin is drawn out to an edge at the height of the wings.
            let (px, up) = match i {
                5 => (px + (edge - px).max(0.0) * 0.40, up * 0.62),
                6 => (px.max(edge), 0.0),
                7 => (px + (edge - px).max(0.0) * 0.40, up * 0.80),
                _ => (px, up),
            };
            [px, AXIS + up, NOSE - along]
        })
    };
    let hull = NACELLE.map(hoop);
    let long = NACELLE[N_LAST][0] - NACELLE[0][0];
    for (which, side) in [1.0f32, -1.0].into_iter().enumerate() {
        // Mirrored it would go round the other way.
        let turned = |r: &[P; N]| -> [P; N] {
            std::array::from_fn(|i| if side > 0.0 { r[i] } else { let p = r[(N - i) % N]; [-p[0], p[1], p[2]] })
        };
        let hull: Vec<[P; N]> = hull.iter().map(turned).collect();
        let around = |i: usize| [1.0 - (i + 1) as f32 / N as f32, 1.0 - i as f32 / N as f32];
        for (n, pair) in hull.windows(2).enumerate() {
            let down = [NACELLE[n][0], NACELLE[n + 1][0]].map(|a| (a - NACELLE[0][0]) / long);
            for i in 0..N {
                let j = (i + 1) % N;
                k.patch(within(NACELLES[which], around(i), down), [pair[0][j], pair[1][j], pair[1][i], pair[0][i]], 0xFFFFFF, Part::Body, Limb::Still);
            }
        }
        // The lip, the way in, and what is dark at its end.
        let lips = hull[0];
        let drawn = |to: [f32; 3], by: f32| lips.map(|p| [side * to[0] + (p[0] - side * NACELLE[0][1]) * by, AXIS + to[1] + (p[1] - AXIS - 0.03) * by, NOSE - to[2]]);
        let (rim, deep) = (drawn([3.310, 0.03, 14.52], 0.955), drawn([3.345, 0.05, 15.70], 0.86));
        for i in 0..N {
            let j = (i + 1) % N;
            k.patch(SKIN, [lips[i], rim[i], rim[j], lips[j]], 0xC8CCD4, Part::Body, Limb::Still);
            k.patch(within(DUCT, around(i), [0.0, 1.0]), [rim[i], deep[i], deep[j], rim[j]], 0xFFFFFF, Part::Body, Limb::Still);
        }
        for i in 1..=N / 2 {
            k.patch(DARK, [deep[(N - i + 1) % N], deep[N - i], deep[i], deep[i - 1]], 0x585C64, Part::Body, Limb::Still);
        }
        // The end of the housing, where the nozzle comes out of it.
        let end = hull[N_LAST];
        let foot: [P; N] = end.map(|p| [side * 3.390 + (p[0] - side * 3.390) * 0.90, AXIS + JET + (p[1] - AXIS - JET) * 0.90, p[2]]);
        for i in 0..N {
            let j = (i + 1) % N;
            k.patch(DARK, [end[j], foot[j], foot[i], end[i]], 0x9098A0, Part::Body, Limb::Still);
        }
        // The cone.
        const CONES: usize = 12;
        let cones: Vec<[P; CONES]> = CONE.map(|[along, x, y, r]| ring(side * x, y, r, along)).to_vec();
        for (n, pair) in cones.windows(2).enumerate() {
            let down = [n, n + 1].map(|n| (CONE[n][0] - CONE[0][0]) / (CONE[6][0] - CONE[0][0]));
            for i in 0..CONES {
                let j = (i + 1) % CONES;
                let across = [i as f32 / CONES as f32, (i + 1) as f32 / CONES as f32];
                k.patch(within(SPIKE, across, down), [pair[0][j], pair[1][j], pair[1][i], pair[0][i]], 0xFFFFFF, Part::Body, Limb::Still);
            }
        }
        let limb = if side > 0.0 { Limb::NozzleLeft } else { Limb::NozzleRight };
        k.nozzle::<PETALS_ROUND>([side * 3.390, JET], &NOZZLE, 0.045, PETALS, limb);
    }
}
const N_LAST: usize = NACELLE.len() - 1;

fn planes(k: &mut Kit) {
    let last = INNER.len() - 3;
    k.plane(&INNER, |_| 0.0, [0.205, 0.150], &INNERS, |across, along, side| {
        if along == CUTS.len() - 2 && across < last { [Limb::FlapLeft, Limb::FlapRight][side] } else { Limb::Still }
    }, &CUTS);
    // The outer one, and the flap behind it, as thick there as the wing ends.
    let thick = |x: f32| 0.130 - (x - 4.15) * 0.0375;
    k.plane(&OUTER, |_| 0.0, [thick(4.150), thick(7.030)], &OUTERS, |_, _, _| Limb::Still, &[[0.0, 0.0], [0.10, 0.50], [0.45, 1.0], [1.0, 0.62]]);
    k.plane(&FLAP, |_| 0.0, [thick(4.170), thick(7.030)], &FLAPS, |_, _, side| [Limb::TailLeft, Limb::TailRight][side], &[[0.0, 0.62], [1.0, 0.0]]);
    // Rods in the hinges, so that nothing shows through where a part is turned.
    let at = |x: f32, along: f32| [x, AXIS, NOSE - along];
    let hinge = |[x, front, end]: [f32; 3]| (x, front + (end - front) * FLAPS_AT);
    for side in [1.0f32, -1.0] {
        let ((a, front), (b, back)) = (hinge(INNER[0]), hinge(INNER[last]));
        k.sheet.bar(at(side * a, front), at(side * b, back), 0.045, 0x22252A);
        k.sheet.bar(at(side * 4.17, HINGE), at(side * 5.7, HINGE), 0.050, 0x22252A);
        k.sheet.bar(at(side * 5.7, HINGE), at(side * 6.9, HINGE), 0.026, 0x22252A);
    }
}

/// The fins: both faces of each are drawn alike, so that its number reads right from either side.
fn fins(k: &mut Kit) {
    let thick = |up: f32| 0.022 + (3.2 - up) * 0.036;
    for (which, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let limb = [Limb::FinLeft, Limb::FinRight][which];
        k.blade(&FIN, |up| side * leans(up), thick, FINS, |row, _| if row < TURNS { limb } else { Limb::Still }, &FIN_CUTS);
        // The cut at its top.
        for n in 0..FIN_CUTS.len() - 1 {
            let p = |n: usize, out: f32| -> P {
                let [back, full] = FIN_CUTS[n];
                [side * leans(3.2) + out * thick(3.2) * full, AXIS + 3.2, NOSE - FIN[0][1] - (FIN[0][2] - FIN[0][1]) * back]
            };
            k.patch(SKIN, [p(n, 1.0), p(n + 1, 1.0), p(n + 1, -1.0), p(n, -1.0)], 0xE0E4EA, Part::Body, limb);
        }
        // The post it turns on.
        let foot = |up: f32| [side * leans(up), AXIS + up, NOSE - post()];
        k.sheet.bar(foot(1.30), foot(1.95), 0.040, 0x22252A);
    }
}

/// Where the fins' posts are, back from the nose.
fn post() -> f32 {
    let [_, front, end] = FIN[TURNS];
    front + (end - front) * POST
}

fn roof(k: &mut Kit) {
    const N: usize = 9;
    // Half a section of each, from the sill up: across and up, of its width and height.
    const SHAPES: [[[f32; 2]; 5]; 3] = [
        [[1.0, 0.0], [0.80, 0.27], [0.56, 0.53], [0.28, 0.78], [0.0, 1.0]],
        [[1.0, 0.0], [0.90, 0.26], [0.70, 0.55], [0.30, 0.90], [0.0, 1.0]],
        [[1.0, 0.0], [0.94, 0.36], [0.76, 0.69], [0.42, 0.93], [0.0, 1.0]],
    ];
    let hoops: Vec<[P; N]> = ROOF
        .iter()
        .map(|&[along, wide, top, shape]| {
            let (from, to) = if shape < 1.0 { (0, shape) } else { (1, shape - 1.0) };
            std::array::from_fn(|i| {
                let n = i.min(N - 1 - i);
                let [x, up]: [f32; 2] = std::array::from_fn(|c| SHAPES[from][n][c] + (SHAPES[from + 1][n][c] - SHAPES[from][n][c]) * to);
                [if i < N / 2 { x } else { -x } * wide, AXIS + SILL + (top - SILL) * up, NOSE - along]
            })
        })
        .collect();
    let long = ROOF[ROOF.len() - 1][0] - ROOF[0][0];
    for (n, pair) in hoops.windows(2).enumerate() {
        let down = [ROOF[n][0], ROOF[n + 1][0]].map(|a| (a - ROOF[0][0]) / long);
        for i in 0..N - 1 {
            let across = [i as f32 / (N - 1) as f32, (i + 1) as f32 / (N - 1) as f32];
            k.patch(within(GLASS, across, down), [pair[0][i], pair[1][i], pair[1][i + 1], pair[0][i + 1]], 0xFFFFFF, Part::Body, Limb::Still);
        }
    }
}

/// The long probe on the nose, what listens under it, and the lights.
fn feelers(k: &mut Kit) {
    let at = |x: f32, up: f32, along: f32| [x, AXIS + up, NOSE - along];
    k.sheet.bar(at(0.0, -0.180, -1.15), at(0.0, -0.180, 0.10), 0.010, 0x5C626A);
    k.sheet.bar(at(0.0, -0.180, -0.42), at(0.0, -0.180, 0.10), 0.022, 0x33373D);
    // The small cross behind its tip that feels how the air comes in.
    k.sheet.bar(at(0.0, -0.180, -0.62), at(0.0, -0.265, -0.60), 0.008, 0x5C626A);
    for (x, along) in [(0.30f32, 4.9), (0.0, 9.4), (-0.30, 11.6)] {
        let up = if x == 0.0 { -0.55 } else { -0.50 };
        k.sheet.both([at(x, up - 0.17, along + 0.20), at(x, up, along), at(x, up, along + 0.34), at(x, up - 0.17, along + 0.34)], 0x2A2E33);
    }
    // The window for the stars behind the cockpits, and the flashing light under the belly.
    k.ball(at(0.0, 0.975, 6.86), 0.075, WHITE, 0x3E5A74, false);
    k.ball(at(0.0, -0.555, 15.8), 0.050, WHITE, 0xC23A30, true);
}

// ------------------------------------------------------------------------------- what moves on it

/// How its parts stand in a pull up, a roll to the right and a turn of the nose to the left, in degrees.
/// Its nozzles stand still. The flaps between the engines and those outside them move together.
pub fn swung(limb: Limb, [pull, roll, turn]: [f32; 3]) -> Option<Swing> {
    let at = |x: f32, up: f32, along: f32| [x, AXIS + up, NOSE - along];
    let side = if matches!(limb, Limb::TailRight | Limb::FlapRight | Limb::FinRight) { -1.0 } else { 1.0 };
    let line = |a: P, b: P| {
        let d: P = std::array::from_fn(|i| b[i] - a[i]);
        let long = d.iter().map(|v| v * v).sum::<f32>().sqrt();
        d.map(|v| v / long)
    };
    let (axis, angle, most, about) = match limb {
        // Always from the right to the left.
        Limb::FlapLeft | Limb::FlapRight => {
            let [a, b] = [0, INNER.len() - 3].map(|n| {
                let [x, front, end] = INNER[n];
                at(side * x, 0.0, front + (end - front) * FLAPS_AT)
            });
            (if side > 0.0 { line(a, b) } else { line(b, a) }, pull * 1.5 - side * roll * 1.1, 24.0, a)
        }
        Limb::TailLeft | Limb::TailRight => ([1.0, 0.0, 0.0], pull * 1.5 - side * roll * 1.6, 24.0, at(side * 5.0, 0.0, HINGE)),
        // The whole fin about its post, which leans with it.
        Limb::FinLeft | Limb::FinRight => {
            let foot = |up: f32| at(side * leans(up), up, post());
            (line(foot(1.4), foot(3.0)), turn * 1.8 + roll * 0.4, 20.0, foot(1.4))
        }
        _ => return None,
    };
    Some(Swing { axis, angle: angle.clamp(-most, most), about })
}

/// One tyre with bevelled shoulders, silver as they were against the heat, seen from the sides it
/// has in the open.
fn tyre(s: &mut Sheet, x: f32, z: f32, r: f32, wide: f32, spin: f32, open: [bool; 2]) {
    const N: usize = 12;
    let at = |out: f32, r1: f32, i: usize| -> P {
        let (sin, cos) = (i as f32 * TAU / N as f32 + spin).sin_cos();
        [x + out * wide, r + sin * r1, z + cos * r1]
    };
    for i in 0..N {
        let j = i + 1;
        s.quad_plain([at(0.36, r, i), at(0.36, r, j), at(-0.36, r, j), at(-0.36, r, i)], if i % 2 == 0 { 0x5A5E63 } else { 0x4C5055 });
        for (side, _) in [1.0f32, -1.0].into_iter().zip(open).filter(|(_, o)| *o) {
            for ([a, ra], [b, rb], tint) in [([0.36, 1.0], [0.50, 0.84], 0x777C82), ([0.50, 0.84], [0.40, 0.52], 0x8E9399), ([0.40, 0.52], [0.30, 0.04], if i % 3 == 0 { 0x6A7077 } else { 0xD6DADE })] {
                let q = [at(side * a, r * ra, i), at(side * b, r * rb, i), at(side * b, r * rb, j), at(side * a, r * ra, j)];
                s.quad_plain(if side < 0.0 { [q[3], q[2], q[1], q[0]] } else { q }, tint);
            }
        }
    }
}

/// The landing gear, its wheels turned by `spin` radians: two wheels under the nose, and three beside
/// one another on either side. `down` is 1 with the gear out and 0 folded away: the nose leg swings
/// ahead, the others in under the body.
pub fn gear(spin: f32, down: f32) -> Vec<Quad> {
    const PAINT: u32 = 0xDDE1E4;
    const CHROME: u32 = 0xB4BBC4;
    let mut s = Sheet::default();
    let fold = (1.0 - down) * 1.60;
    let (z, r) = (NOSE - 8.05, 0.265f32);
    for side in [1.0f32, -1.0] {
        tyre(&mut s, side * 0.165, z, r, 0.165, spin * TYRE / r, [true; 2]);
        s.door(side * 0.330, [z - 0.10, z + 1.30], [0.86, 1.22], side * 0.13);
        // The scissors that keep it straight.
        s.bar([side * 0.045, r + 0.06, z - 0.07], [side * 0.045, 0.66, z - 0.17], 0.018, CHROME);
        s.bar([side * 0.045, 0.66, z - 0.17], [side * 0.045, 0.86, z - 0.07], 0.018, CHROME);
    }
    s.bar([-0.165, r, z], [0.165, r, z], 0.040, CHROME);
    s.bar([0.0, r - 0.02, z], [0.0, 0.84, z + 0.02], 0.048, CHROME);
    s.bar([0.0, 0.78, z + 0.02], [0.0, 1.36, z + 0.04], 0.075, PAINT);
    s.bar([0.0, 0.88, z + 0.02], [0.0, 1.30, z - 0.72], 0.034, PAINT);
    s.bar([-0.07, 0.98, z + 0.09], [0.07, 0.98, z + 0.09], 0.055, 0xF6F2E0);
    s.swing(0, [1, 2], [1.36, z + 0.04], fold);
    for side in [1.0f32, -1.0] {
        let first = s.0.len();
        let (x, z, r) = (side * WHEELS[0], NOSE - WHEELS[1], TYRE);
        for (n, out) in [(0, 0.245f32), (1, 0.0), (2, -0.245)] {
            tyre(&mut s, x + out, z, r, 0.215, spin, [n == 0, n == 2]);
        }
        s.bar([x - 0.340, r, z], [x + 0.340, r, z], 0.050, CHROME);
        // The leg comes down between the tyres and the engine, with its braces.
        s.bar([x, r + 0.02, z], [x + side * 0.01, 0.92, z + 0.02], 0.066, CHROME);
        s.bar([x + side * 0.01, 0.84, z + 0.02], [x + side * 0.02, 1.64, z + 0.05], 0.100, PAINT);
        s.bar([x, 0.92, z + 0.02], [x - side * 0.78, 1.52, z + 0.02], 0.044, PAINT);
        s.bar([x, 0.96, z + 0.02], [x, 1.60, z + 0.86], 0.040, PAINT);
        s.bar([x + side * 0.02, r + 0.10, z - 0.09], [x + side * 0.02, 0.72, z - 0.22], 0.020, CHROME);
        s.bar([x + side * 0.02, 0.72, z - 0.22], [x + side * 0.02, 0.98, z - 0.09], 0.020, CHROME);
        s.door(x + side * 0.30, [z - 0.42, z + 0.42], [0.92, 1.58], side * 0.04);
        s.door(side * 0.78, [z - 0.52, z + 0.52], [0.78, 1.26], -side * 0.06);
        s.swing(first, [0, 1], [side * (WHEELS[0] + 0.02), 1.62], -side * fold);
    }
    s.0
}

/// The radius of its main wheels, and where they are: across, and back from the nose.
pub const TYRE: f32 = 0.30;
const WHEELS: [f32; 2] = [2.02, 17.60];

/// The one big brake parachute, out of its back between the fins, `open` from 0 to 1, swaying with
/// the time in ticks.
pub fn brakes(open: f32, time: f32) -> Vec<Quad> {
    const GORES: usize = 16;
    let mut s = Sheet::default();
    let from: P = [0.0, AXIS + 0.98, NOSE - 21.2];
    let wide = 0.10 + 0.90 * open;
    let sway = |k: f32| (time * 0.17 * k).sin() * 0.22;
    let mid = [sway(1.0), AXIS + 1.55 + sway(1.37), NOSE - 26.0 - 6.6 * open];
    // Out from the middle and back, from the rim to the crown, which has a hole in it.
    let rings = [[2.70, 0.0], [2.62, -0.80], [2.10, -1.62], [1.20, -2.14], [0.34, -2.32]];
    let at = |[out, back]: [f32; 2], i: usize| -> P {
        let (sin, cos) = (i as f32 * TAU / GORES as f32).sin_cos();
        [mid[0] + out * wide * cos, mid[1] + out * wide * sin, mid[2] + back]
    };
    for i in 0..GORES {
        for (n, pair) in rings.windows(2).enumerate() {
            // Orange and white by turns, and a slot between its rings.
            let tint = if (i / 2 + n / 3) % 2 == 0 { 0xF07A28 } else { 0xF4F2EC };
            s.both([at(pair[1], i), at(pair[0], i), at(pair[0], i + 1), at(pair[1], i + 1)], tint);
        }
        if i % 2 == 0 {
            s.bar(from, at(rings[0], i), 0.016, 0xE8E8E4);
        }
    }
    s.0
}
