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
    /// How strong its warhead is, by the game's own measure: a stick of dynamite has 4.
    pub power: f32,
    /// Whether a pod under the jet goes on showing a missile, once it is on its way, what the
    /// crosshair is on.
    pub pod: bool,
    /// Ticks the laser that blinds missiles needs from one to the next, if there is one.
    pub laser: Option<u32>,
}

/// The F-22's: far ahead and far off.
pub const RAPTOR: Load =
    Load { missiles: 6, salvos: 8, sees: 200.0, finds: 0.94, keeps: 0.86, locks: [14, 14], burns: 110, turns: 13.0, power: 8.5, pod: false, laser: None };
/// The Su-57's: it finds a target 40 degrees off the nose, twice as wide as the F-22, and its missiles
/// come round harder and hit harder, but do not burn as long.
pub const FELON: Load =
    Load { missiles: 6, salvos: 6, sees: 220.0, finds: 0.766, keeps: 0.643, locks: [12, 26], burns: 85, turns: 18.0, power: 9.0, pod: false, laser: Some(400) };

/// The F-16's: the most, all in the open under its wings, and a pod to guide them to the ground with.
pub const FALCON: Load =
    Load { missiles: 8, salvos: 7, sees: 190.0, finds: 0.906, keeps: 0.80, locks: [13, 28], burns: 105, turns: 15.0, power: 8.5, pod: true, laser: None };

/// The SR-71 never carried a weapon: nothing but flares, and the longest look round.
pub const BLACKBIRD: Load =
    Load { missiles: 0, salvos: 8, sees: 340.0, finds: 1.0, keeps: 1.0, locks: [1, 1], burns: 0, turns: 0.0, power: 0.0, pod: false, laser: None };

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
/// How far off the crosshair finds a place on the ground, or a building, for one.
pub const REACHES: f64 = 420.0;
/// This near to that place a missile goes straight on, into whatever is there.
const THERE: f64 = 7.0;
/// What a missile does to someone it strikes, before its blast does the rest.
pub const STRIKES: f32 = 60.0;

/// What a warhead takes off the hull of a jet so many blocks from it, of 100: a hit is the end of
/// it, and further out its splinters still do harm.
pub fn harm(far: f64) -> f64 {
    let harm = 110.0 - 11.0 * far;
    if harm < 5.0 { 0.0 } else { harm.min(110.0) }
}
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
/// wheels it goes straight out over the runway, not into it. One without a bay lets go the missile
/// it still has `left` and one more of from under its wing.
pub fn thrown(craft: Craft, n: u8, left: u8, above: f64) -> ([f64; 3], [f64; 3]) {
    let room = (above / CLEAR).clamp(0.0, 1.0);
    if let Some(at) = craft.rail(left) {
        return (at, [at[0].signum() * 0.10, -0.24 * room, 0.0]);
    }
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
    aim: Aim,
    /// The kind of jet it left, and which of its missiles it is.
    pub craft: Craft,
    pub n: u8,
}

/// What a missile is let go at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Aim {
    /// Nothing: straight on.
    #[default]
    Ahead,
    /// What the seeker is locked on to.
    Locked([f64; 3]),
    /// A place on the ground, or a building.
    Ground([f64; 3]),
}

impl Aim {
    /// For one that is on the way from `at` by `by` to a place on the ground: where that is `now`, if
    /// a pod shows it, or straight on when it is as good as there.
    pub fn ground(place: [f64; 3], now: Option<[f64; 3]>, at: [f64; 3], by: [f64; 3]) -> Self {
        let place = now.unwrap_or(place);
        if passes(at, by, place).1 < THERE && (0..3).map(|i| (place[i] - at[i]) * by[i]).sum::<f64>() < THERE.powi(2) {
            Self::Ahead
        } else {
            Self::Ground(place)
        }
    }
}

impl Dart {
    pub fn new(craft: Craft, n: u8, id: u32, at: [f64; 3], go: [f64; 3], kick: [f64; 3], aim: Aim) -> Self {
        Self { id, at, go, kick, age: 0, aim, craft, n }
    }

    /// Whether the pod still shows it where to go.
    pub fn led(&self) -> bool {
        self.craft.frame().load.pod && matches!(self.aim, Aim::Ground(_))
    }

    /// Where it is so much of a tick on.
    pub fn after(&self, partial: f64) -> [f64; 3] {
        std::array::from_fn(|i| self.at[i] + (self.go[i] + self.kick[i]) * partial)
    }

    /// A tick on, with what the seeker is on where it is now, and the place on the ground that the
    /// crosshair is on. False when it has got there or is spent.
    pub fn fly(&mut self, mark: Option<[f64; 3]>, spot: Option<[f64; 3]>) -> bool {
        if let (Aim::Locked(m), Some(new)) = (&mut self.aim, mark)
            && (0..3).all(|i| (m[i] - new[i]).abs() < 24.0)
        {
            // Not what it was turned to since.
            *m = new;
        }
        let load = &self.craft.frame().load;
        let next = self.after(1.0);
        let by = std::array::from_fn(|i| next[i] - self.at[i]);
        let there = matches!(self.aim, Aim::Locked(m) if passes(self.at, by, m).1 < NEAR);
        if let Aim::Ground(place) = self.aim {
            self.aim = Aim::ground(place, spot.filter(|_| load.pod), self.at, by);
        }
        (self.at, self.kick) = (next, eases(self.kick));
        self.age += 1;
        self.go = thrust(self.go, self.age);
        if let Aim::Locked(m) | Aim::Ground(m) = self.aim
            && self.age > 2
        {
            self.go = steer(self.go, std::array::from_fn(|i| m[i] - self.at[i]), load.turns);
        }
        !there && self.age < load.burns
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
        let mut d = Dart::new(Craft::Raptor, 0, 1, [0.0; 3], [0.0, 0.0, leaves(33.5)], thrown(Craft::Raptor, 1, 5, 100.0).1, Aim::Ahead);
        for tick in 1..RAPTOR.burns {
            assert!(d.fly(Some([500.0, 0.0, 0.0]), Some([0.0, -500.0, 0.0])), "it goes straight on without a lock");
            assert!(d.at[2] > 33.5 * f64::from(tick) && d.at[0] < 0.0);
        }
        assert!((3.0..4.5).contains(&-d.at[0]) && (-3.0..-1.0).contains(&d.at[1]), "clear of the jet and no more: {:?}", d.at);
        assert!(!d.fly(None, None), "it burns out");
        // After something that crosses, and not after what the seeker is turned to next.
        let mut mark = [60.0, 10.0, 160.0];
        let mut d = Dart::new(Craft::Raptor, 0, 2, [0.0; 3], [0.0, 0.0, leaves(3.0)], thrown(Craft::Raptor, 2, 4, 100.0).1, Aim::Locked(mark));
        let mut ticks = 0;
        while d.fly(Some(if ticks < 12 { mark } else { [-500.0, 0.0, 0.0] }), None) {
            if ticks < 12 {
                mark[0] += 1.0;
            }
            ticks += 1;
        }
        assert!(ticks < 60 && (0..3).all(|i| (d.at[i] - mark[i]).abs() < 12.0), "{ticks} {:?} {mark:?}", d.at);
    }

    #[test]
    fn a_missile_never_goes_into_the_ground_it_is_fired_over() {
        for (craft, left) in Craft::ALL.into_iter().flat_map(|c| (0..c.frame().load.missiles).map(move |n| (c, n))) {
            for cm in 0..1000 {
                let above = f64::from(cm) / 100.0;
                let (bay, kick) = thrown(craft, 0, left, above);
                let mut d = Dart::new(craft, left, 1, [bay[0], above + bay[1], bay[2]], [0.0, 0.0, leaves(1.0)], kick, Aim::Ahead);
                while d.fly(None, None) {
                    assert!(d.at[1] > 0.5, "{craft:?}: from {above} up it is {} above the ground", d.at[1]);
                }
            }
            assert_eq!(thrown(craft, 1, left, -40.0), thrown(craft, 1, left, 0.0), "under a roof the land is above");
        }
        // From where it hung: both wings by turns, and the outermost are the last to go.
        let from = |left| thrown(Craft::Falcon, 0, left, 100.0).0;
        assert!(from(7)[0] * from(6)[0] < 0.0 && from(7)[0].abs() < 3.0 && from(0)[0].abs() > 4.0);
    }

    #[test]
    fn a_missile_goes_where_the_crosshair_was_on_the_ground_and_the_pods_where_it_is() {
        let ends = |craft: Craft, speed: f64, spot: fn(u32) -> [f64; 3]| {
            let (bay, kick) = thrown(craft, 0, 3, 100.0);
            let to = spot(0);
            let long = to.iter().map(|v| v * v).sum::<f64>().sqrt();
            let mut d = Dart::new(craft, 0, 1, bay, to.map(|v| v / long * leaves(speed)), kick, Aim::Ground(to));
            for tick in 1.. {
                let (was, on) = (d.at, d.fly(None, Some(spot(tick))));
                let y = to[1];
                if d.at[1] <= y {
                    // Where it goes into the ground.
                    let t = (was[1] - y) / (was[1] - d.at[1]);
                    return std::array::from_fn::<f64, 3, _>(|i| was[i] + (d.at[i] - was[i]) * t);
                }
                assert!(on, "it is spent: {:?}", d.at);
            }
            unreachable!()
        };
        let still = |_| [10.0, -90.0, 200.0];
        let along = |tick: u32| [10.0 + f64::from(tick.min(30)) * 1.5, -90.0, 200.0];
        for craft in Craft::ALL.into_iter().filter(|c| c.armed()) {
            for speed in [1.0, 3.4, 12.0] {
                let hit = ends(craft, speed, still);
                assert!((0..3).all(|i| (hit[i] - still(0)[i]).abs() < 2.5), "{craft:?} at {speed}: {hit:?}");
                // The crosshair moves on, and only the F-16's missile goes after it.
                let hit = ends(craft, speed.min(3.4), along);
                assert_eq!(hit[0] > 30.0, craft.frame().load.pod, "{craft:?}: {hit:?}");
            }
        }
    }

    #[test]
    fn a_hit_is_the_end_of_a_jet_and_a_near_one_is_not() {
        assert!(harm(0.0) > 100.0 && harm(0.8) > 100.0 && (60.0..95.0).contains(&harm(NEAR)) && harm(9.0) > 0.0 && harm(12.0) == 0.0);
        assert!(Craft::ALL.iter().filter(|c| c.armed()).all(|c| c.frame().load.power > 7.0), "more than a stick of dynamite, and more than before");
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
