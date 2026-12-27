//! The Su-57's shape, laid out from a drawing of it from above, below and the side: 20.1 by 14.1
//! metres, at 17 blocks long. As with the F-22's (src/model.rs), nose along +z, left wing along +x,
//! wheels at y = 0, and each quad takes its texels from its place on the sheet (tools/paint_su57.py).
//! No game types.

use super::{
    craft::Swing,
    kit::{self, AXIS, DARK, Kit, Patch, Plan, WHITE, within},
    model::{self, Limb, P, Part, Quad, Sheet},
};
use std::f32::consts::TAU;

/// How far ahead of the entity the nose is. Places along the jet are blocks back from it.
const NOSE: f32 = 9.4;

/// Middle and half size of each box, as in src/hitbox.rs.
pub const BOXES: [[super::hitbox::P; 2]; 30] = [
    // Nose, body, the tail's sting.
    [[0.000, 1.520, 8.500], [0.330, 0.300, 0.900]],
    [[0.000, 1.560, 6.250], [0.700, 0.500, 1.350]],
    [[0.000, 1.720, 3.850], [0.960, 0.560, 1.050]],
    [[0.000, 1.820, -0.850], [1.700, 0.460, 3.650]],
    [[0.000, 1.780, -5.450], [0.560, 0.320, 0.950]],
    [[0.000, 1.820, -6.950], [0.220, 0.200, 0.550]],
    // The canopy, and the spine behind it.
    [[0.000, 2.400, 5.750], [0.440, 0.340, 1.250]],
    [[0.000, 2.330, 3.350], [0.420, 0.300, 1.150]],
    // Engines and intakes.
    [[1.160, 1.480, -1.000], [0.540, 0.530, 3.500]],
    [[-1.160, 1.480, -1.000], [0.540, 0.530, 3.500]],
    [[1.160, 1.720, -5.300], [0.480, 0.480, 0.800]],
    [[-1.160, 1.720, -5.300], [0.480, 0.480, 0.800]],
    // The strakes ahead of the wings, and their moving edges.
    [[1.450, 1.750, 3.150], [0.550, 0.110, 0.700]],
    [[-1.450, 1.750, 3.150], [0.550, 0.110, 0.700]],
    [[2.120, 1.700, 0.300], [0.500, 0.300, 2.200]],
    [[-2.120, 1.700, 0.300], [0.500, 0.300, 2.200]],
    // Wings, in four steps out to the tip.
    [[2.900, 1.730, -1.900], [0.420, 0.150, 2.550]],
    [[-2.900, 1.730, -1.900], [0.420, 0.150, 2.550]],
    [[3.740, 1.710, -2.350], [0.430, 0.130, 1.950]],
    [[-3.740, 1.710, -2.350], [0.430, 0.130, 1.950]],
    [[4.600, 1.680, -2.850], [0.430, 0.120, 1.380]],
    [[-4.600, 1.680, -2.850], [0.430, 0.120, 1.380]],
    [[5.490, 1.660, -3.150], [0.460, 0.100, 0.900]],
    [[-5.490, 1.660, -3.150], [0.460, 0.100, 0.900]],
    // Tailplanes.
    [[2.900, 1.740, -5.300], [1.300, 0.120, 1.300]],
    [[-2.900, 1.740, -5.300], [1.300, 0.120, 1.300]],
    // Fins, leaning out, and what they stand on.
    [[2.250, 2.450, -4.050], [0.340, 0.620, 1.150]],
    [[-2.250, 2.450, -4.050], [0.340, 0.620, 1.150]],
    [[2.620, 3.400, -4.550], [0.240, 0.420, 0.650]],
    [[-2.620, 3.400, -4.550], [0.240, 0.420, 0.650]],
];

/// The points that feel for blocks as the jet moves, as in src/hitbox.rs.
pub const PROBES: [super::hitbox::P; 17] = [
    [0.00, 1.52, 9.40],
    [5.90, 1.64, -2.70],
    [-5.90, 1.64, -2.70],
    [5.10, 1.66, -1.88],
    [-5.10, 1.66, -1.88],
    [4.25, 1.68, -0.88],
    [-4.25, 1.68, -0.88],
    [3.40, 1.71, 0.12],
    [-3.40, 1.71, 0.12],
    [2.55, 1.74, 1.10],
    [-2.55, 1.74, 1.10],
    [1.70, 1.75, 3.35],
    [-1.70, 1.75, 3.35],
    [4.10, 1.75, -6.20],
    [-4.10, 1.75, -6.20],
    [2.80, 3.78, -4.80],
    [-2.80, 3.78, -4.80],
];

// ------------------------------------------------------------------------------------- the sheet

/// Where the drawings of the body are on the sheet. tools/paint_su57.py has the same, and the same
/// rectangles.
const PLAN: Plan = Plan { nose: NOSE, texels: 46.0, top: 130.0, bottom: 386.0, left: [516.0, 0.98], right: [618.0, 1.08], lying: None };

const WINGS: [Patch; 4] =
    [[718.0, 6.0, 866.0, 214.0], [870.0, 6.0, 1018.0, 214.0], [718.0, 220.0, 866.0, 428.0], [870.0, 220.0, 1018.0, 428.0]];
const TAILS: [Patch; 4] =
    [[718.0, 434.0, 828.0, 562.0], [832.0, 434.0, 942.0, 562.0], [718.0, 568.0, 828.0, 696.0], [832.0, 568.0, 942.0, 696.0]];
const VANES: [Patch; 4] =
    [[946.0, 434.0, 1018.0, 510.0], [946.0, 514.0, 1018.0, 590.0], [946.0, 594.0, 1018.0, 640.0], [946.0, 644.0, 1018.0, 690.0]];
/// The fins' outer faces and their inner ones, left and right.
const FINS: [Patch; 4] =
    [[6.0, 796.0, 128.0, 904.0], [132.0, 796.0, 254.0, 904.0], [258.0, 796.0, 380.0, 904.0], [384.0, 796.0, 506.0, 904.0]];
const PETALS: Patch = [6.0, 910.0, 206.0, 1018.0];
const GLASS: Patch = [212.0, 910.0, 372.0, 1018.0];
const DUCT: Patch = [378.0, 910.0, 506.0, 1018.0];
/// The light grey of its underside, and the glass of its eyes.
const GREY: Patch = [880.0, 900.0, 920.0, 940.0];
const EYE: Patch = [940.0, 900.0, 980.0, 940.0];

// ------------------------------------------------------------------------------------- the shape

/// The body: blocks from the nose, half width of its round part and out to the edge of the strake,
/// then heights from the axis: the spine, the shoulder, that edge, the underside there and the belly.
const BODY: [[f32; 8]; 19] = [
    [0.00, 0.010, 0.015, -0.240, -0.250, -0.250, -0.260, -0.270],
    [0.30, 0.110, 0.130, -0.130, -0.205, -0.240, -0.285, -0.360],
    [0.85, 0.275, 0.310, 0.010, -0.130, -0.215, -0.315, -0.480],
    [1.57, 0.445, 0.510, 0.180, -0.060, -0.180, -0.330, -0.595],
    [2.40, 0.550, 0.630, 0.330, 0.000, -0.140, -0.340, -0.635],
    [3.40, 0.625, 0.725, 0.460, 0.060, -0.095, -0.320, -0.640],
    [4.30, 0.665, 0.785, 0.640, 0.100, -0.055, -0.290, -0.615],
    [4.62, 0.675, 0.800, 0.920, 0.110, -0.040, -0.270, -0.605],
    [5.07, 0.690, 0.830, 0.880, 0.125, -0.020, -0.235, -0.585],
    [6.20, 0.740, 0.990, 0.740, 0.165, 0.000, -0.170, -0.520],
    [6.90, 0.820, 2.200, 0.650, 0.200, 0.000, -0.140, -0.470],
    [7.60, 0.950, 2.405, 0.590, 0.220, 0.000, -0.125, -0.430],
    [8.38, 1.080, 2.630, 0.540, 0.225, 0.000, -0.120, -0.400],
    [9.60, 1.200, 2.630, 0.490, 0.215, 0.000, -0.110, -0.380],
    [11.00, 1.250, 2.630, 0.460, 0.190, 0.000, -0.100, -0.380],
    [12.40, 1.250, 2.610, 0.420, 0.150, 0.000, -0.080, -0.380],
    [13.40, 1.250, 2.560, 0.385, 0.100, 0.000, -0.050, -0.375],
    [14.00, 1.250, 2.500, 0.365, 0.045, 0.000, -0.020, -0.370],
    [14.12, 1.250, 2.480, 0.200, 0.010, 0.000, -0.005, -0.200],
];

fn body([along, round, wide, top, shoulder, edge, under, belly]: [f32; 8]) -> [P; 11] {
    let p = |x: f32, up: f32| [x, AXIS + up, NOSE - along];
    let mid = round + (wide - round) * 0.5;
    [
        p(0.0, top),
        p(round * 0.42, shoulder + (top - shoulder) * 0.92),
        p(round * 0.76, shoulder + (top - shoulder) * 0.56),
        p(round, shoulder),
        p(mid, edge + (shoulder - edge) * 0.55),
        p(wide, edge),
        p(mid, edge + (under - edge) * 0.55),
        p(round, under),
        p(round * 0.78, under + (belly - under) * 0.62),
        p(round * 0.46, under + (belly - under) * 0.95),
        p(0.0, belly),
    ]
}

/// The end between the engines, with the brake parachutes in it: blocks from the nose, half width, top, edge and bottom.
const STING: [[f32; 5]; 7] = [
    [13.30, 0.560, 0.390, 0.020, -0.380],
    [14.30, 0.575, 0.370, 0.020, -0.360],
    [15.00, 0.540, 0.340, 0.030, -0.300],
    [15.70, 0.420, 0.300, 0.050, -0.200],
    [16.35, 0.250, 0.245, 0.085, -0.055],
    [16.80, 0.100, 0.180, 0.110, 0.050],
    [17.00, 0.012, 0.128, 0.115, 0.105],
];

/// The engines' middles across, and above the axis at their nozzles.
const ENGINE: f32 = 1.16;
const JET: f32 = -0.03;
/// Behind its intake: blocks from the nose, top, bottom, and how square it is, 2 being round.
const NACELLE: [[f32; 4]; 7] = [
    [8.60, 0.140, -0.800, 5.0],
    [9.50, 0.300, -0.815, 4.6],
    [10.60, 0.410, -0.790, 4.0],
    [11.80, 0.480, -0.710, 3.2],
    [12.90, 0.505, -0.610, 2.5],
    [14.05, 0.500, -0.560, 2.0],
    [14.22, 0.470, -0.530, 2.0],
];
const NACELLE_SIDES: usize = 14;

/// A ring about a place on it.
fn ring<const N: usize>(x: f32, y: f32, size: [f32; 2], n: f32, along: impl Fn(P) -> f32) -> [P; N] {
    kit::ring(NOSE, x, y, size, n, along)
}

/// The wing's chords, root to tip: across, leading edge, trailing edge. The tip is cut off aslant.
pub const WING: [[f32; 3]; 9] = [
    [2.300, 7.990, 13.830],
    [2.800, 8.580, 13.750],
    [3.300, 9.166, 13.664],
    [3.800, 9.752, 13.578],
    [4.300, 10.338, 13.492],
    [4.800, 10.924, 13.406],
    [5.360, 11.580, 13.310],
    [5.590, 11.798, 13.270],
    [5.950, 12.140, 12.930],
];
const TAIL: [[f32; 3]; 7] = [
    [1.900, 14.020, 15.250],
    [2.120, 13.520, 15.930],
    [2.540, 12.930, 15.860],
    [3.100, 13.603, 15.790],
    [3.600, 14.205, 15.720],
    [4.000, 14.686, 15.660],
    [4.220, 14.950, 15.060],
];
/// The moving edges ahead of the strakes, which droop as the nose comes up.
const VANE: [[f32; 3]; 5] = [[0.800, 5.060, 6.090], [0.990, 5.269, 6.200], [1.400, 5.720, 6.437], [1.800, 6.161, 6.669], [2.200, 6.600, 6.900]];

/// The fins: across, up and along of their roots' and tips' front and back.
const FIN: [P; 4] = [[1.930, 0.160, 11.900], [1.930, 0.160, 14.850], [2.800, 2.030, 13.700], [2.800, 2.030, 14.230]];

/// The round nozzles: blocks from the nose, and radius.
const NOZZLE: [[f32; 2]; 4] = [[14.05, 0.485], [14.45, 0.530], [15.05, 0.475], [15.53, 0.385]];
const PETALS_ROUND: usize = 14;
/// Where they swing.
const HINGE: f32 = 14.30;

pub fn jet() -> Vec<Quad> {
    let mut k = Kit::new(&PLAN);
    k.hull(&BODY.map(body), false);
    k.hull(
        &STING.map(|[along, wide, top, edge, bottom]| {
            let p = |x: f32, up: f32| [x * wide, AXIS + up, NOSE - along];
            let (hi, lo) = (top - edge, bottom - edge);
            [p(0.0, top), p(0.5, edge + hi * 0.86), p(0.87, edge + hi * 0.5), p(1.0, edge), p(0.87, edge + lo * 0.5), p(0.5, edge + lo * 0.86), p(0.0, bottom)]
        }),
        false,
    );
    engines(&mut k);
    pods(&mut k);
    planes(&mut k);
    fins(&mut k);
    canopy(&mut k);
    eyes(&mut k);
    k.sheet.0
}

/// The intakes with their raked lips, the bodies of the engines, and the nozzles.
fn engines(k: &mut Kit) {
    const N: usize = NACELLE_SIDES;
    // The upper lip is the foremost, and each goes back towards its outer end.
    let lip = |y: f32, side: f32| move |p: P| 6.47 + (p[0] * side - 0.62) * 0.55 + ((y - (p[1] - AXIS)) / 0.70).clamp(0.0, 1.0) * 0.98;
    let mouth = |side: f32, by: f32, deep: f32| -> [P; N] { ring(side * ENGINE, -0.430, [0.53 * by, 0.345 * by], 6.0, move |p| lip(-0.085, side)(p) + deep) };
    let hull = |side: f32| -> Vec<[P; N]> {
        let behind = NACELLE.map(|[along, top, bottom, n]| ring::<N>(side * ENGINE, (top + bottom) / 2.0, [0.53, (top - bottom) / 2.0], n, move |_| along));
        std::iter::once(mouth(side, 1.0, 0.0)).chain(behind).collect()
    };
    for side in [1.0f32, -1.0] {
        k.hull(&hull(side), true);
        // The way in, dark, and the first of the compressor's blades at the end.
        let (lips, deep) = (mouth(side, 1.0, 0.0), mouth(side, 0.86, 1.15));
        for i in 0..N {
            let j = (i + 1) % N;
            let on = within(DUCT, [i as f32 / N as f32, (i + 1) as f32 / N as f32], [0.0, 0.8]);
            k.patch(on, [lips[i], deep[i], deep[j], lips[j]], 0xFFFFFF, Part::Body, Limb::Still);
        }
        for i in 1..=N / 2 {
            // In strips across, the upper ones first.
            k.patch(DARK, [deep[(N - i + 1) % N], deep[N - i], deep[i], deep[i - 1]], 0x9098A0, Part::Body, Limb::Still);
        }
        let limb = if side > 0.0 { Limb::NozzleLeft } else { Limb::NozzleRight };
        k.nozzle::<PETALS_ROUND>([side * ENGINE, JET], &NOZZLE, 0.13, PETALS, limb);
    }
}

/// What hangs under it and stands on it: the bays for the short missiles, the bulges the wheels
/// fold into, the fairings that move the flaps, and the booms the tail is on.
fn pods(k: &mut Kit) {
    let pod = |sections: &[[f32; 5]]| -> Vec<[P; 8]> {
        // Blocks from the nose, its middle across and up, half its width and half its height.
        sections.iter().map(|&[along, x, y, w, h]| ring(x, y, [w, h], 2.4, move |_| along)).collect()
    };
    k.pair(&pod(&[[6.85, 2.14, -0.03, 0.015, 0.015], [7.70, 2.20, -0.09, 0.150, 0.130], [8.80, 2.27, -0.12, 0.190, 0.190], [10.00, 2.34, -0.10, 0.160, 0.160], [11.15, 2.42, -0.03, 0.015, 0.015]]));
    k.pair(&pod(&[[8.30, 1.62, -0.38, 0.060, 0.200], [8.90, 1.70, -0.46, 0.270, 0.420], [9.70, 1.74, -0.49, 0.330, 0.460], [10.60, 1.74, -0.45, 0.310, 0.420], [11.40, 1.66, -0.38, 0.100, 0.200]]));
    k.pair(&pod(&[[11.40, 2.10, 0.050, 0.030, 0.030], [12.00, 2.10, 0.080, 0.230, 0.150], [13.20, 2.11, 0.080, 0.340, 0.190], [14.40, 2.10, 0.060, 0.270, 0.150], [15.30, 2.08, 0.030, 0.110, 0.080], [15.90, 2.07, 0.020, 0.015, 0.015]]));
    for x in [3.18, 4.42] {
        // Lens-shaped, along the flap's hinge.
        let (front, back) = (13.68 - (x - 3.2) * 0.17 - 1.78, 13.68 - (x - 3.2) * 0.17);
        let up = drop(x) - 0.055;
        k.pair(&[ring::<6>(x, up, [0.012, 0.012], 2.0, |_| front), ring::<6>(x, up, [0.100, 0.095], 2.0, |_| (front + back) / 2.0), ring::<6>(x, up + 0.03, [0.012, 0.012], 2.0, |_| back)]);
    }
}

/// How far the wing goes down towards its tip.
fn drop(x: f32) -> f32 {
    (2.3 - x) * 0.028
}

fn planes(k: &mut Kit) {
    k.plane(&WING, drop, [0.150, 0.030], &WINGS, |_, _, _| Limb::Still, &[[0.0, 0.0], [0.10, 0.62], [0.42, 1.0], [0.80, 0.42], [1.0, 0.0]]);
    k.plane(&TAIL, |_| 0.0, [0.080, 0.022], &TAILS, |_, _, side| [Limb::TailLeft, Limb::TailRight][side], &[[0.0, 0.0], [0.35, 1.0], [1.0, 0.0]]);
    k.plane(&VANE, |_| 0.0, [0.085, 0.045], &VANES, |_, _, side| [Limb::VaneLeft, Limb::VaneRight][side], &[[0.0, 0.0], [0.55, 0.85], [1.0, 1.0]]);
}

/// Two fins that turn as a whole, canted 25 degrees.
fn fins(k: &mut Kit) {
    const ROWS: usize = 5;
    const CUTS: [[f32; 2]; 4] = [[0.0, 0.0], [0.32, 1.0], [0.70, 0.62], [1.0, 0.0]];
    let mix = |a: P, b: P, t: f32| -> P { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
    let lean = 0.87f32.hypot(1.87);
    for (which, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let [lf, lb, hf, hb] = FIN.map(|[x, up, along]| [side * x, AXIS + up, NOSE - along]);
        let out = [side * 1.87 / lean, -0.87 / lean, 0.0];
        let limb = [Limb::FinLeft, Limb::FinRight][which];
        // From the top down, from the front back, on the outer face (1) or the inner (-1).
        let at = |down: f32, [along, full]: [f32; 2], face: f32| -> P {
            let on = mix(mix(hf, lf, down), mix(hb, lb, down), along);
            std::array::from_fn(|i| on[i] + out[i] * face * full * (0.022 + 0.062 * down))
        };
        for n in 0..ROWS {
            let (t, b) = (n as f32 / ROWS as f32, (n + 1) as f32 / ROWS as f32);
            for cut in CUTS.windows(2) {
                for (which_face, face) in [1.0f32, -1.0].into_iter().enumerate() {
                    let on = FINS[which * 2 + which_face];
                    // Seen from the left (+x) the nose is to the left.
                    let (corners, on) = if side * face > 0.0 {
                        ([at(t, cut[0], face), at(b, cut[0], face), at(b, cut[1], face), at(t, cut[1], face)], within(on, [cut[0][0], cut[1][0]], [t, b]))
                    } else {
                        ([at(t, cut[1], face), at(b, cut[1], face), at(b, cut[0], face), at(t, cut[0], face)], within(on, [1.0 - cut[1][0], 1.0 - cut[0][0]], [t, b]))
                    };
                    k.patch(on, corners, 0xFFFFFF, Part::Body, limb);
                }
            }
        }
        // The cut at its top.
        let (a, b) = (CUTS[1], [0.0; 2]);
        let c = [1.0, 0.0];
        let (o, i) = (at(0.0, a, 1.0), at(0.0, a, -1.0));
        let q = [at(0.0, b, 1.0), o, at(0.0, c, 1.0), i];
        k.patch(GREY, if side > 0.0 { q } else { [q[3], q[2], q[1], q[0]] }, 0xFFFFFF, Part::Body, limb);
    }
}

/// The canopy, one smooth bubble: blocks from the nose, half its width, and its height above the axis.
const HOOPS: [[f32; 3]; 7] =
    [[1.98, 0.030, 0.270], [2.55, 0.300, 0.640], [3.10, 0.425, 0.905], [3.70, 0.470, 1.020], [4.20, 0.450, 1.020], [4.72, 0.360, 0.945], [5.20, 0.200, 0.830]];

fn canopy(k: &mut Kit) {
    k.bubble(&HOOPS, 0.20, [13, 8], GLASS);
}

/// The infrared eye ahead of the canopy, a little to the right; the laser's turret on the spine; and
/// the probes that feel the air on the sides of the nose.
fn eyes(k: &mut Kit) {
    k.ball([-0.19, AXIS + 0.235, NOSE - 2.00], 0.125, EYE, 0xFFFFFF, false);
    k.ball([0.0, AXIS + 0.850, NOSE - 5.24], 0.110, WHITE, 0xF4F4F0, false);
    for side in [1.0f32, -1.0] {
        for (up, along) in [(-0.02, 1.85), (-0.42, 1.95)] {
            let x = side * if up > -0.2 { 0.50 } else { 0.42 };
            k.sheet.bar([x - side * 0.03, AXIS + up, NOSE - along], [x + side * 0.08, AXIS + up - 0.02, NOSE - along + 0.26], 0.017, 0x9CA2A8);
        }
    }
    for q in k.sheet.0.iter_mut().filter(|q| q.part == Part::Gear) {
        q.part = Part::Body;
    }
}

// ------------------------------------------------------------------------------- what moves on it

/// How its parts stand in a pull up, a roll to the right and a turn of the nose to the left, in degrees.
pub fn swung(limb: Limb, [pull, roll, turn]: [f32; 3]) -> Option<Swing> {
    let at = |x: f32, up: f32, along: f32| [x, AXIS + up, NOSE - along];
    let side = if matches!(limb, Limb::NozzleRight | Limb::TailRight | Limb::FinRight | Limb::VaneRight) { -1.0 } else { 1.0 };
    let along = |a: P, b: P| {
        let d: P = std::array::from_fn(|i| b[i] - a[i]);
        let long = d.iter().map(|v| v * v).sum::<f32>().sqrt();
        d.map(|v| v / long)
    };
    let (axis, angle, most, about) = match limb {
        // Each about its own axis, which is tilted out: apart they roll the jet, and in part turn it.
        Limb::NozzleLeft | Limb::NozzleRight => ([0.85, side * 0.527, 0.0], pull * 0.85 - side * roll * 0.55, 18.0, at(side * ENGINE, JET, HINGE)),
        Limb::TailLeft | Limb::TailRight => ([1.0, 0.0, 0.0], pull - side * roll, 26.0, at(side * 2.5, 0.0, 14.55)),
        // The whole fin turns about its stalk.
        Limb::FinLeft | Limb::FinRight => (along(at(side * 1.93, 0.16, 13.45), at(side * 2.80, 2.03, 13.98)), turn * 1.1 + roll * 0.35, 18.0, at(side * 1.93, 0.16, 13.45)),
        // Leading edge down as the nose comes up.
        Limb::VaneLeft | Limb::VaneRight => {
            let (inner, outer) = (at(side * 0.99, 0.0, 6.2), at(side * 2.2, 0.0, 6.9));
            let (from, to) = if side > 0.0 { (inner, outer) } else { (outer, inner) };
            (along(from, to), pull.max(-6.0) * 1.3, 24.0, inner)
        }
        _ => return None,
    };
    Some(Swing { axis, angle: angle.clamp(-most, most), about })
}

/// The landing gear, its wheels turned by `spin` radians: two small wheels under the nose, one big
/// one under each engine. `down` is 1 with the gear out and 0 folded away: the nose leg swings back,
/// the others forward into the bulges beside the intakes.
pub fn gear(spin: f32, down: f32) -> Vec<Quad> {
    const PAINT: u32 = 0xDDE1E4;
    const CHROME: u32 = 0xB4BBC4;
    let mut s = Sheet::default();
    let fold = (1.0 - down) * 1.62;
    // The nose leg, between its two wheels, with a mudguard behind them.
    let (z, r) = (NOSE - 5.50, 0.265f32);
    for side in [1.0f32, -1.0] {
        s.wheel(side * 0.17, z, r, 0.15, spin * 0.43 / r);
        s.bar([side * 0.07, 0.62, z + 0.02], [side * 0.16, 1.02, z - 0.18], 0.028, PAINT);
    }
    s.bar([-0.20, r, z], [0.20, r, z], 0.04, CHROME);
    s.bar([0.0, r - 0.02, z], [0.0, 0.72, z + 0.05], 0.045, CHROME);
    s.bar([0.0, 0.66, z + 0.04], [0.0, 1.35, z + 0.13], 0.075, PAINT);
    s.bar([0.0, 0.74, z + 0.05], [0.0, 1.22, z - 0.92], 0.034, PAINT);
    s.bar([-0.16, 0.86, z + 0.10], [0.16, 0.86, z + 0.10], 0.030, PAINT);
    for side in [1.0f32, -1.0] {
        s.door(side * 0.27, [z - 0.95, z + 0.30], [0.86, 1.20], side * 0.10);
    }
    s.swing(0, [1, 2], [1.30, z + 0.12], fold);
    // The main legs, each with its wheel on the outside.
    for side in [1.0f32, -1.0] {
        let first = s.0.len();
        let (x, z, r) = (side * 1.92, NOSE - 10.70, 0.43f32);
        let leg = x - side * 0.24;
        s.wheel(x, z, r, 0.27, spin);
        s.bar([leg - side * 0.05, r, z], [x + side * 0.02, r, z], 0.058, CHROME);
        s.bar([leg, r - 0.05, z], [leg - side * 0.02, 0.86, z + 0.02], 0.060, CHROME);
        s.bar([leg - side * 0.02, 0.78, z + 0.02], [leg - side * 0.05, 1.42, z + 0.05], 0.105, PAINT);
        s.bar([leg - side * 0.02, 0.84, z + 0.02], [leg - side * 0.05, 1.32, z + 0.80], 0.042, PAINT);
        s.bar([leg - side * 0.02, 0.84, z], [leg - side * 0.50, 1.24, z], 0.040, PAINT);
        s.door(x + side * 0.20, [z - 0.30, z + 1.05], [0.98, 1.38], side * 0.10);
        s.swing(first, [1, 2], [1.36, z + 0.05], -fold);
    }
    s.0
}

/// The two brake parachutes behind the sting, `open` from 0 to 1, swaying with the time in ticks.
pub fn brakes(open: f32, time: f32) -> Vec<Quad> {
    const GORES: usize = 10;
    let mut s = Sheet::default();
    let from: P = [0.0, AXIS + 0.12, NOSE - 16.9];
    let wide = 0.12 + 0.88 * open;
    for (n, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let sway = |k: f32| (time * 0.23 * k + n as f32 * 2.0).sin() * 0.16;
        let mid = [side * 1.25 * wide + sway(1.0), AXIS + 0.35 + sway(1.37), from[2] - 2.2 - 3.4 * open];
        // Out from the middle and back, from the rim to the crown, which has a hole in it.
        let rings = [[1.22, 0.0], [1.16, -0.48], [0.82, -0.86], [0.22, -1.02]];
        let at = |[out, back]: [f32; 2], i: usize| -> P {
            let (sin, cos) = (i as f32 * TAU / GORES as f32).sin_cos();
            [mid[0] + out * wide * cos, mid[1] + out * wide * sin, mid[2] + back]
        };
        for i in 0..GORES {
            let tint = if i % 2 == 0 { 0xF2F0EA } else { 0xD8452E };
            for pair in rings.windows(2) {
                s.both([at(pair[1], i), at(pair[0], i), at(pair[0], i + 1), at(pair[1], i + 1)], tint);
            }
            if i % 2 == 0 {
                s.bar(from, at(rings[0], i), 0.014, 0xE8E8E4);
            }
        }
    }
    s.0
}

/// Its missile about the origin, nose ahead, its motor burning: heavier than the F-22's, with a glass
/// eye, long wings, and fins like gratings.
pub fn missile(time: f32) -> Vec<Quad> {
    const PAINT: u32 = 0xC3CDD2;
    let mut s = Sheet(Vec::new());
    model::tube(
        &mut s,
        &[
            (1.93, 0.003, 0x20262B),
            (1.92, 0.030, 0x20262B),
            (1.86, 0.075, 0x2B343B),
            (1.74, 0.108, 0x6F7B82),
            (1.70, 0.114, PAINT),
            (1.30, 0.158, PAINT),
            (0.92, 0.162, 0xB3322C),
            (0.84, 0.162, PAINT),
            (0.16, 0.162, 0x93A0A7),
            (0.12, 0.162, PAINT),
            (-0.96, 0.162, 0x2F3438),
            (-1.02, 0.162, PAINT),
            (-1.52, 0.162, 0x565D62),
            (-1.66, 0.128, 0x2A2D30),
            (-1.66, 0.004, 0x2A2D30),
        ],
        Part::Body,
    );
    model::cross(&mut s, [0.52, -0.92, 0.16, -0.86], [0.15, 0.36], 0x9AA7AF);
    // The gratings: a frame each, and bars across it.
    let (z, deep, foot, out, half) = (-1.36, 0.10, 0.19, 0.55, 0.13);
    for turn in 0..4 {
        let (sin, cos) = ((turn as f32 + 0.5) * std::f32::consts::FRAC_PI_2).sin_cos();
        let p = |r: f32, side: f32, z: f32| [cos * r - sin * side, sin * r + cos * side, z];
        let mut slat = |[r0, a]: [f32; 2], [r1, b]: [f32; 2], tint| s.both([p(r0, a, z), p(r0, a, z - deep), p(r1, b, z - deep), p(r1, b, z)], tint);
        for side in [-half, half] {
            slat([0.10, side * 0.4], [foot, side], 0x7F8B92);
            slat([foot, side], [out, side], 0x7F8B92);
        }
        for r in [foot, out] {
            slat([r, -half], [r, half], 0x7F8B92);
        }
        let third = (out - foot) / 3.0;
        for n in 0..3 {
            let r = foot + third * n as f32;
            slat([r, -half], [r + third, half], 0x5F6A71);
            slat([r, half], [r + third, -half], 0x5F6A71);
        }
    }
    model::motor(&mut s, -1.66, 0.125, time);
    s.0
}
