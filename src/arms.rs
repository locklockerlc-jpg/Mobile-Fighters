//! What a jet carries: missiles that home on what the seeker is locked on, and flares that draw
//! others' off. Only the rules; lib.rs has the world.

use super::craft::Craft;

/// What one kind of jet carries.
#[derive(Clone, Copy, Debug)]
pub struct Load {
    pub missiles: u8,
    pub salvos: u8,
    /// How far the seeker sees, and how wide: the cosine off the nose to find a target, and to keep it.
    pub sees: f64,
    finds: f64,
    keeps: f64,
    /// Ticks on one target until it is locked, and on an F-22, which is hard to see.
    locks: [u32; 2],
    /// How long a missile burns, and how sharply it turns, in degrees a tick.
    pub burns: u32,
    pub turns: f64,
    /// Ticks the laser that blinds missiles needs from one to the next, if there is one.
    pub laser: Option<u32>,
}

/// The F-22's: far ahead and far off.
pub const RAPTOR: Load =
    Load { missiles: 6, salvos: 8, sees: 200.0, finds: 0.94, keeps: 0.86, locks: [14, 14], burns: 110, turns: 13.0, laser: None };
/// The Su-57's: it finds a target 40 degrees off the nose, twice as wide as the F-22, and its missiles
/// come round harder, but do not burn as long.
pub const FELON: Load =
    Load { missiles: 6, salvos: 6, sees: 220.0, finds: 0.766, keeps: 0.643, locks: [12, 26], burns: 85, turns: 18.0, laser: Some(400) };

impl Load {
    /// Ticks until something is locked, a jet of kind `on` or anything else.
    pub fn locks(&self, on: Option<Craft>) -> u32 {
        self.locks[usize::from(on == Some(Craft::Raptor))]
    }

    /// Half the size of the box that holds all it may see, of how far that is.
    pub fn wide(&self) -> f64 {
        self.finds.acos().sin().max(0.62)
    }
}

/// How near a missile gets for a hit.
pub const NEAR: f64 = 2.6;
/// How near the laser lets one come.
pub const DAZZLES: f64 = 70.0;
/// Ticks after a salvo in which its flares draw missiles off.
pub const DRAWS: u32 = 30;
/// Between two launches.
pub const PAUSE: u32 = 8;

/// The bays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rack {
    craft: Craft,
    pub missiles: u8,
    pub salvos: u8,
    wait: [u32; 2],
    pause: u32,
    /// Ticks until the laser is ready again.
    laser: u32,
}

impl Default for Rack {
    fn default() -> Self {
        Self::of(Craft::default())
    }
}

impl Rack {
    /// A jet's, full.
    pub fn of(craft: Craft) -> Self {
        let load = &craft.frame().load;
        Self { craft, missiles: load.missiles, salvos: load.salvos, wait: [0; 2], pause: 0, laser: 0 }
    }

    /// How far the laser is on the way to its next shot, 0 to 1. None without one.
    pub fn charged(&self) -> Option<f32> {
        self.craft.frame().load.laser.map(|all| 1.0 - self.laser as f32 / all as f32)
    }

    /// The laser blinds a missile, if it is ready.
    pub fn dazzle(&mut self) -> bool {
        let all = self.craft.frame().load.laser.filter(|_| self.laser == 0);
        self.laser = all.unwrap_or(self.laser);
        all.is_some()
    }

    /// A tick: one by one they come back, quickly from the ground crew of a jet at rest.
    pub fn tick(&mut self, rest: bool) {
        let load = &self.craft.frame().load;
        self.pause = self.pause.saturating_sub(1);
        self.laser = self.laser.saturating_sub(1);
        let [a, b] = if rest { [16, 8] } else { [140, 90] };
        let [first, second] = &mut self.wait;
        for (n, most, wait, each) in [
            (&mut self.missiles, load.missiles, first, a),
            (&mut self.salvos, load.salvos, second, b),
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
pub fn worth(load: &Load, from: [f64; 3], aim: [f64; 3], at: [f64; 3], held: bool) -> Option<f64> {
    let (to, far) = unit(std::array::from_fn(|i| at[i] - from[i]))?;
    let off: f64 = (0..3).map(|i| to[i] * aim[i]).sum();
    if far > load.sees * if held { 1.2 } else { 1.0 } || off < if held { load.keeps } else { load.finds } {
        return None;
    }
    Some(off - far / load.sees * 0.05 + if held { 0.05 } else { 0.0 })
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
    /// The kind of jet it left.
    craft: Craft,
}

impl Dart {
    pub fn new(craft: Craft, id: u32, at: [f64; 3], go: [f64; 3], kick: [f64; 3], mark: Option<[f64; 3]>) -> Self {
        Self { id, at, go, kick, age: 0, mark, craft }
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
            self.go = steer(self.go, std::array::from_fn(|i| m[i] - self.at[i]), self.craft.frame().load.turns);
        }
        !there && self.age < self.craft.frame().load.burns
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
        assert_eq!((r.missiles, r.salvos), (RAPTOR.missiles, RAPTOR.salvos));
        assert_eq!((slow.missiles, slow.salvos), (1, 1));
    }

    #[test]
    fn only_the_su_57_blinds_missiles_and_its_laser_has_to_charge() {
        let mut r = Rack::of(Craft::Raptor);
        assert!(!r.dazzle() && r.charged().is_none());
        let mut r = Rack::of(Craft::Felon);
        assert!(r.charged() == Some(1.0) && r.dazzle() && !r.dazzle());
        assert_eq!(r.charged(), Some(0.0));
        let ticks = (1..).find(|_| {
            r.tick(false);
            r.dazzle()
        });
        assert_eq!(ticks, FELON.laser);
        assert_eq!((r.missiles, r.salvos), (FELON.missiles, FELON.salvos));
    }

    #[test]
    fn the_su_57_sees_wider_and_the_f_22_is_harder_to_lock_on_to() {
        let aside = |load: &Load, held| worth(load, [0.0; 3], [0.0, 0.0, 1.0], [70.0, 0.0, 100.0], held).is_some();
        assert!(aside(&FELON, false) && aside(&FELON, true) && !aside(&RAPTOR, false));
        assert!(FELON.locks(Some(Craft::Raptor)) > FELON.locks(None) && FELON.locks(None) < RAPTOR.locks(None));
        assert_eq!(RAPTOR.locks(Some(Craft::Raptor)), RAPTOR.locks(None));
        // The box it looks through holds all it may see.
        for load in [RAPTOR, FELON] {
            for deg in 0..90 {
                let (s, c) = f64::from(deg).to_radians().sin_cos();
                let at = [s * load.sees * 0.99, 0.0, c * load.sees * 0.99];
                if worth(&load, [0.0; 3], [0.0, 0.0, 1.0], at, false).is_some() {
                    assert!(at[0] <= load.sees * load.wide() && (at[2] - load.sees / 2.0).abs() <= load.sees * load.wide(), "{deg}");
                }
            }
        }
    }

    #[test]
    fn a_missile_comes_round_onto_a_crossing_target() {
        for start in [[60.0, 20.0, 80.0], [-40.0, -30.0, 60.0], [0.0, 0.0, -50.0f64]] {
            let (mut at, mut go, mut target) = ([0.0f64; 3], [0.0, 0.0, 4.0f64], start);
            let hit = (0..RAPTOR.burns).any(|_| {
                go = steer(go, std::array::from_fn(|i| target[i] - at[i]), RAPTOR.turns);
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
        let mut d = Dart::new(Craft::Raptor, 1, [0.0; 3], [0.0, 0.0, leaves(33.5)], thrown(1, 100.0).1, None);
        for tick in 1..RAPTOR.burns {
            assert!(d.fly(Some([500.0, 0.0, 0.0])), "it goes straight on without a lock");
            assert!(d.at[2] > 33.5 * f64::from(tick) && d.at[0] < 0.0);
        }
        assert!((3.0..4.5).contains(&-d.at[0]) && (-3.0..-1.0).contains(&d.at[1]), "clear of the jet and no more: {:?}", d.at);
        assert!(!d.fly(None), "it burns out");
        // After something that crosses, and not after what the seeker is turned to next.
        let mut mark = [60.0, 10.0, 160.0];
        let mut d = Dart::new(Craft::Raptor, 2, [0.0; 3], [0.0, 0.0, leaves(3.0)], thrown(2, 100.0).1, Some(mark));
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
            let mut d = Dart::new(Craft::Raptor, 1, [bay[0], above + bay[1], bay[2]], [0.0, 0.0, leaves(1.0)], kick, None);
            while d.fly(None) {
                assert!(d.at[1] > 0.5, "from {above} up it is {} above the ground", d.at[1]);
            }
        }
        assert_eq!(thrown(1, -40.0), thrown(1, 0.0), "under a roof the land is above");
    }

    #[test]
    fn the_seeker_takes_what_is_ahead_and_holds_on_a_little_wider() {
        let aim = [0.0, 0.0, 1.0];
        let w = |at, held| worth(&RAPTOR, [0.0; 3], aim, at, held);
        assert!(w([0.0, 0.0, 100.0], false).is_some());
        assert!(w([0.0, 0.0, -100.0], true).is_none() && w([0.0, 0.0, 230.0], false).is_none());
        assert!(w([45.0, 0.0, 100.0], false).is_none() && w([45.0, 0.0, 100.0], true).is_some());
        assert!(w([2.0, 0.0, 100.0], false) > w([20.0, 0.0, 60.0], false));
        assert_eq!(angles([0.0, 0.0, 1.0]), [0.0, 0.0]);
        assert!((angles([-1.0, 1.0, 0.0])[0] - 90.0).abs() < 1.0e-4 && (angles([-1.0, 1.0, 0.0])[1] + 45.0).abs() < 1.0e-4);
    }
}
