//! What is measured, where, and for how long. The first four flights are over the places, and at the
//! speed, of Sunrise's own standard benchmark: seed 1234, so that the numbers can be put side by side.

/// The world's seed that the places are chosen for.
pub const SEED: i64 = 1234;
/// Blocks a flight is long, and seconds it takes.
const FAR: f64 = 192.0;
const FLIGHT: f64 = 12.0;
/// The middle of the floor that is built high in the air for the scenes with mobs, particles and blocks.
pub const FLOOR: [i32; 3] = [-300, 280, -420];
/// From its middle to its edge.
pub const HALF: i32 = 24;
/// The heat test: this many turns on the spot, each of this many seconds.
pub const TURNS: u32 = 20;
pub const TURN: f64 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The four flights.
    Quick,
    /// All there is.
    Full,
    /// Ten minutes of the same, to see what heat does.
    Heat,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Quick => "Quick",
            Mode::Full => "Everything",
            Mode::Heat => "Heat",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Mode::Quick => "quick",
            Mode::Full => "everything",
            Mode::Heat => "heat",
        }
    }
}

/// What goes on in the air above the floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Crowd,
    Particles,
    Blocks,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// The phone by itself: processor, memory, storage.
    Device,
    /// Land that nobody has seen: how fast it is made.
    NewLand,
    /// The same land again, once the game has put it away: how fast it is read.
    SavedLand,
    Flight { from: [f64; 3], to: [f64; 3], pitch: f32 },
    Floor(Act),
    /// On the spot over the village, turning.
    Turning,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    /// Its name in a report.
    pub key: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub night: bool,
    /// Drawn with half the pixels each way, to tell whether pixels are what holds it back.
    pub half: bool,
    /// Whether it counts for the average of the run.
    pub counts: bool,
    pub seconds: f64,
}

const fn flight(key: &'static str, name: &'static str, from: [f64; 3], to: [f64; 3], pitch: f32) -> Stage {
    let kind = Kind::Flight { from, to, pitch };
    Stage { key, name, kind, night: false, half: false, counts: true, seconds: FLIGHT }
}

const VILLAGE: Stage = flight("village", "Village", [-960.0, 125.0, 80.0], [-960.0, 125.0, 272.0], 35.0);
const FOREST: Stage = flight("forest", "Forest", [-1100.0, 120.0, -560.0], [-1100.0, 120.0, -368.0], 25.0);
const OCEAN: Stage = flight("ocean", "Ocean", [-300.0, 85.0, -420.0], [-300.0, 85.0, -228.0], 10.0);
const MOUNTAIN: Stage = flight("mountain", "Mountain", [560.0, 260.0, 860.0], [752.0, 260.0, 860.0], 30.0);

const fn other(key: &'static str, name: &'static str, kind: Kind, counts: bool, seconds: f64) -> Stage {
    Stage { key, name, kind, night: false, half: false, counts, seconds }
}

pub fn stages(mode: Mode, half: bool) -> Vec<Stage> {
    let flights = [VILLAGE, FOREST, OCEAN, MOUNTAIN];
    match mode {
        Mode::Quick => flights.to_vec(),
        Mode::Heat => vec![other("heat", "Heat", Kind::Turning, true, TURNS as f64 * TURN)],
        Mode::Full => {
            let mut all = vec![
                other("device", "Phone", Kind::Device, false, 0.0),
                other("new_land", "New land", Kind::NewLand, false, 0.0),
            ];
            all.extend(flights);
            all.push(Stage { key: "night_rain", name: "Rain at night", night: true, ..VILLAGE });
            if half {
                all.push(Stage { key: "half_pixels", name: "Half resolution", half: true, counts: false, ..VILLAGE });
            }
            all.push(other("crowd", "200 mobs", Kind::Floor(Act::Crowd), true, FLIGHT));
            all.push(other("particles", "Particles", Kind::Floor(Act::Particles), true, FLIGHT));
            all.push(other("blocks", "Block changes", Kind::Floor(Act::Blocks), true, FLIGHT));
            all.push(other("saved_land", "Saved land", Kind::SavedLand, false, 0.0));
            all
        }
    }
}

/// The `n`th place to look for land that nobody has seen. The furthest view does not reach the next.
pub fn new_land(n: u32) -> Pose {
    Pose { at: [30_000.5 + 2048.0 * f64::from(n), 200.0, 30_000.5], yaw: 0.0, pitch: 30.0 }
}

impl Stage {
    /// Where it is looked at from, `t` seconds in.
    pub fn pose(&self, t: f64) -> Pose {
        match self.kind {
            Kind::Flight { from, to, pitch } => {
                let part = (t / FLIGHT).clamp(0.0, 1.0);
                let step: [f64; 3] = std::array::from_fn(|i| to[i] - from[i]);
                let yaw = (-step[0]).atan2(step[2]).to_degrees() as f32;
                Pose { at: std::array::from_fn(|i| from[i] + step[i] * part), yaw, pitch }
            }
            Kind::Floor(_) => {
                // A slow walk round it, looking at its middle.
                let turn = (t * 6.0 + 180.0).to_radians();
                let [x, y, z] = FLOOR.map(f64::from);
                let away = f64::from(HALF) + 8.0;
                let at = [x - turn.sin() * away, y + 16.0, z + turn.cos() * away];
                Pose { at, yaw: ((turn.to_degrees() + 180.0) % 360.0) as f32, pitch: 24.0 }
            }
            Kind::Turning => {
                let Kind::Flight { from, pitch, .. } = VILLAGE.kind else { unreachable!() };
                Pose { at: from, yaw: ((t / TURN * 360.0) % 360.0) as f32, pitch }
            }
            Kind::Device | Kind::NewLand | Kind::SavedLand => new_land(0),
        }
    }

    /// Where to wait for the land before it starts, the last being where it starts. A flight's whole
    /// way is seen first: otherwise the first run in a world would also measure the making of its land.
    pub fn stops(&self, distance: i32) -> Vec<Pose> {
        let Kind::Flight { .. } = self.kind else { return vec![self.pose(0.0)] };
        if self.night || self.half {
            return vec![self.pose(0.0)];
        }
        let reach = f64::from(distance.clamp(2, 32)) * 16.0 * 0.75;
        let legs = (FAR / reach).ceil().max(1.0) as u32;
        (0..=legs).rev().map(|i| self.pose(FLIGHT * f64::from(i) / f64::from(legs))).collect()
    }
}

/// How many columns of land a full view at `distance` has at the least.
pub fn columns(distance: i32) -> usize {
    (0.8 * std::f64::consts::PI * f64::from(distance).powi(2)) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flights_are_as_long_and_as_fast_as_sunrises() {
        for s in stages(Mode::Quick, true) {
            let (a, b) = (s.pose(0.0), s.pose(FLIGHT));
            let far: f64 = (0..3).map(|i| (b.at[i] - a.at[i]).powi(2)).sum::<f64>().sqrt();
            assert_eq!(far, FAR, "{}", s.name);
            assert_eq!(s.pose(99.0), b, "it does not fly on");
        }
        assert_eq!(VILLAGE.pose(6.0), Pose { at: [-960.0, 125.0, 176.0], yaw: 0.0, pitch: 35.0 });
        assert_eq!(MOUNTAIN.pose(0.0).yaw, -90.0);
    }

    #[test]
    fn the_way_is_seen_before_it_is_flown() {
        assert_eq!(VILLAGE.stops(32), [VILLAGE.pose(12.0), VILLAGE.pose(0.0)]);
        let stops = VILLAGE.stops(6);
        assert_eq!(stops.last(), Some(&VILLAGE.pose(0.0)));
        for pair in stops.windows(2) {
            assert!((pair[0].at[2] - pair[1].at[2]).abs() <= 6.0 * 16.0 * 0.75);
        }
    }

    #[test]
    fn everything_has_everything_once() {
        let all = stages(Mode::Full, true);
        let mut keys: Vec<_> = all.iter().map(|s| s.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!((keys.len(), all.len()), (12, 12));
        assert_eq!(stages(Mode::Full, false).len(), 11);
        for kind in [Kind::Device, Kind::NewLand, Kind::SavedLand] {
            assert_eq!(all.iter().filter(|s| s.kind == kind).count(), 1);
        }
        // Saved land needs the new land to be made, and left, first.
        let at = |key| all.iter().position(|s| s.key == key).unwrap();
        assert!(at("new_land") + 4 < at("saved_land"));
    }

    #[test]
    fn the_floor_is_looked_at_from_outside() {
        let s = other("x", "x", Kind::Floor(Act::Crowd), true, 12.0);
        for t in [0.0, 5.0, 12.0] {
            let p = s.pose(t);
            let to = [f64::from(FLOOR[0]) - p.at[0], f64::from(FLOOR[2]) - p.at[2]];
            let yaw = f64::from(p.yaw).to_radians();
            // The way it looks, along the ground, is the way to the middle.
            let ahead = (-yaw.sin() * to[0] + yaw.cos() * to[1]) / to[0].hypot(to[1]);
            assert!(ahead > 0.999, "{t}: {ahead}");
            assert!(to[0].hypot(to[1]) > f64::from(HALF));
        }
    }
}
