//! Which way something points, as one rotation: there is no way up it cannot take, and none
//! where the angles run out. Its own axes: x to the left, y up, z ahead. No game types.

type P = [f64; 3];

/// A unit quaternion, x y z w.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn(pub [f64; 4]);

impl Default for Turn {
    fn default() -> Self {
        Self([0.0, 0.0, 0.0, 1.0])
    }
}

impl Turn {
    /// By `degrees` about axis 0, 1 or 2.
    fn about(axis: usize, degrees: f64) -> Self {
        let (s, c) = (degrees.to_radians() / 2.0).sin_cos();
        let mut q = [0.0, 0.0, 0.0, c];
        q[axis] = s;
        Self(q)
    }
    /// From the game's angles, in degrees: rolled (left wing up), pitched (down), then turned
    /// (right).
    pub fn new(yaw: f32, pitch: f32, roll: f32) -> Self {
        Self::about(1, -f64::from(yaw)).then(Self::about(0, pitch.into())).then(Self::about(2, roll.into()))
    }
    /// This, with `b` made first, or about this one's own axes.
    fn then(self, b: Self) -> Self {
        let ([ax, ay, az, aw], [bx, by, bz, bw]) = (self.0, b.0);
        Self([
            aw * bx + ax * bw + ay * bz - az * by,
            aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw,
            aw * bw - ax * bx - ay * by - az * bz,
        ])
        .unit()
    }
    fn unit(self) -> Self {
        let long = self.0.iter().map(|v| v * v).sum::<f64>().sqrt();
        if long > 1.0e-9 && long.is_finite() { Self(self.0.map(|v| v / long)) } else { Self::default() }
    }
    /// Nose down and left wing up by so many degrees, as the pilot sees it.
    pub fn pull(self, pitch: f32, roll: f32) -> Self {
        self.then(Self::about(0, pitch.into())).then(Self::about(2, roll.into()))
    }
    /// Turned right about its own upright.
    pub fn aside(self, right: f32) -> Self {
        self.then(Self::about(1, -f64::from(right)))
    }
    /// Turned right about the world's upright.
    pub fn head(self, yaw: f32) -> Self {
        Self::about(1, -f64::from(yaw)).then(self)
    }
    /// By `degrees` about `axis`, a unit vector.
    pub fn round(axis: P, degrees: f64) -> Self {
        let (s, c) = (degrees.to_radians() / 2.0).sin_cos();
        Self([axis[0] * s, axis[1] * s, axis[2] * s, c]).unit()
    }
    /// This one, turned as a whole by `b` in the world.
    pub fn within(self, b: Self) -> Self {
        b.then(self)
    }
    /// The turn that takes this one to `b` the short way, as this one sees it: its axis, as long
    /// as it has degrees. Down, left and left wing up are positive.
    pub fn to(self, b: Self) -> P {
        let [x, y, z, w] = self.0;
        let [x, y, z, w] = Self([-x, -y, -z, w]).then(b).0;
        let sign = if w < 0.0 { -1.0 } else { 1.0 };
        let (s, w) = ((x * x + y * y + z * z).sqrt(), w * sign);
        let by = if s < 1.0e-9 { 0.0 } else { sign * 2.0 * s.atan2(w).to_degrees() / s };
        [x * by, y * by, z * by]
    }
    /// This one, turned by such a turn.
    pub fn by(self, v: P) -> Self {
        let long = v.iter().map(|v| v * v).sum::<f64>().sqrt();
        if long < 1.0e-9 { self } else { self.then(Self::round(v.map(|v| v / long), long)) }
    }
    pub fn ahead(&self) -> P {
        self.apply([0.0, 0.0, 1.0])
    }
    pub fn up(&self) -> P {
        self.apply([0.0, 1.0, 0.0])
    }
    pub fn apply(&self, v: P) -> P {
        let [x, y, z, w] = self.0;
        let cross = |a: P, b: P| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let t = cross([x, y, z], v).map(|c| c * 2.0);
        let u = cross([x, y, z], t);
        std::array::from_fn(|i| v[i] + t[i] * w + u[i])
    }
    pub fn undo(&self, v: P) -> P {
        let [x, y, z, w] = self.0;
        Self([-x, -y, -z, w]).apply(v)
    }
    /// How far off `b` points, in degrees.
    pub fn off(self, b: Self) -> f32 {
        let near = (0..4).map(|i| self.0[i] * b.0[i]).sum::<f64>().abs().min(1.0);
        (near.acos() * 2.0).to_degrees() as f32
    }
    /// Part of the way to `b`, the short way.
    pub fn toward(self, b: Self, part: f64) -> Self {
        let near = (0..4).map(|i| self.0[i] * b.0[i]).sum::<f64>();
        let sign = if near < 0.0 { -1.0 } else { 1.0 };
        Self(std::array::from_fn(|i| self.0[i] * (1.0 - part) + b.0[i] * sign * part)).unit()
    }
    /// Yaw, pitch and roll. Straight up or down any yaw will do: it keeps `yaw`.
    pub fn angles(&self, yaw: f32) -> [f32; 3] {
        let f = self.apply([0.0, 0.0, 1.0]);
        let flat = f[0].hypot(f[2]);
        let yaw = if flat < 1.0e-5 { f64::from(yaw) } else { (-f[0]).atan2(f[2]).to_degrees() };
        let pitch = (-f[1]).atan2(flat).to_degrees();
        let level = Self::new(yaw as f32, pitch as f32, 0.0);
        let left = level.undo(self.apply([1.0, 0.0, 0.0]));
        [yaw as f32, pitch as f32, left[1].atan2(left[0]).to_degrees() as f32]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apart(a: Turn, b: Turn) -> f64 {
        let near = (0..4).map(|i| a.0[i] * b.0[i]).sum::<f64>().abs().min(1.0);
        near.acos().to_degrees() * 2.0
    }

    #[test]
    fn angles_come_back_at_every_attitude() {
        for yaw in (-170..=180).step_by(35) {
            for pitch in (-90..=90).step_by(15) {
                for roll in (-170..=180).step_by(25) {
                    let t = Turn::new(yaw as f32, pitch as f32, roll as f32);
                    let [y, p, r] = t.angles(12.0);
                    assert!(apart(t, Turn::new(y, p, r)) < 0.01, "{yaw} {pitch} {roll}: {y} {p} {r}");
                }
            }
        }
    }

    #[test]
    fn the_axes_are_the_games() {
        let t = Turn::new(90.0, 0.0, 0.0).apply([0.0, 0.0, 1.0]);
        assert!((t[0] + 1.0).abs() < 1e-9, "yaw 90 is west: {t:?}");
        assert!(Turn::new(0.0, 30.0, 0.0).apply([0.0, 0.0, 1.0])[1] < -0.49);
        assert!(Turn::new(0.0, 0.0, 30.0).apply([1.0, 0.0, 0.0])[1] > 0.49);
        assert_eq!(Turn::default().head(30.0).angles(0.0)[0].round(), 30.0);
    }

    #[test]
    fn to_and_by_undo_each_other() {
        let all: Vec<_> = (0..40).map(|i| Turn::new(i as f32 * 37.0, i as f32 * 53.0 % 180.0 - 90.0, i as f32 * 71.0)).collect();
        for a in &all {
            for b in &all {
                let v = a.to(*b);
                let long = v.iter().map(|v| v * v).sum::<f64>().sqrt();
                assert!(apart(a.by(v), *b) < 1.0e-4 && long <= 180.01, "{v:?}");
                assert!((long - f64::from(a.off(*b))).abs() < 0.1, "{long} {}", a.off(*b));
            }
        }
        let level = Turn::default();
        assert!(level.to(Turn::new(0.0, 20.0, 0.0))[0] > 19.9, "down");
        assert!(level.to(Turn::new(20.0, 0.0, 0.0))[1] < -19.9, "right");
        assert!(level.to(Turn::new(0.0, 0.0, 20.0))[2] > 19.9, "left wing up");
        let turned = Turn::new(0.0, 40.0, 0.0).within(Turn::round([0.0, 1.0, 0.0], -30.0));
        assert!(apart(turned, Turn::new(30.0, 40.0, 0.0)) < 1.0e-4);
    }

    #[test]
    fn a_loop_goes_all_the_way_round_without_a_jump() {
        let mut t = Turn::new(40.0, 0.0, 0.0);
        let (start, mut last) = (t, t);
        for i in 1..=90 {
            t = t.pull(-4.0, 0.0);
            let [y, p, r] = t.angles(0.0);
            let told = Turn::new(y, p, r);
            assert!((apart(last, told) - 4.0).abs() < 0.05, "step {i}");
            assert!((apart(last, last.toward(told, 0.5)) - 2.0).abs() < 0.05);
            last = told;
        }
        assert!(apart(start, t) < 0.01);
    }
}
