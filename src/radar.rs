//! Terrain following, for flying faster than the world loads. The world's own generator tells
//! what the land ahead will be without making it, on a thread of its own, and the jet is lifted
//! over it in time.
use mod_api::DetachedChunkGenerator;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How far ahead it looks, in blocks: two seconds at 670 a second, and as long at any greater speed.
pub const LOOK: f64 = 1360.0;
pub fn look(speed: f64) -> f64 {
    (speed * 40.0).max(LOOK)
}
/// Blocks kept between the land and the wheels: over loaded land, and over land foretold
/// without its trees.
pub const CLEAR_SEEN: f64 = 9.0;
pub const CLEAR_TOLD: f64 = 26.0;
/// With the radar off: over land that has not come yet, no more than its trees need.
const CLEAR_UNSEEN: f64 = 11.0;
/// The steepest it climbs and sinks by itself, in blocks up per block along.
const CLIMB: f64 = 0.7;
const SINK: f64 = 0.45;
/// It never aims lower than this: a little over the sea.
const LOWEST: f64 = 72.0;
const ASKED_AT_ONCE: usize = 48;
/// How far to each side it looks, for the wings and for slopes that rise beside the path.
const ASIDE: f64 = 13.0;
const KEPT: usize = 30_000;

/// The height the pilot asks for, and the one that clears the land.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Guide {
    pub wish: Option<f64>,
}

impl Guide {
    /// For `ticks` of a tick: from height `y`, moving `along` over the ground and asked to climb
    /// `up`, how much to climb, all a tick. `needs` are heights to clear, each with its distance
    /// ahead.
    pub fn climb(&mut self, y: f64, along: f64, up: f64, needs: impl Iterator<Item = (f64, f64)>, ticks: f32) -> f64 {
        let mut wish = self.wish.unwrap_or(y) + up * f64::from(ticks);
        if up > 0.0 {
            // Pulling up starts from where the jet is, not from under the hill it is over.
            wish = wish.max(y + up);
        }
        let wish = wish.max(LOWEST);
        self.wish = Some(wish);
        // Up there a tick early: between ticks the way is a straight line.
        let floor = needs.map(|(d, h)| h - (d - along * 2.0).max(0.0) * CLIMB).fold(f64::NEG_INFINITY, f64::max);
        let climb = wish.max(floor) - y;
        // Up as fast as it takes, but never in a single jump; down gently.
        climb.clamp(-(along * SINK).max(up.abs()), (along * 1.2).max(up.abs()))
    }
}

/// With the radar off nothing holds the jet up but land that has not come yet, which its pilot
/// cannot see: over that it is lifted late, and just enough. How much to climb, asked for `up`.
pub fn lift(y: f64, along: f64, up: f64, unseen: impl Iterator<Item = (f64, f64)>) -> f64 {
    let floor = unseen
        .map(|(d, h)| h + CLEAR_UNSEEN - (d - along * 2.0).max(0.0) * 1.2)
        .fold(f64::NEG_INFINITY, f64::max);
    if y + up >= floor { up } else { (floor - y).min((along * 1.3).max(20.0)).max(up) }
}

type Heights<L> = HashMap<(L, i32, i32), Option<i32>>;

/// The foretold heights, by level and chunk, filled in by the thread.
pub struct Radar<L> {
    known: Arc<Mutex<Heights<L>>>,
    ask: SyncSender<(DetachedChunkGenerator, L, Vec<(i32, i32)>)>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<L: Copy + Eq + Hash + Send + 'static> Radar<L> {
    /// None where no thread can be had: the jet then clears only the land that is loaded.
    pub fn start() -> Option<Self> {
        let known: Arc<Mutex<Heights<L>>> = Arc::default();
        let (ask, asked) = sync_channel::<(DetachedChunkGenerator, L, Vec<(i32, i32)>)>(2);
        let store = known.clone();
        std::thread::Builder::new()
            .name("mobile-fighters-radar".into())
            .spawn(move || {
                while let Ok((generator, level, chunks)) = asked.recv() {
                    // Asked twice while it was busy: the first answer will do.
                    let chunks: Vec<_> = {
                        let known = lock(&store);
                        chunks.into_iter().filter(|(x, z)| !known.contains_key(&(level, *x, *z))).collect()
                    };
                    for few in chunks.chunks(12) {
                        let columns: Vec<_> = few.iter().map(|(x, z)| (x * 16 + 8, z * 16 + 8)).collect();
                        // Half of them on a second thread.
                        let (a, b) = columns.split_at(columns.len() / 2);
                        let (a, b) = std::thread::scope(|s| {
                            let a = s.spawn(|| generator.sample_surface_columns(a));
                            let b = generator.sample_surface_columns(b);
                            (a.join(), b)
                        });
                        let (Ok(Ok(mut found)), Ok(b)) = (a, b) else { break };
                        found.extend(b);
                        let mut known = lock(&store);
                        for (&(x, z), c) in few.iter().zip(found) {
                            known.insert((level, x, z), c.map(|c| c.height.max(c.water.unwrap_or(c.height))));
                        }
                    }
                }
            })
            .ok()?;
        Some(Self { known, ask })
    }

    /// What is foretold along the way from `at` towards `aim` (a level unit vector) and `look` blocks
    /// far, as distance and height, and asks for what is missing, nearest first.
    pub fn sweep(
        &self,
        level: L,
        at: [f64; 3],
        aim: [f64; 2],
        look: f64,
        generator: impl FnOnce() -> Option<DetachedChunkGenerator>,
    ) -> Vec<(f64, f64)> {
        let mut known = lock(&self.known);
        if known.len() > KEPT {
            known.clear();
        }
        let (mut out, mut missing) = (Vec::new(), Vec::new());
        let mut last = [None; 3];
        for step in 0..(look / 8.0) as i32 * 3 {
            let d = f64::from(step / 3) * 8.0;
            let lane = (step % 3) as usize;
            let side = (lane as f64 - 1.0) * ASIDE;
            let chunk = (
                (at[0] + aim[0] * d - aim[1] * side).floor() as i32 >> 4,
                (at[2] + aim[1] * d + aim[0] * side).floor() as i32 >> 4,
            );
            if last[lane].replace(chunk) == Some(chunk) || missing.contains(&chunk) {
                continue;
            }
            match known.get(&(level, chunk.0, chunk.1)) {
                Some(Some(h)) => out.push((d, f64::from(*h))),
                Some(None) => {}
                None if missing.len() < ASKED_AT_ONCE => missing.push(chunk),
                None => {}
            }
        }
        drop(known);
        if !missing.is_empty()
            && let Some(generator) = generator()
        {
            // Busy with the last question: asked again next tick, from further on.
            let _ = self.ask.try_send((generator, level, missing));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flies level at `y` over `land` so fast and gives the least clearance and the path.
    fn run(y: f64, along: f64, dive: f64, land: impl Fn(f64) -> f64) -> (f64, Vec<f64>) {
        let (mut y, mut x) = (y, 0.0);
        let (mut g, mut path, mut least) = (Guide::default(), Vec::new(), f64::INFINITY);
        for _ in 0..200 {
            let needs = (0..(look(along) / 16.0) as i32).map(|i| f64::from(i) * 16.0).map(|d| (d, land(x + d) + CLEAR_TOLD));
            y += g.climb(y, along, dive, needs, 1.0);
            x += along;
            least = least.min(y - land(x));
            path.push(y);
        }
        (least, path)
    }

    #[test]
    fn it_clears_mountains_and_comes_back_to_its_height() {
        let peak = |x: f64| if (2000.0..2600.0).contains(&x) { 250.0 } else { 64.0 };
        for along in [33.5, 49.0] {
            let (least, path) = run(100.0, along, 0.0, peak);
            assert!(least >= 15.0, "{least}");
            assert_eq!((path[0], *path.last().unwrap()), (100.0, 100.0));
            assert!(path.iter().fold(0.0f64, |a, b| a.max(*b)) < 290.0);
            let steps = path.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
            assert!(steps < along * 1.08, "smooth: {steps}");
        }
    }

    #[test]
    fn without_the_radar_only_unseen_land_in_the_way_lifts_it() {
        let none = std::iter::empty();
        assert_eq!(lift(60.0, 33.0, -20.0, none), -20.0);
        let hill = |h| [(0.0, 64.0), (40.0, h), (400.0, h)].into_iter();
        assert_eq!(lift(300.0, 33.0, -20.0, hill(200.0)), -20.0, "well above: as asked");
        assert_eq!(lift(90.0, 33.0, 0.0, hill(70.0)), 0.0, "low is allowed");
        assert!(lift(90.0, 33.0, 0.0, hill(120.0)) > 30.0);
        assert!(lift(80.0, 33.0, -20.0, hill(64.0)) >= -5.0, "not into the ground");
    }

    #[test]
    fn a_dive_at_top_speed_skims_the_land() {
        let hills = |x: f64| 90.0 + 30.0 * (x / 300.0).sin();
        for along in [33.5, 49.0] {
            let (least, path) = run(200.0, along, -20.0, hills);
            assert!(least >= 15.0, "{least}");
            assert!(path[100..].iter().all(|y| *y < 175.0));
        }
    }

    #[test]
    fn with_nothing_known_it_flies_as_asked_and_pulls_up_from_where_it_is() {
        let mut g = Guide::default();
        assert_eq!(g.climb(200.0, 33.0, 0.0, std::iter::empty(), 1.0), 0.0);
        assert_eq!(g.climb(200.0, 33.0, -3.0, std::iter::empty(), 1.0), -3.0);
        let mut g = Guide { wish: Some(80.0) };
        assert_eq!(g.climb(260.0, 33.0, 5.0, std::iter::empty(), 1.0), 5.0);
    }
}
