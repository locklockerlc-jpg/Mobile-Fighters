//! Paints lights, flames, smoke and ribbons in the world, as the corners this mod's own shader
//! takes (assets/mobile_fighters/shaders/core/fx.fsh). No game types.
use super::pilot::P;

/// What the shader draws, in the order it knows them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Glow,
    /// From the side: burner in the red, strength in the alpha.
    Flame,
    Ring,
    Streak,
    Spark,
    /// A flame cut across: how far along in the red, burner in the green.
    Disc,
    Puff,
    Ribbon,
    Shell,
    Shade,
    /// Opacity in the red, how light its smoke is in the green, how hot it is in the alpha.
    Fire,
    Cloud,
}

pub type Tint = [f32; 4];

/// A colour with how strong it is.
pub fn tint(rgb: u32, a: f32) -> Tint {
    let c = |s: u32| (rgb >> s & 255) as f32 / 255.0;
    [c(16), c(8), c(0), a]
}

/// The picture being painted, and from where.
pub struct Brush {
    pub eye: P,
    /// To the right and up in the picture, and into it.
    pub right: P,
    pub up: P,
    pub ahead: P,
    /// 24 bytes a corner, four corners a piece.
    pub bytes: Vec<u8>,
}

pub fn add(a: P, b: P, by: f64) -> P {
    std::array::from_fn(|i| a[i] + b[i] * by)
}
pub fn sub(a: P, b: P) -> P {
    std::array::from_fn(|i| a[i] - b[i])
}
pub fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn long(a: P) -> f64 {
    dot(a, a).sqrt()
}
pub fn cross(a: P, b: P) -> P {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// Of length 1, or `or` where it has none.
pub fn unit(a: P, or: P) -> P {
    let l = long(a);
    if l > 1.0e-9 { a.map(|v| v / l) } else { or }
}
pub fn mix(a: P, b: P, t: f64) -> P {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Uneven numbers, 0 to 1, the same each time for the same place.
pub fn dice(x: i32, y: i32, z: i32, n: u32) -> f32 {
    let h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ (z as u32).wrapping_mul(0xCB1A_B31F) ^ n.wrapping_mul(0x9E37_79B9);
    let h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
    let h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
    ((h ^ h >> 15) & 0xFF_FFFF) as f32 / 0xFF_FFFF as f32
}

impl Brush {
    pub fn new(eye: P, right: P, up: P, ahead: P) -> Self {
        Self { eye, right, up, ahead, bytes: Vec::with_capacity(64 * 1024) }
    }

    /// Corners painted so far.
    pub fn corners(&self) -> u32 {
        (self.bytes.len() / 24) as u32
    }

    pub fn piece(&mut self, kind: Kind, seed: u32, corners: [P; 4], on: [[f32; 2]; 4], tints: [Tint; 4]) {
        let off = corners.map(|c| sub(c, self.eye));
        if off.iter().flatten().any(|v| !v.is_finite() || v.abs() > 1.0e6) || tints.iter().all(|t| t[3] <= 0.002) {
            return;
        }
        let base = [kind as u32 as f32 * 8.0, (seed % 64) as f32 * 8.0];
        for i in 0..4 {
            for v in off[i] {
                self.bytes.extend_from_slice(&(v as f32).to_le_bytes());
            }
            for k in 0..2 {
                self.bytes.extend_from_slice(&(base[k] + on[i][k].clamp(-3.5, 3.5)).to_le_bytes());
            }
            self.bytes.extend(tints[i].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8));
        }
    }

    /// Lies on a plane: `u` to its right and `v` up it, both as long as it is wide from its middle.
    pub fn plate(&mut self, kind: Kind, seed: u32, at: P, u: P, v: P, tint: Tint) {
        let c = |a: f64, b: f64| add(add(at, u, a), v, b);
        self.piece(
            kind,
            seed,
            [c(-1.0, 1.0), c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0)],
            [[-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0], [1.0, 1.0]],
            [tint; 4],
        );
    }

    /// Faces the eye, turned by `spin` radians in the picture.
    pub fn dot(&mut self, kind: Kind, seed: u32, at: P, size: f64, spin: f32, tint: Tint) {
        if dot(sub(at, self.eye), self.ahead) < -size {
            return;
        }
        let (s, c) = f64::from(spin).sin_cos();
        let u: P = std::array::from_fn(|i| (self.right[i] * c + self.up[i] * s) * size);
        let v: P = std::array::from_fn(|i| (self.up[i] * c - self.right[i] * s) * size);
        self.plate(kind, seed, at, u, v, tint);
    }

    /// The way across a line at `at` that goes along `way`, as the eye sees it.
    fn across(&self, at: P, way: P) -> P {
        unit(cross(way, sub(at, self.eye)), self.right)
    }

    /// Runs from `a` to `b`, its flat side to the eye.
    pub fn beam(&mut self, kind: Kind, seed: u32, a: P, b: P, wide: [f64; 2], tints: [Tint; 2]) {
        let way = sub(b, a);
        let (sa, sb) = (self.across(a, way), self.across(b, way));
        self.piece(
            kind,
            seed,
            [add(a, sa, -wide[0]), add(b, sb, -wide[1]), add(b, sb, wide[1]), add(a, sa, wide[0])],
            [[-1.0, 0.0], [-1.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
            [tints[0], tints[1], tints[1], tints[0]],
        );
    }

    /// A ribbon through `knots`: place, half its width and its tint.
    pub fn band(&mut self, seed: u32, knots: impl Iterator<Item = (P, f64, Tint)>) {
        let mut last: Option<(P, P, f64, Tint)> = None;
        let mut knots = knots.peekable();
        let mut n = 0u32;
        while let Some((at, wide, tint)) = knots.next() {
            let to = knots.peek().map(|k| k.0).or(last.map(|l| add(at, sub(at, l.0), 1.0)));
            let way = to.map_or([0.0, 0.0, 1.0], |t| sub(t, last.map_or(at, |l| l.0)));
            let mut side = self.across(at, way);
            if let Some((_, was, ..)) = last && dot(side, was) < 0.0 {
                side = side.map(|v| -v);
            }
            if let Some((a, sa, wa, ta)) = last {
                let v = [(n % 3) as f32, (n % 3) as f32 + 1.0];
                self.piece(
                    Kind::Ribbon,
                    seed,
                    [add(a, sa, -wa), add(at, side, -wide), add(at, side, wide), add(a, sa, wa)],
                    [[-1.0, v[0]], [-1.0, v[1]], [1.0, v[1]], [1.0, v[0]]],
                    [ta, tint, tint, ta],
                );
                n += 1;
            }
            last = Some((at, side, wide, tint));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brush() -> Brush {
        Brush::new([1.0e6, 100.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0])
    }
    fn read(b: &Brush, corner: usize) -> ([f32; 5], [u8; 4]) {
        let at = &b.bytes[corner * 24..][..24];
        (std::array::from_fn(|i| f32::from_le_bytes(at[i * 4..][..4].try_into().unwrap())), at[20..].try_into().unwrap())
    }

    #[test]
    fn a_dot_is_four_corners_about_its_place_as_the_eye_has_it() {
        let mut b = brush();
        b.dot(Kind::Puff, 65, [1.0e6, 100.0, 10.0], 2.0, 0.0, [1.0, 0.5, 0.0, 1.0]);
        assert_eq!(b.corners(), 4);
        let (v, color) = read(&b, 0);
        assert_eq!(v, [2.0, 2.0, 10.0, 47.0, 9.0], "top left: kind 6, seed 1");
        assert_eq!(color, [255, 128, 0, 255]);
        // Nothing behind the eye, and nothing that is not there.
        b.dot(Kind::Puff, 0, [1.0e6, 100.0, -10.0], 2.0, 0.0, [1.0; 4]);
        b.dot(Kind::Puff, 0, [1.0e6, 100.0, 10.0], 2.0, 0.0, [1.0, 1.0, 1.0, 0.0]);
        b.dot(Kind::Puff, 0, [f64::NAN, 100.0, 10.0], 2.0, 0.0, [1.0; 4]);
        assert_eq!(b.corners(), 4);
    }

    #[test]
    fn a_ribbon_hangs_together_and_shows_its_flat_side() {
        let mut b = brush();
        let knots: Vec<_> = (0..12).map(|i| ([1.0e6 + 3.0, 99.0 + f64::from(i % 2) * 0.1, f64::from(i) * 4.0], 0.5, [1.0; 4])).collect();
        b.band(3, knots.iter().copied());
        assert_eq!(b.corners(), 11 * 4);
        for n in 1..11 {
            // The end of one piece is the start of the next.
            for (end, start) in [(1, 0), (2, 3)] {
                let (a, b) = (read(&b, (n - 1) * 4 + end).0, read(&b, n * 4 + start).0);
                assert_eq!(a[..3], b[..3]);
            }
        }
        let (a, c) = (read(&b, 20).0, read(&b, 23).0);
        let wide: f32 = (0..3).map(|i| (a[i] - c[i]).powi(2)).sum::<f32>().sqrt();
        assert!((wide - 1.0).abs() < 0.01, "{wide}");
    }

    #[test]
    fn the_dice_fall_evenly() {
        let all: Vec<_> = (0..4000).map(|i| dice(i % 20 - 10, i / 20 % 20, i / 400 - 5, 7)).collect();
        let mean = all.iter().sum::<f32>() / 4000.0;
        assert!((mean - 0.5).abs() < 0.02 && all.iter().all(|v| (0.0..=1.0).contains(v)), "{mean}");
        assert_eq!(dice(5, -3, 9, 1), dice(5, -3, 9, 1));
    }
}
