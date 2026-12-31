//! One benchmark, from start to end. It knows the game only through `Game`, and time only as Falcon
//! tells it: ticks, and how far into a tick each frame is.

use crate::game::Game;
use crate::plan::{self, Act, FLOOR, HALF, Kind, Mode, Pose, Stage};
use crate::stats::Times;

/// Seconds without new land after which no more is expected: when there is as much as there should be, and when not.
const STEADY: f64 = 1.0;
const STUCK: f64 = 10.0;
/// The same for the first look round, which finds out how far the game loads.
const LOOK: f64 = 3.0;
/// Seconds for the picture to settle before it is measured.
const SETTLE: f64 = 1.5;
/// Falcon steps the world by four ticks a frame at most, so a longer frame looks this long. In milliseconds.
pub const LONGEST: f64 = 200.0;
/// As far as anybody looks, in chunks.
const FAR: i32 = 64;

/// Nothing breaks it, so it outlasts the blast that takes the mobs away.
const STONE: &str = "minecraft:bedrock";
const LEAVES: &str = "minecraft:oak_leaves[persistent=true]";
const LEAF: &str = "minecraft:oak_leaves";
const LIGHT: &str = "minecraft:glowstone";
const AIR: &str = "minecraft:air";
const MOBS: [&str; 5] = ["cow", "sheep", "pig", "chicken", "villager"];
pub const CROWD: i32 = 200;
const EACH: i32 = 10;
/// Ticks that a scene over the floor goes on before it is measured, and that the dead take to be gone.
const SET: i32 = 40;
const GONE: i32 = 30;
/// Ticks after which a step that Falcon refuses is let be.
const TRIES: i32 = 100;

/// How land came in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Land {
    pub chunks: usize,
    pub seconds: f64,
    /// Whether all that was waited for came.
    pub whole: bool,
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub stage: Stage,
    pub times: Option<Times>,
    pub land: Option<Land>,
}

#[derive(Clone, Debug)]
enum Phase {
    /// The first look round: how far does the game load?
    Look { steady: (f64, i32) },
    Go,
    /// Waits for the land of a stop.
    Load { stop: usize, steady: (f64, i32) },
    Settle { until: f64 },
    /// Lays the floor, a step a tick: Falcon hears nothing more in a tick once two milliseconds are spent.
    Build { step: usize, tries: i32 },
    Fill { mobs: i32, tries: i32 },
    Warm { n: i32 },
    Measure { since: f64, n: i32 },
    /// Counts land as it comes in.
    Count { missing: Vec<(i32, i32)>, all: usize, first: usize, since: f64, news: f64 },
    Clear { n: i32 },
    Sweep { step: usize, tries: i32 },
    Done,
}

pub struct Run {
    pub mode: Mode,
    stages: Vec<Stage>,
    at: usize,
    phase: Phase,
    land: u32,
    /// How far the game loads, in chunks.
    pub view: i32,
    /// How many mobs came when they were called.
    pub mobs: i32,
    frames: Vec<f64>,
    last: Option<f64>,
    pub scenes: Vec<Scene>,
    /// The player has had enough of it.
    pub stopped: bool,
}

impl Run {
    /// `land` is the number of a place that this world has not made yet.
    pub fn new(mode: Mode, land: u32) -> Run {
        // Falcon tells a mod nothing of the machine, and lets none of them change the resolution, the time or the weather.
        let stages = plan::stages(mode, false).into_iter().filter(|s| s.kind != Kind::Device && !s.night).collect();
        let phase = Phase::Look { steady: (f64::MAX, -1) };
        Run { mode, stages, at: 0, phase, land, view: 0, mobs: CROWD, frames: Vec::new(), last: None, scenes: Vec::new(), stopped: false }
    }

    pub fn done(&self) -> bool {
        matches!(self.phase, Phase::Done)
    }

    /// What it is at: the number of the scene, how many there are, its name, and whether it is being measured.
    pub fn now(&self) -> (usize, usize, &'static str, bool) {
        let measured = matches!(self.phase, Phase::Measure { .. } | Phase::Count { .. });
        let name = if matches!(self.phase, Phase::Look { .. }) { "Getting ready" } else { self.stage().name };
        (self.at + 1, self.stages.len(), name, measured)
    }

    fn stage(&self) -> &Stage {
        &self.stages[self.at.min(self.stages.len() - 1)]
    }

    fn act(&self) -> Option<Act> {
        if let Kind::Floor(act) = self.stage().kind { Some(act) } else { None }
    }

    /// A frame, `now` in seconds. A menu that stops the world stops this clock too.
    pub fn frame(&mut self, now: f64) {
        // Land is counted from the first tick after the loading screen.
        if matches!(self.phase, Phase::Measure { .. } | Phase::Count { all: 1.., .. }) {
            if let Some(last) = self.last.filter(|last| now > *last) {
                self.frames.push((now - last) * 1000.0);
            }
            self.last = Some(now);
        }
    }

    /// A tick of the world.
    pub fn tick(&mut self, now: f64, game: &mut dyn Game) {
        let mut phase = std::mem::replace(&mut self.phase, Phase::Done);
        self.phase = loop {
            phase = match phase {
                Phase::Look { mut steady } => {
                    let arms = arms(game);
                    if !quiet(&mut steady, now, arms.iter().sum(), LOOK) {
                        break Phase::Look { steady };
                    }
                    // Two arms may end at the edge of what is there yet; the longest does not.
                    self.view = arms.into_iter().max().unwrap_or(0).max(2);
                    Phase::Go
                }
                Phase::Go => {
                    if let Kind::NewLand | Kind::SavedLand = self.stage().kind {
                        go(game, plan::new_land(self.land));
                        break Phase::Count { missing: Vec::new(), all: 0, first: 0, since: now, news: now };
                    }
                    go(game, self.stage().stops(self.view)[0]);
                    break Phase::Load { stop: 0, steady: (f64::MAX, -1) };
                }
                Phase::Load { stop, mut steady } => {
                    game.velocity([0.0; 3]);
                    let there: i32 = arms(game).iter().sum();
                    let wait = if there >= self.view * 4 { STEADY } else { STUCK };
                    if !quiet(&mut steady, now, there, wait) {
                        break Phase::Load { stop, steady };
                    }
                    if let Some(next) = self.stage().stops(self.view).get(stop + 1) {
                        go(game, *next);
                        break Phase::Load { stop: stop + 1, steady: (f64::MAX, -1) };
                    }
                    if self.act().is_some() { Phase::Build { step: 0, tries: 0 } } else { Phase::Settle { until: now + SETTLE } }
                }
                Phase::Settle { until } if now < until => break Phase::Settle { until },
                Phase::Settle { .. } => {
                    self.last = None;
                    Phase::Measure { since: now, n: 0 }
                }
                Phase::Build { step, tries } => match self.act().and_then(|act| laying(act).into_iter().nth(step)) {
                    Some(Fill(a, b, block, only)) => {
                        let done = game.fill(a, b, block, only) || tries > TRIES;
                        break if done { Phase::Build { step: step + 1, tries: 0 } } else { Phase::Build { step, tries: tries + 1 } };
                    }
                    None => Phase::Fill { mobs: 0, tries: 0 },
                },
                Phase::Fill { mut mobs, tries } if self.act() == Some(Act::Crowd) && mobs < CROWD && tries < TRIES => {
                    let before = mobs;
                    while mobs < CROWD && mobs < before + EACH && call(game, mobs) {
                        mobs += 1;
                    }
                    break Phase::Fill { mobs, tries: if mobs > before { 0 } else { tries + 1 } };
                }
                Phase::Fill { mobs, .. } => {
                    if self.act() == Some(Act::Crowd) {
                        self.mobs = mobs;
                    }
                    Phase::Warm { n: 0 }
                }
                Phase::Warm { n } if n < SET => {
                    if let Some(act) = self.act() {
                        perform(game, act, n);
                    }
                    break Phase::Warm { n: n + 1 };
                }
                Phase::Warm { n } => {
                    self.last = None;
                    break Phase::Measure { since: now, n };
                }
                Phase::Measure { since, n } => {
                    let (t, stage) = (now - since, self.stage());
                    if t < stage.seconds {
                        if let Kind::Flight { .. } = stage.kind {
                            // Where it should be a tick from now: what it is off by is put right on the way.
                            let (to, at) = (stage.pose(t + 0.05).at, game.at());
                            game.velocity(std::array::from_fn(|i| (to[i] - at[i]).clamp(-3.0, 3.0)));
                        } else if let Some(act) = self.act() {
                            perform(game, act, n);
                        }
                        break Phase::Measure { since, n: n + 1 };
                    }
                    // Falcon hears no more of a tick that takes long, so nothing is asked of it in this one.
                    self.note(None);
                    if self.act().is_some() { break Phase::Clear { n: 0 } }
                    break self.next();
                }
                Phase::Count { mut missing, mut all, mut first, mut since, mut news } => {
                    if all == 0 {
                        // The loading screen has just gone: Falcon tells a mod nothing while it is there.
                        missing = circle(plan::new_land(self.land), self.view - 1);
                        (all, since, news) = (missing.len(), now, now);
                        missing.retain(|(x, z)| !game.loaded(*x, *z));
                        first = all - missing.len();
                        self.last = None;
                    }
                    let before = missing.len();
                    missing.retain(|(x, z)| !game.loaded(*x, *z));
                    if missing.len() < before {
                        news = now;
                    }
                    if !missing.is_empty() && now - news < STUCK {
                        break Phase::Count { missing, all, first, since, news };
                    }
                    let chunks = all - missing.len() - first;
                    self.note(Some(Land { chunks, seconds: news - since, whole: missing.is_empty() }));
                    break self.next();
                }
                Phase::Clear { n } if self.act() == Some(Act::Crowd) && n < GONE => {
                    // A mod can call mobs but not send them away, so a blast in each quarter does it. The floor stands it.
                    if let Some((i, j)) = [(-12.0, -12.0), (12.0, -12.0), (-12.0, 12.0), (12.0, 12.0), (0.0, 0.0)].get(n as usize) {
                        let [x, y, z] = FLOOR.map(f64::from);
                        game.explode([x + i, y + 2.0, z + j], 16.0);
                    }
                    break Phase::Clear { n: n + 1 };
                }
                Phase::Clear { .. } => Phase::Sweep { step: 0, tries: 0 },
                Phase::Sweep { step, tries } => match self.act().and_then(|act| sweeping(act).into_iter().nth(step)) {
                    Some(Fill(a, b, block, only)) => {
                        let done = game.fill(a, b, block, only) || tries > TRIES;
                        break if done { Phase::Sweep { step: step + 1, tries: 0 } } else { Phase::Sweep { step, tries: tries + 1 } };
                    }
                    None => break self.next(),
                },
                Phase::Done => break Phase::Done,
            }
        };
    }

    fn note(&mut self, land: Option<Land>) {
        let times = Times::of(&std::mem::take(&mut self.frames));
        self.scenes.push(Scene { stage: *self.stage(), times, land });
    }

    fn next(&mut self) -> Phase {
        self.at += 1;
        if self.at < self.stages.len() && !self.stopped { Phase::Go } else { Phase::Done }
    }

    /// Ends it here. What it has built is taken away first, so it takes a few ticks more.
    pub fn stop(&mut self) {
        self.stopped = true;
        self.phase = match self.phase {
            Phase::Build { .. } | Phase::Fill { .. } | Phase::Warm { .. } => Phase::Clear { n: 0 },
            Phase::Measure { .. } if self.act().is_some() => Phase::Clear { n: 0 },
            Phase::Clear { n } => Phase::Clear { n },
            Phase::Sweep { step, tries } => Phase::Sweep { step, tries },
            _ => Phase::Done,
        };
    }
}

/// Whether `count` has been the same for `wait` seconds.
fn quiet(steady: &mut (f64, i32), now: f64, count: i32, wait: f64) -> bool {
    if steady.1 != count {
        *steady = (now, count);
    }
    now - steady.0 >= wait
}

fn go(game: &mut dyn Game, pose: Pose) {
    game.teleport(pose.at, pose.yaw, pose.pitch);
    game.velocity([0.0; 3]);
}

/// How many chunks are there in a row, each of the four ways.
fn arms(game: &mut dyn Game) -> [i32; 4] {
    let [x, _, z] = game.at().map(|v| v.floor() as i32);
    [(16, 0), (-16, 0), (0, 16), (0, -16)].map(|(dx, dz)| (1..=FAR).take_while(|d| game.loaded(x + dx * d, z + dz * d)).count() as i32)
}

/// The chunks round a place, as a block in each.
fn circle(pose: Pose, r: i32) -> Vec<(i32, i32)> {
    let [x, _, z] = pose.at.map(|v| v.floor() as i32);
    let all = (-r..=r).flat_map(|i| (-r..=r).map(move |j| (i, j)));
    all.filter(|(i, j)| i * i + j * j <= r * r).map(|(i, j)| (x + i * 16, z + j * 16)).collect()
}

/// A box over the floor: this far from its middle, and from its height to its height.
fn space(half: i32, low: i32, high: i32) -> ([i32; 3], [i32; 3]) {
    let [x, y, z] = FLOOR;
    ([x - half, y + low, z - half], [x + half - 1, y + high, z + half - 1])
}

/// The four walls that keep the crowd in.
fn walls() -> [([i32; 3], [i32; 3]); 4] {
    let (a, b) = space(HALF, 1, 3);
    [(a, [b[0], b[1], a[2]]), ([a[0], a[1], b[2]], b), (a, [a[0], b[1], b[2]]), ([b[0], a[1], a[2]], b)]
}

/// A box from one corner to the other, filled with a block, but only where there is another.
pub struct Fill([i32; 3], [i32; 3], &'static str, &'static str);

impl Fill {
    pub fn run(&self, game: &mut dyn Game) -> bool {
        game.fill(self.0, self.1, self.2, self.3)
    }
}

/// What a scene stands on. Only where there is air: nothing that somebody built up here is lost.
fn laying(act: Act) -> Vec<Fill> {
    let (a, b) = space(HALF, 0, 0);
    let mut all = vec![Fill(a, b, STONE, AIR)];
    match act {
        Act::Crowd => all.extend(walls().map(|(a, b)| Fill(a, b, STONE, AIR))),
        Act::Blocks => {
            let (a, b) = space(HALF - 8, 2, 9);
            all.push(Fill(a, b, LIGHT, AIR));
        }
        Act::Particles => {}
    }
    all
}

/// The same, taken away.
pub fn sweeping(act: Act) -> Vec<Fill> {
    let mut all = Vec::new();
    match act {
        Act::Crowd => all.extend(walls().map(|(a, b)| Fill(a, b, AIR, STONE))),
        Act::Blocks => {
            let (a, b) = space(HALF - 8, 2, 9);
            all.extend([Fill(a, b, AIR, LIGHT), Fill(a, b, AIR, LEAF)]);
        }
        Act::Particles => {}
    }
    let (a, b) = space(HALF, 0, 0);
    all.push(Fill(a, b, AIR, STONE));
    all
}

/// Calls the `i`th mob: 20 by 10 of them, two blocks apart.
fn call(game: &mut dyn Game, i: i32) -> bool {
    let [x, y, z] = FLOOR;
    let at = [f64::from(x - 20 + i % 20 * 2) + 0.5, f64::from(y + 1), f64::from(z - 18 + i / 20 * 4) + 0.5];
    game.mob(MOBS[i as usize % MOBS.len()], at)
}

/// Tick `n` of a scene over the floor.
fn perform(game: &mut dyn Game, act: Act, n: i32) {
    match act {
        Act::Crowd => {}
        Act::Particles => {
            let [x, y, z] = FLOOR.map(f64::from);
            for (kind, count) in [("end_rod", 80), ("flame", 160), ("happy_villager", 80)] {
                game.particles(kind, [x, y + 7.0, z], count);
            }
        }
        Act::Blocks => {
            let (a, b) = space(HALF - 8, 2, 9);
            match n % 8 {
                0 => game.fill(a, b, LEAVES, LIGHT),
                4 => game.fill(a, b, LIGHT, LEAF),
                _ => true,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A world whose land comes in ring by ring, and that keeps its blocks.
    struct Toy {
        view: i32,
        /// Rings that come in each tick.
        speed: f64,
        age: f64,
        at: [f64; 3],
        v: [f64; 3],
        blocks: HashMap<[i32; 3], String>,
        mobs: usize,
        blasts: usize,
        furthest: f64,
        /// Calls it still answers in this tick.
        patience: i32,
    }

    impl Toy {
        fn new(view: i32, speed: f64) -> Toy {
            Toy { view, speed, age: 1e9, at: [8.5, 70.0, 8.5], v: [0.0; 3], blocks: HashMap::new(), mobs: 0, blasts: 0, furthest: 0.0, patience: 0 }
        }
        fn step(&mut self) {
            self.age += 1.0;
            self.patience = 2;
            for i in 0..3 {
                self.at[i] += self.v[i];
                self.v[i] *= 0.91;
            }
            self.furthest = self.v.iter().fold(self.furthest, |a, b| a.max(b.abs()));
        }
    }

    impl Game for Toy {
        fn teleport(&mut self, at: [f64; 3], _: f32, _: f32) {
            (self.at, self.age) = (at, 1.0);
        }
        fn at(&mut self) -> [f64; 3] {
            self.at
        }
        fn velocity(&mut self, v: [f64; 3]) {
            self.v = v;
        }
        fn loaded(&mut self, x: i32, z: i32) -> bool {
            let d = |a: i32, b: f64| f64::from(a.div_euclid(16) - (b.floor() as i32).div_euclid(16));
            d(x, self.at[0]).hypot(d(z, self.at[2])) <= f64::from(self.view).min(self.age * self.speed)
        }
        fn fill(&mut self, a: [i32; 3], b: [i32; 3], block: &str, only: &str) -> bool {
            self.patience -= 1;
            if self.patience < 0 {
                return false;
            }
            assert!((0..3).map(|i| b[i] - a[i] + 1).inspect(|n| assert!(*n > 0)).product::<i32>() <= 32_768);
            for x in a[0]..=b[0] {
                for y in a[1]..=b[1] {
                    for z in a[2]..=b[2] {
                        let old = self.blocks.get(&[x, y, z]).map_or(AIR, String::as_str);
                        if old.split('[').next() == only.split('[').next() {
                            self.blocks.insert([x, y, z], block.into());
                        }
                    }
                }
            }
            true
        }
        fn mob(&mut self, _: &str, _: [f64; 3]) -> bool {
            // One in three ticks is too busy for more than four of them.
            self.mobs += 1;
            self.patience -= i32::from(self.mobs % 4 == 0);
            self.patience >= 0 || { self.mobs -= 1; false }
        }
        fn explode(&mut self, _: [f64; 3], power: f32) {
            assert!(power <= 16.0);
            self.blasts += 1;
        }
        fn particles(&mut self, _: &str, _: [f64; 3], count: i32) {
            assert!(count <= 512);
        }
    }

    /// Flies it at four frames a tick. The run, and the seconds it took.
    fn fly(mode: Mode, toy: &mut Toy) -> (Run, f64) {
        let mut run = Run::new(mode, 0);
        let mut ticks = 0;
        while !run.done() {
            let now = f64::from(ticks) * 0.05;
            assert!(now < 900.0, "it never ends: {:?}", run.now());
            toy.step();
            run.tick(now, toy);
            for part in 0..4 {
                run.frame(now + f64::from(part) * 0.0125);
            }
            ticks += 1;
        }
        (run, f64::from(ticks) * 0.05)
    }

    #[test]
    fn everything_is_measured_and_all_is_taken_away() {
        let mut toy = Toy::new(8, 0.25);
        let (run, seconds) = fly(Mode::Full, &mut toy);
        let keys: Vec<_> = run.scenes.iter().map(|s| s.stage.key).collect();
        assert_eq!(keys, ["new_land", "village", "forest", "ocean", "mountain", "crowd", "particles", "blocks", "saved_land"]);
        assert_eq!(run.view, 8);
        for s in &run.scenes {
            let t = s.times.as_ref().unwrap();
            assert!((t.rate - 80.0).abs() < 0.5, "{}: {}", s.stage.name, t.rate);
            if s.stage.counts {
                assert!((t.seconds - 12.0).abs() < 0.1, "{}: {}", s.stage.name, t.seconds);
            }
        }
        assert!((60.0..240.0).contains(&seconds), "{seconds}");
        assert_eq!((toy.mobs, toy.blasts, run.mobs), (200, 5, 200));
        assert!(toy.blocks.values().all(|b| b == AIR));
    }

    #[test]
    fn land_is_counted_from_when_it_can_be_seen() {
        let mut toy = Toy::new(10, 0.1);
        let (run, _) = fly(Mode::Full, &mut toy);
        let land = run.scenes[0].land.unwrap();
        assert!(land.whole);
        // Ten rings at two a second, less what was there at once.
        assert!((3.5..5.0).contains(&land.seconds), "{land:?}");
        assert!((200..260).contains(&land.chunks), "{land:?}");
    }

    #[test]
    fn a_flight_ends_where_it_should() {
        let mut toy = Toy::new(8, 4.0);
        let mut run = Run::new(Mode::Quick, 0);
        let mut ticks = 0;
        while run.scenes.is_empty() {
            toy.step();
            run.tick(f64::from(ticks) * 0.05, &mut toy);
            ticks += 1;
        }
        let end = run.stages[0].pose(12.0).at;
        for (at, end) in toy.at.iter().zip(end) {
            assert!((at - end).abs() < 1.0, "{:?}", toy.at);
        }
        // 16 blocks a second, without a jerk.
        assert!(toy.furthest < 1.0, "{}", toy.furthest);
    }

    #[test]
    fn a_stopped_run_leaves_nothing_behind() {
        for (until, wait) in [Act::Crowd, Act::Particles, Act::Blocks].into_iter().flat_map(|a| [(a, 1), (a, 3), (a, 30), (a, 200)]) {
            let mut toy = Toy::new(4, 4.0);
            let mut run = Run::new(Mode::Full, 0);
            let (mut ticks, mut laid) = (0, 0);
            while !run.done() {
                toy.step();
                run.tick(f64::from(ticks) * 0.05, &mut toy);
                ticks += 1;
                laid += i32::from(run.act() == Some(until) && toy.blocks.values().any(|b| b != AIR));
                if laid == wait && !run.stopped {
                    run.stop();
                }
            }
            assert!(run.stopped && toy.blocks.values().all(|b| b == AIR), "{until:?} {wait}");
            assert_eq!(run.stages[run.at - 1].kind, Kind::Floor(until), "it went on");
        }
    }

    #[test]
    fn a_pause_is_no_frame() {
        let mut run = Run::new(Mode::Quick, 0);
        run.phase = Phase::Measure { since: 0.0, n: 0 };
        for now in [0.0, 0.01, 0.01, 0.01, 0.02] {
            run.frame(now);
        }
        assert_eq!(run.frames.len(), 2);
    }
}
