//! One run, from scene to scene. It knows nothing of the game: it is told what is seen and what time
//! it is, and answers with orders.
use crate::device::Device;
use crate::plan::{self, Act, Kind, Mode, Pose, Stage};
use crate::stats::Times;

/// Seconds the view has to stay the same to be taken as loaded, and seconds after which it is not waited for.
const STEADY: f64 = 1.0;
const PATIENCE: f64 = 120.0;
/// Seconds without anything new after which no more is expected, though it is less than there should be.
const STUCK: f64 = 10.0;
/// Seconds between the land being there and the measuring: the longer one is for the sky to change.
const SETTLE: f64 = 2.0;
const SKY: f64 = 6.0;
/// Seconds without a frame that mean that the game was not in front.
const GONE: f64 = 5.0;

/// What the client sees in a frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen {
    /// Where the player is, in the overworld.
    pub at: Option<[f64; 3]>,
    /// Columns of land that are drawn, and sections of them in view.
    pub columns: usize,
    pub sections: usize,
    /// Whether what a scene needs besides land, its mobs, is there.
    pub set: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// Measure the phone.
    Device,
    /// Bring the player there.
    Go(Pose),
    /// Rain at night, or a clear noon.
    Night(bool),
    /// Half the pixels each way, or as the player has it.
    Half(bool),
    /// Build the floor and begin, or end it and take the floor away.
    Act(Option<Act>),
    Finished,
}

/// What came of one scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub stage: Stage,
    pub frames: Option<Times>,
    /// The world's ticks: how long each took, and how many there were a second.
    pub ticks: Option<Times>,
    pub tick_rate: Option<f64>,
    /// Seconds until all the land was there, and whether it ever was.
    pub load: f64,
    pub loaded: bool,
    /// Columns of land a second, for the scenes that measure it.
    pub land: Option<f64>,
    /// How many processor cores were at work, on average.
    pub cores: Option<f64>,
    pub device: Option<Device>,
    /// The heat test's turns, each by itself.
    pub turns: Vec<Times>,
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    Device,
    Load { stop: usize, since: f64, same: Option<(f64, usize, usize)> },
    Settle { until: f64 },
    Measure { since: f64, busy: Option<f64> },
    Over,
}

pub struct Run {
    pub mode: Mode,
    stages: Vec<Stage>,
    /// Which place for new land this run has to itself.
    land: Pose,
    distance: i32,
    index: usize,
    phase: Phase,
    stops: Vec<Pose>,
    loading: f64,
    loaded: bool,
    last: Option<f64>,
    frames: Vec<f64>,
    ticks: Vec<f64>,
    /// Columns the world loaded since the place was gone to, and when the last came.
    chunks: usize,
    chunk_at: f64,
    device: Option<Device>,
    pub scenes: Vec<Scene>,
    recent: Vec<f64>,
}

impl Run {
    pub fn new(mode: Mode, half: bool, distance: i32, land: u32) -> Run {
        let stages = plan::stages(mode, half);
        Run {
            mode,
            stages,
            land: plan::new_land(land),
            distance,
            index: 0,
            phase: Phase::Over,
            stops: Vec::new(),
            loading: 0.0,
            loaded: true,
            last: None,
            frames: Vec::new(),
            ticks: Vec::new(),
            chunks: 0,
            chunk_at: 0.0,
            device: None,
            scenes: Vec::new(),
            recent: Vec::new(),
        }
    }

    /// The first orders.
    pub fn begin(&mut self, now: f64) -> Vec<Order> {
        self.enter(now)
    }

    fn stage(&self) -> Option<&Stage> {
        self.stages.get(self.index)
    }

    fn enter(&mut self, now: f64) -> Vec<Order> {
        self.frames.clear();
        self.ticks.clear();
        (self.loading, self.loaded, self.chunks, self.chunk_at) = (0.0, true, 0, now);
        let Some(stage) = self.stage().copied() else {
            self.phase = Phase::Over;
            return vec![Order::Finished];
        };
        if stage.kind == Kind::Device {
            self.phase = Phase::Device;
            return vec![Order::Device];
        }
        self.stops = match stage.kind {
            Kind::NewLand | Kind::SavedLand => vec![self.land],
            _ => stage.stops(self.distance),
        };
        self.phase = Phase::Load { stop: 0, since: now, same: None };
        let mut orders = vec![Order::Go(self.stops[0])];
        if stage.night {
            orders.push(Order::Night(true));
        }
        if stage.half {
            orders.push(Order::Half(true));
        }
        if let Kind::Floor(act) = stage.kind {
            orders.push(Order::Act(Some(act)));
        }
        orders
    }

    /// The phone has been measured.
    pub fn device(&mut self, device: Device) {
        self.device = Some(device);
    }

    /// A tick of the world took this many milliseconds.
    pub fn tick(&mut self, ms: f64) {
        if self.keeps() {
            self.ticks.push(ms);
        }
    }

    /// The world has loaded a column of land, made just now or read.
    pub fn chunk(&mut self, now: f64, new: bool) {
        let wanted = match self.stage().map(|s| s.kind) {
            Some(Kind::NewLand) => new,
            Some(Kind::SavedLand) => !new,
            _ => false,
        };
        if wanted && matches!(self.phase, Phase::Load { .. }) {
            self.chunks += 1;
            self.chunk_at = now;
        }
    }

    fn lands(&self) -> bool {
        matches!(self.stage().map(|s| s.kind), Some(Kind::NewLand | Kind::SavedLand))
    }

    /// Whether the frames and the ticks of this moment count.
    fn keeps(&self) -> bool {
        matches!(self.phase, Phase::Measure { .. }) || self.lands() && matches!(self.phase, Phase::Load { .. })
    }

    /// Another frame begins. `Err` is why the run cannot go on.
    pub fn frame(&mut self, now: f64, seen: Seen, busy: impl Fn() -> Option<f64>) -> Result<Vec<Order>, &'static str> {
        let gone = self.last.replace(now).map(|last| now - last);
        if let Some(gone) = gone {
            // While land loads a frame may take long, and that is a finding.
            if gone > GONE && !matches!(self.phase, Phase::Load { .. }) {
                return Err("the game was not in front");
            }
            if self.keeps() {
                self.frames.push(gone * 1000.0);
            }
            self.recent.push(gone);
            if self.recent.len() > 40 {
                self.recent.remove(0);
            }
        }
        match self.phase {
            Phase::Over => Ok(Vec::new()),
            Phase::Device => match self.device.take() {
                Some(device) => Ok(self.finish(now, None, Some(device))),
                None => Ok(Vec::new()),
            },
            Phase::Load { stop, since, same } => {
                let to = self.stops[stop].at;
                let there = seen.at.is_some_and(|at| (0..3).all(|i| (at[i] - to[i]).abs() < 3.0));
                let whole = seen.columns >= plan::columns(self.distance);
                let same = match same {
                    Some((at, c, s)) if (c, s) == (seen.columns, seen.sections) => Some((at, c, s)),
                    _ => Some((now, seen.columns, seen.sections)),
                };
                let same = same.filter(|_| there && seen.set && seen.columns > 0);
                let wait = if whole { STEADY } else { STUCK };
                let steady = same.filter(|(at, ..)| now - at >= wait).map(|(at, ..)| at);
                self.phase = Phase::Load { stop, since, same };
                if steady.is_none() && now - since < PATIENCE {
                    return Ok(Vec::new());
                }
                self.loading += steady.unwrap_or(now) - since;
                self.loaded &= steady.is_some() && whole;
                if let Some(next) = self.stops.get(stop + 1) {
                    self.phase = Phase::Load { stop: stop + 1, since: now, same: None };
                    return Ok(vec![Order::Go(*next)]);
                }
                if self.lands() {
                    return Ok(self.finish(now, None, None));
                }
                let sky = self.stage().is_some_and(|s| s.night || s.half);
                self.phase = Phase::Settle { until: now + if sky { SKY } else { SETTLE } };
                Ok(Vec::new())
            }
            Phase::Settle { until } => {
                if now >= until {
                    self.frames.clear();
                    self.ticks.clear();
                    self.phase = Phase::Measure { since: now, busy: busy() };
                }
                Ok(Vec::new())
            }
            Phase::Measure { since, busy: before } => {
                if self.stage().is_some_and(|s| now - since < s.seconds) {
                    return Ok(Vec::new());
                }
                let cores = before.zip(busy()).map(|(a, b)| (b - a) / (now - since));
                Ok(self.finish(now, cores, None))
            }
        }
    }

    fn finish(&mut self, now: f64, cores: Option<f64>, device: Option<Device>) -> Vec<Order> {
        let Some(stage) = self.stage().copied() else { return Vec::new() };
        let seconds: f64 = self.frames.iter().sum::<f64>() / 1000.0;
        let taken = self.chunk_at - self.began_load(now);
        self.scenes.push(Scene {
            stage,
            frames: Times::of(&self.frames),
            ticks: Times::of(&self.ticks),
            tick_rate: (seconds > 1.0 && !self.ticks.is_empty()).then(|| self.ticks.len() as f64 / seconds),
            load: self.loading,
            loaded: self.loaded,
            land: (self.lands() && self.chunks > 0 && taken > 0.0).then(|| self.chunks as f64 / taken),
            cores,
            device,
            turns: if stage.kind == Kind::Turning { turns(&self.frames) } else { Vec::new() },
        });
        let mut orders = Vec::new();
        if stage.night {
            orders.push(Order::Night(false));
        }
        if stage.half {
            orders.push(Order::Half(false));
        }
        if let Kind::Floor(_) = stage.kind {
            orders.push(Order::Act(None));
        }
        self.index += 1;
        orders.extend(self.enter(now));
        orders
    }

    fn began_load(&self, now: f64) -> f64 {
        if let Phase::Load { since, .. } = self.phase { since } else { now }
    }

    /// Where the eye is now. None while the player still looks for themselves.
    pub fn pose(&self, now: f64) -> Option<Pose> {
        match self.phase {
            Phase::Load { stop, .. } => self.stops.get(stop).copied(),
            Phase::Settle { .. } => Some(self.stage()?.pose(0.0)),
            Phase::Measure { since, .. } => Some(self.stage()?.pose(now - since)),
            Phase::Device | Phase::Over => None,
        }
    }

    /// Whether the land is still coming, and what is seen of it matters.
    pub fn loads(&self) -> bool {
        matches!(self.phase, Phase::Load { .. })
    }

    /// Whether the player is to be moved along with the eye: only on the way, and not while the world brings them.
    pub fn moves(&self) -> bool {
        matches!(self.phase, Phase::Measure { .. })
    }

    /// Whether the phone is being measured by itself, and so wants as few frames as can be.
    pub fn quiet(&self) -> bool {
        matches!(self.phase, Phase::Device)
    }

    /// For the player: which scene of how many, its name, and what is going on.
    pub fn progress(&self, now: f64) -> (usize, usize, &'static str, String) {
        let name = self.stage().map_or("", |s| s.name);
        let doing = match self.phase {
            Phase::Device => "processor, memory and storage, about 10 s".to_owned(),
            Phase::Load { .. } if self.lands() => "measuring how fast it loads".to_owned(),
            Phase::Load { .. } => "waiting for the land".to_owned(),
            Phase::Settle { .. } => "about to start".to_owned(),
            Phase::Measure { since, .. } => {
                let left = (self.stage().map_or(0.0, |s| s.seconds) - (now - since)).max(0.0).ceil() as u32;
                if left > 60 { format!("measuring, {}:{:02} left", left / 60, left % 60) } else { format!("measuring, {left} s left") }
            }
            Phase::Over => String::new(),
        };
        ((self.index + 1).min(self.stages.len()), self.stages.len(), name, doing)
    }

    /// Frames a second just now.
    pub fn rate(&self) -> Option<f64> {
        let time: f64 = self.recent.iter().sum();
        (time > 0.0).then(|| self.recent.len() as f64 / time)
    }
}

/// The frames of the heat test, turn by turn: each turn sees the same.
fn turns(frames: &[f64]) -> Vec<Times> {
    let (mut all, mut turn, mut end) = (Vec::new(), Vec::new(), plan::TURN * 1000.0);
    let mut at = 0.0;
    for ms in frames {
        at += ms;
        turn.push(*ms);
        if at >= end {
            all.extend(Times::of(&turn));
            turn.clear();
            end += plan::TURN * 1000.0;
        }
    }
    // The last turn may be a frame short of its time.
    if turn.iter().sum::<f64>() > plan::TURN * 900.0 {
        all.extend(Times::of(&turn));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays a run against a game that does as it is told, at 100 frames a second.
    fn play(run: &mut Run, slow: impl Fn(&Stage) -> f64) -> Vec<Order> {
        let (mut now, mut all, mut at, mut went) = (0.0, Vec::new(), [0.0; 3], 0.0);
        let mut orders = run.begin(now);
        for n in 0..2_000_000 {
            for order in orders.drain(..) {
                match order {
                    Order::Go(pose) => (at, went) = (pose.at, now),
                    Order::Device => run.device(Device { one: 5.0, ..Device::default() }),
                    _ => {}
                }
                all.push(order);
            }
            if all.last() == Some(&Order::Finished) {
                return all;
            }
            if n % 5 == 0 {
                run.tick(4.0);
            }
            // The land comes over two seconds, 100 columns a second.
            let come = (((now - went) * 100.0) as usize).min(200);
            if come < 200 && n % 2 == 0 {
                run.chunk(now, run.index == 1);
                run.chunk(now, run.index == 1);
            }
            let seen = Seen { at: Some(at), columns: come, sections: come * 3, set: true };
            now += run.stage().map_or(0.01, &slow);
            orders = run.frame(now, seen, || Some(now * 2.0)).unwrap();
        }
        panic!("it does not end");
    }

    #[test]
    fn everything_is_measured_and_undone() {
        let mut run = Run::new(Mode::Full, true, 6, 3);
        let orders = play(&mut run, |_| 0.01);
        assert_eq!(run.scenes.len(), 12);
        for s in &run.scenes {
            if s.stage.seconds > 0.0 {
                let f = s.frames.as_ref().unwrap();
                assert!((f.seconds - s.stage.seconds).abs() < 0.05, "{} {}", s.stage.name, f.seconds);
                assert!((f.rate - 100.0).abs() < 0.1);
                assert!((s.cores.unwrap() - 2.0).abs() < 0.01);
                assert!((s.tick_rate.unwrap() - 20.0).abs() < 0.2);
            }
            assert!(s.loaded);
        }
        assert_eq!(run.scenes[0].device.unwrap().one, 5.0);
        for i in [1, 11] {
            let land = run.scenes[i].land.unwrap();
            assert!((90.0..115.0).contains(&land), "{land}");
            assert!((1.8..2.3).contains(&run.scenes[i].load), "{}", run.scenes[i].load);
        }
        // What is begun is ended.
        let count = |o: Order| orders.iter().filter(|x| **x == o).count();
        assert_eq!((count(Order::Night(true)), count(Order::Night(false))), (1, 1));
        assert_eq!((count(Order::Half(true)), count(Order::Half(false))), (1, 1));
        assert_eq!(count(Order::Act(None)), 3);
        // The new land is where it was told to be, and the saved land is the same.
        assert_eq!(count(Order::Go(plan::new_land(3))), 2);
    }

    #[test]
    fn a_slow_scene_is_seen_in_its_own_numbers_alone() {
        let mut run = Run::new(Mode::Quick, true, 6, 0);
        play(&mut run, |s| if s.key == "forest" { 0.05 } else { 0.01 });
        let rates: Vec<_> = run.scenes.iter().map(|s| s.frames.as_ref().unwrap().rate.round()).collect();
        assert_eq!(rates, [100.0, 20.0, 100.0, 100.0]);
    }

    #[test]
    fn the_heat_test_is_cut_into_its_turns() {
        let mut run = Run::new(Mode::Heat, true, 6, 0);
        play(&mut run, |_| 0.02);
        assert_eq!(run.scenes[0].turns.len(), plan::TURNS as usize);
        assert!(run.scenes[0].turns.iter().all(|t| (t.rate - 50.0).abs() < 0.1));
    }

    #[test]
    fn land_that_never_comes_is_not_waited_for_for_ever() {
        let mut run = Run::new(Mode::Quick, true, 6, 0);
        run.begin(0.0);
        let mut now = 0.0;
        while run.scenes.is_empty() {
            now += 0.1;
            assert!(now < 1000.0);
            run.frame(now, Seen::default(), || None).unwrap();
        }
        assert!(!run.scenes[0].loaded);
        assert_eq!(run.scenes[0].cores, None);
    }

    #[test]
    fn land_that_comes_in_part_is_waited_for_for_a_while() {
        let mut run = Run::new(Mode::Quick, true, 16, 0);
        let mut orders = run.begin(0.0);
        let (mut now, mut at) = (0.0, [0.0; 3]);
        while run.scenes.is_empty() {
            for order in orders.drain(..) {
                if let Order::Go(pose) = order {
                    at = pose.at;
                }
            }
            now += 0.05;
            let seen = Seen { at: Some(at), columns: 50, sections: 100, set: true };
            orders = run.frame(now, seen, || None).unwrap();
        }
        // Two stops of ten seconds, then the flight.
        assert!((30.0..40.0).contains(&now), "{now}");
        assert!(!run.scenes[0].loaded);
    }

    #[test]
    fn a_game_put_away_ends_the_run() {
        let mut run = Run::new(Mode::Full, true, 6, 0);
        run.begin(0.0);
        run.frame(0.1, Seen::default(), || None).unwrap();
        assert!(run.frame(9.0, Seen::default(), || None).is_err());
    }
}
