//! A jet's hitbox: boxes that follow the drawn shape and turn with it, in place of the one
//! upright box the game gives an entity. The F-22's are here, the Su-57's in su57.rs. No game types.

use super::{craft::Craft, turn::Turn};

pub type P = [f64; 3];

/// Middle and half size of each box, nose along +z, left wing along +x, wheels at y = 0.
pub const BOXES: [[P; 2]; 22] = [
    // Nose, body, tail.
    [[0.000, 1.750, 8.400], [0.300, 0.200, 0.600]],
    [[0.000, 1.750, 5.950], [0.740, 0.500, 1.850]],
    [[0.000, 1.720, 2.550], [1.450, 0.680, 1.550]],
    [[0.000, 1.720, -1.300], [1.500, 0.690, 2.300]],
    [[0.000, 1.750, -4.450], [1.250, 0.420, 0.850]],
    // Canopy.
    [[0.000, 2.400, 5.150], [0.380, 0.340, 1.950]],
    // Wings, in four steps out to the tip.
    [[1.854, 1.734, -0.591], [0.554, 0.159, 2.991]],
    [[-1.854, 1.734, -0.591], [0.554, 0.159, 2.991]],
    [[2.961, 1.701, -0.922], [0.554, 0.136, 2.322]],
    [[-2.961, 1.701, -0.922], [0.554, 0.136, 2.322]],
    [[4.069, 1.669, -1.253], [0.554, 0.114, 1.653]],
    [[-4.069, 1.669, -1.253], [0.554, 0.114, 1.653]],
    [[5.176, 1.636, -1.584], [0.554, 0.091, 0.984]],
    [[-5.176, 1.636, -1.584], [0.554, 0.091, 0.984]],
    // Tailplanes.
    [[1.798, 1.750, -5.275], [0.648, 0.090, 1.100]],
    [[-1.798, 1.750, -5.275], [0.648, 0.090, 1.100]],
    [[3.093, 1.750, -6.025], [0.647, 0.090, 0.700]],
    [[-3.093, 1.750, -6.025], [0.647, 0.090, 0.700]],
    // Fins, leaning out.
    [[1.445, 2.575, -3.162], [0.290, 0.580, 1.412]],
    [[-1.445, 2.575, -3.162], [0.290, 0.580, 1.412]],
    [[1.975, 3.725, -3.588], [0.290, 0.580, 0.938]],
    [[-1.975, 3.725, -3.588], [0.290, 0.580, 0.938]],
];

/// The points that feel for blocks as the jet moves: the nose, the wings' front edges, closer
/// together than a block is wide, and the tips of the tail.
pub const PROBES: [P; 17] = [
    [0.00, 1.80, 9.00],
    [5.70, 1.62, -1.02],
    [-5.70, 1.62, -1.02],
    [5.00, 1.64, -0.39],
    [-5.00, 1.64, -0.39],
    [4.20, 1.66, 0.33],
    [-4.20, 1.66, 0.33],
    [3.40, 1.69, 1.05],
    [-3.40, 1.69, 1.05],
    [2.60, 1.71, 1.78],
    [-2.60, 1.71, 1.78],
    [1.80, 1.74, 2.50],
    [-1.80, 1.74, 2.50],
    [3.70, 1.75, -6.60],
    [-3.70, 1.75, -6.60],
    [2.24, 4.25, -4.30],
    [-2.24, 4.25, -4.30],
];
/// The height of any jet's middle, about which it turns.
pub const AXIS: f64 = 1.75;

/// Where a jet is and how it points, in the game's degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub craft: Craft,
    pub at: P,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
}

impl Pose {
    pub fn turn(&self) -> Turn {
        Turn::new(self.yaw, self.pitch, self.roll)
    }
    /// A point of the jet in the world: turned about the jet's middle, as it is drawn.
    pub fn world(&self, [x, y, z]: P) -> P {
        let p = self.turn().apply([x, y - AXIS, z]);
        [self.at[0] + p[0], self.at[1] + AXIS + p[1], self.at[2] + p[2]]
    }
    /// A point of the world as the jet sees it.
    pub fn local(&self, p: P) -> P {
        let [x, y, z] = self.turn().undo([p[0] - self.at[0], p[1] - self.at[1] - AXIS, p[2] - self.at[2]]);
        [x, y + AXIS, z]
    }
    /// The edges of its boxes, for showing them.
    pub fn edges(&self) -> Vec<[P; 2]> {
        let mut edges = Vec::new();
        for [mid, half] in self.craft.frame().boxes {
            let corner = |n: usize| {
                self.world(std::array::from_fn(|i| mid[i] + if n >> i & 1 == 1 { half[i] } else { -half[i] }))
            };
            for n in 0..8usize {
                for i in (0..3).filter(|i| n >> i & 1 == 0) {
                    edges.push([corner(n), corner(n | 1 << i)]);
                }
            }
        }
        edges
    }
    /// How far along `from` to `to`, 0 to 1, the line meets the jet, each box grown by `grow`.
    pub fn ray(&self, from: P, to: P, grow: f64) -> Option<f64> {
        let (a, b) = (self.local(from), self.local(to));
        self.craft.frame().boxes
            .iter()
            .filter_map(|[mid, half]| {
                let (mut near, mut far) = (0.0f64, 1.0f64);
                for i in 0..3 {
                    let (lo, hi) = (mid[i] - half[i] - grow, mid[i] + half[i] + grow);
                    let d = b[i] - a[i];
                    if d.abs() < 1.0e-9 {
                        if a[i] < lo || a[i] > hi {
                            return None;
                        }
                        continue;
                    }
                    let (t, u) = ((lo - a[i]) / d, (hi - a[i]) / d);
                    near = near.max(t.min(u));
                    far = far.min(t.max(u));
                }
                (near <= far).then_some(near)
            })
            .min_by(f64::total_cmp)
    }
    /// How far a point is from the jet's skin, 0 inside.
    pub fn distance(&self, p: P) -> f64 {
        let p = self.local(p);
        self.craft.frame().boxes
            .iter()
            .map(|[mid, half]| {
                (0..3).map(|i| ((p[i] - mid[i]).abs() - half[i]).max(0.0).powi(2)).sum::<f64>().sqrt()
            })
            .fold(f64::INFINITY, f64::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_and_local_undo_each_other_and_the_nose_leads() {
        let pose = Pose { craft: Craft::Raptor, at: [100.0, 70.0, -30.0], yaw: 130.0, pitch: -35.0, roll: 80.0 };
        for p in PROBES {
            let q = pose.local(pose.world(p));
            assert!((0..3).all(|i| (p[i] - q[i]).abs() < 1e-9), "{p:?} {q:?}");
        }
        for (yaw, pitch) in [(0.0, 0.0), (90.0, 0.0), (-45.0, -30.0), (170.0, 60.0)] {
            let pose = Pose { yaw, pitch, ..Pose::default() };
            let (a, b) = (pose.world([0.0, 0.0, 0.0]), pose.world([0.0, 0.0, 10.0]));
            let f = super::super::rules::forward(yaw, pitch);
            assert!((0..3).all(|i| (b[i] - a[i] - f[i] * 10.0).abs() < 1e-4), "{a:?} {b:?} {f:?}");
        }
        // Rolling right (positive) puts the left wing up.
        assert!(Pose { roll: 45.0, ..Pose::default() }.world(PROBES[1])[1] > 4.0);
    }

    #[test]
    fn nothing_a_block_wide_slips_between_the_wings_probes() {
        for craft in Craft::ALL {
            let mut across: Vec<_> = craft.frame().probes.iter().map(|p| p[0]).filter(|x| x.abs() > 1.5).collect();
            across.extend([-1.3, 1.3]);
            across.sort_by(f64::total_cmp);
            assert!(across.windows(2).all(|w| w[1] - w[0] < 0.95 || (w[0], w[1]) == (-1.3, 1.3)), "{across:?}");
        }
    }

    #[test]
    fn it_is_hit_on_the_wing_and_missed_beside_it() {
        let pose = Pose { at: [0.0, 64.0, 0.0], ..Pose::default() };
        let down = |x: f64, z: f64| pose.ray([x, 74.0, z], [x, 60.0, z], 0.0);
        assert!(down(5.0, -1.0).is_some() && down(0.0, 8.0).is_some());
        assert!(down(5.0, 5.0).is_none() && down(6.0, -1.0).is_none(), "the corners are air");
        assert!(pose.distance([5.0, 64.0, -1.0]) < 1.6 && pose.distance([5.0, 64.0, 7.0]) > 3.0);
        assert_eq!(pose.distance([0.0, 65.8, 0.0]), 0.0);
    }

    #[test]
    fn the_boxes_hold_the_drawn_shape() {
        for craft in Craft::ALL {
            let pose = Pose { craft, ..Pose::default() };
            let points: Vec<_> = craft.shape().iter().flat_map(|q| q.corners).map(|p| p.map(f64::from)).collect();
            let far: Vec<_> = points.iter().filter(|p| pose.distance(**p) >= 0.5).collect();
            assert!(far.is_empty(), "{craft:?}: {far:.2?}");
            let out = points.iter().filter(|p| pose.distance(**p) > 0.2).count();
            assert!(out * 10 < points.len(), "{craft:?}: {out} of {}", points.len());
            // And the probes are on it.
            for p in craft.frame().probes {
                assert!(points.iter().any(|q| (0..3).all(|i| (p[i] - q[i]).abs() < 1.1)), "{craft:?} {p:?}");
            }
        }
    }
}
