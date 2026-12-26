//! What the jet carries: missiles that home on what the seeker is locked on, and flares that draw
//! others' off. Only the rules; lib.rs has the world.

pub const MISSILES: u8 = 6;
pub const SALVOS: u8 = 8;
/// How far the seeker sees, and how wide: the cosine off the nose to find a target, and to keep it.
pub const SEES: f64 = 200.0;
const FINDS: f64 = 0.94;
const KEEPS: f64 = 0.86;
/// Ticks on one target until it is locked.
pub const LOCKS: u32 = 14;
/// How long a missile burns, how sharply it turns, in degrees a tick, and how near is a hit.
pub const BURNS: u32 = 110;
pub const TURNS: f64 = 13.0;
pub const NEAR: f64 = 2.6;
/// Ticks after a salvo in which its flares draw missiles off.
pub const DRAWS: u32 = 30;
/// Between two launches.
pub const PAUSE: u32 = 8;

/// The bays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rack {
    pub missiles: u8,
    pub salvos: u8,
    wait: [u32; 2],
    pause: u32,
}

impl Default for Rack {
    fn default() -> Self {
        Self { missiles: MISSILES, salvos: SALVOS, wait: [0; 2], pause: 0 }
    }
}

impl Rack {
    /// A tick: one by one they come back, quickly from the ground crew of a jet at rest.
    pub fn tick(&mut self, rest: bool) {
        self.pause = self.pause.saturating_sub(1);
        let [a, b] = if rest { [16, 8] } else { [140, 90] };
        let [first, second] = &mut self.wait;
        for (n, most, wait, each) in [
            (&mut self.missiles, MISSILES, first, a),
            (&mut self.salvos, SALVOS, second, b),
        ] {
            if *n >= most {
                *wait = 0;
                continue;
            }
            *wait += 1;
            if *wait >= each {
                *n += 1;
                *wait = 0;
            }
        }
    }
    /// Takes a missile, if there is one and the last is clear.
    pub fn launch(&mut self) -> bool {
        let can = self.missiles > 0 && self.pause == 0;
        if can {
            self.missiles -= 1;
            self.pause = PAUSE;
        }
        can
    }
    pub fn flare(&mut self) -> bool {
        let can = self.salvos > 0;
        self.salvos -= u8::from(can);
        can
    }
}

fn unit(v: [f64; 3]) -> Option<([f64; 3], f64)> {
    let long = v.iter().map(|v| v * v).sum::<f64>().sqrt();
    (long > 1.0e-6 && long.is_finite()).then(|| (v.map(|v| v / long), long))
}

/// How good a target something at `at` is, seen from `from` along `aim`, or None out of sight.
/// The one in hand is let go later than another is taken up.
pub fn worth(from: [f64; 3], aim: [f64; 3], at: [f64; 3], held: bool) -> Option<f64> {
    let (to, far) = unit(std::array::from_fn(|i| at[i] - from[i]))?;
    let off: f64 = (0..3).map(|i| to[i] * aim[i]).sum();
    if far > SEES * if held { 1.2 } else { 1.0 } || off < if held { KEEPS } else { FINDS } {
        return None;
    }
    Some(off - far / SEES * 0.05 + if held { 0.05 } else { 0.0 })
}

/// `go`, turned towards `to` by no more than `most` degrees, as long as it was.
pub fn steer(go: [f64; 3], to: [f64; 3], most: f64) -> [f64; 3] {
    let (Some((a, long)), Some((b, _))) = (unit(go), unit(to)) else { return go };
    let dot: f64 = (0..3).map(|i| a[i] * b[i]).sum::<f64>().clamp(-1.0, 1.0);
    let off = dot.acos();
    let most = most.to_radians();
    if off <= most {
        return b.map(|v| v * long);
    }
    // Across from `a` towards `b`; right behind, any side will do.
    let side = unit(std::array::from_fn(|i| b[i] - a[i] * dot)).map_or_else(
        || if a[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] },
        |s| s.0,
    );
    let (s, c) = most.sin_cos();
    let turned = std::array::from_fn(|i| a[i] * c + side[i] * s);
    unit(turned).map_or(go, |(v, _)| v.map(|v| v * long))
}

/// How a missile goes at `age`: it drops clear of the bay, then its motor takes it up to speed.
pub fn thrust(go: [f64; 3], age: u32) -> [f64; 3] {
    let Some((way, speed)) = unit(go) else { return go };
    way.map(|v| v * if age < 40 { (speed + 0.35).max(4.5) } else { speed })
}

/// Where the `n`th missile leaves the bay of a jet so far `above` the land, in the jet's own frame,
/// and how it is thrown: to the sides by turns, where its pilot sees it go, and down. That much in
/// its first tick, and less and less after. Close to the ground there is no room for that: from the
/// wheels it goes straight out over the runway, not into it.
pub fn thrown(n: u8, above: f64) -> ([f64; 3], [f64; 3]) {
    let room = (above / CLEAR).clamp(0.0, 1.0);
    ([0.0, 0.8 - 0.6 * room, 3.0], [if n % 2 == 0 { 0.8 } else { -0.8 }, -0.42 * room, 0.0])
}
/// Blocks above the land from where on a missile is thrown down as far as it goes.
const CLEAR: f64 = 3.0;

/// What is left of that a tick later.
pub fn eases(kick: [f64; 3]) -> [f64; 3] {
    kick.map(|v| v * 0.8)
}

/// How fast a missile leaves a jet that goes at `speed`.
pub fn leaves(speed: f64) -> f64 {
    speed + 1.6
}

/// The pilot's own missile as their phone flies it, from the press on: the server's comes a moment
/// later and is not shown to them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dart {
    pub id: u32,
    pub at: [f64; 3],
    /// Its flight, and what the bay's throw still adds to that.
    pub go: [f64; 3],
    kick: [f64; 3],
    pub age: u32,
    mark: Option<[f64; 3]>,
}

impl Dart {
    pub fn new(id: u32, at: [f64; 3], go: [f64; 3], kick: [f64; 3], mark: Option<[f64; 3]>) -> Self {
        Self { id, at, go, kick, age: 0, mark }
    }

    /// Where it is so much of a tick on.
    pub fn after(&self, partial: f64) -> [f64; 3] {
        std::array::from_fn(|i| self.at[i] + (self.go[i] + self.kick[i]) * partial)
    }

    /// A tick on, with what the seeker is on where it is now. False when it has got there or is
    /// spent.
    pub fn fly(&mut self, mark: Option<[f64; 3]>) -> bool {
        if let (Some(m), Some(new)) = (&mut self.mark, mark)
            && (0..3).all(|i| (m[i] - new[i]).abs() < 24.0)
        {
            // Not what it was turned to since.
            *m = new;
        }
        let next = self.after(1.0);
        let by = std::array::from_fn(|i| next[i] - self.at[i]);
        let there = self.mark.is_some_and(|m| passes(self.at, by, m).1 < NEAR);
        (self.at, self.kick) = (next, eases(self.kick));
        self.age += 1;
        self.go = thrust(self.go, self.age);
        if let Some(m) = self.mark.filter(|_| self.age > 2) {
            self.go = steer(self.go, std::array::from_fn(|i| m[i] - self.at[i]), TURNS);
        }
        !there && self.age < BURNS
    }
}

/// The nearest point to `p` on the way from `a` by `go`, and how near.
pub fn passes(a: [f64; 3], go: [f64; 3], p: [f64; 3]) -> ([f64; 3], f64) {
    let long: f64 = go.iter().map(|v| v * v).sum();
    let t = if long < 1.0e-9 { 0.0 } else { (0..3).map(|i| (p[i] - a[i]) * go[i]).sum::<f64>() / long };
    let at: [f64; 3] = std::array::from_fn(|i| a[i] + go[i] * t.clamp(0.0, 1.0));
    (at, (0..3).map(|i| (at[i] - p[i]).powi(2)).sum::<f64>().sqrt())
}

/// The angles something looks at that goes by `go`.
pub fn angles(go: [f64; 3]) -> [f32; 2] {
    let flat = go[0].hypot(go[2]);
    [(-go[0]).atan2(go[2]).to_degrees() as f32, (-go[1]).atan2(flat).to_degrees() as f32]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rack_empties_and_the_ground_crew_fills_it_fast() {
        let mut r = Rack::default();
        assert!(r.launch() && !r.launch(), "one at a time");
        for _ in 0..200 {
            r.pause = 0;
            r.launch();
            r.flare();
        }
        assert_eq!((r.missiles, r.salvos), (0, 0));
        assert!(!r.launch() && !r.flare());
        let mut slow = r;
        (0..100).for_each(|_| r.tick(true));
        (0..150).for_each(|_| slow.tick(false));
        assert_eq!((r.missiles, r.salvos), (MISSILES, SALVOS));
        assert_eq!((slow.missiles, slow.salvos), (1, 1));
    }

    #[test]
    fn a_missile_comes_round_onto_a_crossing_target() {
        for start in [[60.0, 20.0, 80.0], [-40.0, -30.0, 60.0], [0.0, 0.0, -50.0f64]] {
            let (mut at, mut go, mut target) = ([0.0f64; 3], [0.0, 0.0, 4.0f64], start);
            let hit = (0..BURNS).any(|_| {
                go = steer(go, std::array::from_fn(|i| target[i] - at[i]), TURNS);
                assert!((go.iter().map(|v| v * v).sum::<f64>().sqrt() - 4.0).abs() < 1.0e-9);
                let near = passes(at, go, target).1 < NEAR;
                at = std::array::from_fn(|i| at[i] + go[i]);
                target[0] += 1.1;
                near
            });
            assert!(hit, "{start:?} missed: {at:?} {target:?}");
        }
    }

    #[test]
    fn the_pilots_own_missile_leaves_at_once_and_goes_where_the_seeker_says() {
        // Ahead of a jet at full speed from its first tick on.
        let mut d = Dart::new(1, [0.0; 3], [0.0, 0.0, leaves(33.5)], thrown(1, 100.0).1, None);
        for tick in 1..BURNS {
            assert!(d.fly(Some([500.0, 0.0, 0.0])), "it goes straight on without a lock");
            assert!(d.at[2] > 33.5 * f64::from(tick) && d.at[0] < 0.0);
        }
        assert!((3.0..4.5).contains(&-d.at[0]) && (-3.0..-1.0).contains(&d.at[1]), "clear of the jet and no more: {:?}", d.at);
        assert!(!d.fly(None), "it burns out");
        // After something that crosses, and not after what the seeker is turned to next.
        let mut mark = [60.0, 10.0, 160.0];
        let mut d = Dart::new(2, [0.0; 3], [0.0, 0.0, leaves(3.0)], thrown(2, 100.0).1, Some(mark));
        let mut ticks = 0;
        while d.fly(Some(if ticks < 12 { mark } else { [-500.0, 0.0, 0.0] })) {
            if ticks < 12 {
                mark[0] += 1.0;
            }
            ticks += 1;
        }
        assert!(ticks < 60 && (0..3).all(|i| (d.at[i] - mark[i]).abs() < 12.0), "{ticks} {:?} {mark:?}", d.at);
    }

    #[test]
    fn a_missile_never_goes_into_the_ground_it_is_fired_over() {
        for cm in 0..1000 {
            let above = f64::from(cm) / 100.0;
            let (bay, kick) = thrown(0, above);
            let mut d = Dart::new(1, [bay[0], above + bay[1], bay[2]], [0.0, 0.0, leaves(1.0)], kick, None);
            while d.fly(None) {
                assert!(d.at[1] > 0.5, "from {above} up it is {} above the ground", d.at[1]);
            }
        }
        assert_eq!(thrown(1, -40.0), thrown(1, 0.0), "under a roof the land is above");
    }

    #[test]
    fn the_seeker_takes_what_is_ahead_and_holds_on_a_little_wider() {
        let aim = [0.0, 0.0, 1.0];
        let w = |at, held| worth([0.0; 3], aim, at, held);
        assert!(w([0.0, 0.0, 100.0], false).is_some());
        assert!(w([0.0, 0.0, -100.0], true).is_none() && w([0.0, 0.0, 230.0], false).is_none());
        assert!(w([45.0, 0.0, 100.0], false).is_none() && w([45.0, 0.0, 100.0], true).is_some());
        assert!(w([2.0, 0.0, 100.0], false) > w([20.0, 0.0, 60.0], false));
        assert_eq!(angles([0.0, 0.0, 1.0]), [0.0, 0.0]);
        assert!((angles([-1.0, 1.0, 0.0])[0] - 90.0).abs() < 1.0e-4 && (angles([-1.0, 1.0, 0.0])[1] + 45.0).abs() < 1.0e-4);
    }
}
