//! A run in words.

use crate::plan::{Kind, Mode, SEED};
use crate::run::{CROWD, LONGEST, Run, Scene};
use crate::stats::{self, Times};

/// Falcon loads land this much further than its render distance (1.5.2).
const MARGIN: i32 = 3;

/// A row of the results: a name with its three numbers, or a sentence.
pub enum Row {
    Scene { name: &'static str, numbers: [String; 3] },
    Words(String),
}

pub struct Report {
    pub title: String,
    pub rate: f64,
    pub rows: Vec<Row>,
}

fn slowest(t: &Times) -> String {
    if t.max >= LONGEST - 1.0 { format!("{LONGEST:.0}+ ms") } else { format!("{:.0} ms", t.max) }
}

fn land(scene: &Scene, rows: &mut Vec<Row>) {
    let Some(land) = scene.land else { return };
    let name = if scene.stage.kind == Kind::NewLand { "Making new land" } else { "The same land again" };
    rows.push(Row::Words(if land.seconds < 0.25 || land.chunks < 10 {
        format!("{name}: too fast to measure")
    } else {
        let rest = if land.whole { "" } else { ", and some never came" };
        format!("{name}: {:.0} chunks/s after the loading screen{rest}", land.chunks as f64 / land.seconds)
    }));
    if let Some(t) = scene.times.as_ref().filter(|t| t.count > 20) {
        rows.push(Row::Words(format!("  frames meanwhile: {:.0} FPS, 1% low {:.0}, slowest {}", t.rate, t.low, slowest(t))));
    }
}

/// `before` is the average of the last run of the same kind, or 0.
pub fn report(run: &Run, before: f64) -> Report {
    let counted = || run.scenes.iter().filter(|s| s.stage.counts).filter_map(|s| s.times.as_ref());
    let rate = stats::middle(counted().map(|t| t.rate)).unwrap_or(0.0);
    let low = stats::middle(counted().map(|t| t.low)).unwrap_or(0.0);
    let mut rows = Vec::new();
    for s in run.scenes.iter().filter(|s| s.stage.counts) {
        if let Some(t) = &s.times {
            rows.push(Row::Scene { name: s.stage.name, numbers: [format!("{:.0}", t.rate), format!("{:.0}", t.low), slowest(t)] });
        }
    }
    for s in &run.scenes {
        land(s, &mut rows);
    }
    if run.mobs < CROWD {
        rows.push(Row::Words(format!("Only {} of the {CROWD} mobs came", run.mobs)));
    }
    rows.push(Row::Words(format!("Render distance: about {}", run.view - MARGIN)));
    if before > 0.0 && rate > 0.0 {
        rows.push(Row::Words(format!("Against the last run like this: {:+.0}%", (rate / before - 1.0) * 100.0)));
    }
    let held = counted().filter_map(Times::held).max();
    if let Some(hz) = held {
        rows.push(Row::Words(format!("Held at {hz} FPS: VSync off, Max Framerate Unlimited")));
    }
    let name = if run.mode == Mode::Full { "Everything" } else { run.mode.name() };
    Report { title: format!("{name}: {rate:.0} FPS, 1% low {low:.0}"), rate, rows }
}

impl Report {
    /// As lines for the log.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![format!("Falcon Bench {} - {}", crate::VERSION, self.title)];
        lines.extend(self.rows.iter().map(|row| match row {
            Row::Scene { name, numbers: [fps, low, max] } => format!("{name}: {fps} FPS, 1% low {low}, slowest {max}"),
            Row::Words(words) => words.clone(),
        }));
        lines.push(format!("The places are chosen for the seed {SEED}."));
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::Land;

    fn scene(run: &Run, key: &str, ms: f64, land: Option<Land>) -> Scene {
        let stage = crate::plan::stages(run.mode, false).into_iter().find(|s| s.key == key).unwrap();
        Scene { stage, times: Times::of(&vec![ms; 1000]), land }
    }

    #[test]
    fn a_report_says_what_there_is() {
        let mut run = Run::new(Mode::Full, 0);
        run.view = 12;
        let land = Land { chunks: 300, seconds: 2.0, whole: true };
        run.scenes = vec![
            scene(&run, "new_land", 9.0, Some(land)),
            scene(&run, "village", 10.0, None),
            scene(&run, "ocean", 2.5, None),
            scene(&run, "saved_land", 9.0, Some(Land { seconds: 0.1, ..land })),
        ];
        let lines = report(&run, 100.0).lines();
        // What fits on the panel.
        assert!(lines.iter().all(|line| line.len() <= 56), "{lines:?}");
        let lines = lines.join("\n");
        assert_eq!(
            lines,
            "Falcon Bench 1.0.0 - Everything: 200 FPS, 1% low 200\n\
             Village: 100 FPS, 1% low 100, slowest 10 ms\n\
             Ocean: 400 FPS, 1% low 400, slowest 2 ms\n\
             Making new land: 150 chunks/s after the loading screen\n\
             \x20 frames meanwhile: 111 FPS, 1% low 111, slowest 9 ms\n\
             The same land again: too fast to measure\n\
             \x20 frames meanwhile: 111 FPS, 1% low 111, slowest 9 ms\n\
             Render distance: about 9\n\
             Against the last run like this: +100%\n\
             The places are chosen for the seed 1234."
        );
    }

    #[test]
    fn a_limit_is_named() {
        let mut run = Run::new(Mode::Quick, 0);
        run.scenes = vec![scene(&run, "village", 16.67, None), scene(&run, "forest", 200.0, None)];
        let lines = report(&run, 0.0).lines().join("\n");
        assert!(lines.contains("Held at 60 FPS"), "{lines}");
        assert!(lines.contains("Forest: 5 FPS, 1% low 5, slowest 200+ ms"), "{lines}");
        assert!(!lines.contains("Against"), "{lines}");
    }
}
