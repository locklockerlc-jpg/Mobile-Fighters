//! What a run comes to: in words, in lines to paste, and as a report that Sunrise's own tools can read.
use crate::device::{self, About, Look};
use crate::plan::{Kind, Mode, SEED};
use crate::run::Scene;
use crate::stats::{Times, middle};
use std::fmt::Write;

/// As in sunrise-mod.toml: a build on the phone knows of no other.
pub const VERSION: &str = "1.0.0";

/// What it was measured with. Numbers can be compared only where these are the same.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Conditions {
    pub about: About,
    pub threads: usize,
    /// MB.
    pub memory: Option<f64>,
    pub game: String,
    pub sunrise: String,
    pub seed: Option<i64>,
    pub render_distance: i32,
    pub simulation_distance: i32,
    pub window: [u32; 2],
    /// Percent.
    pub scale: u16,
    pub dynamic: bool,
    pub upscaling: String,
    pub frame_generation: String,
    pub shaders: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// UTC, `YYYY-MM-DDTHH:MM:SSZ`.
    pub created: String,
    pub mode: Mode,
    pub conditions: Conditions,
    pub scenes: Vec<Scene>,
    pub looks: Vec<Look>,
    /// The most memory the game ever had, MB.
    pub peak: Option<f64>,
}

impl Report {
    fn counted(&self) -> impl Iterator<Item = &Times> {
        self.scenes.iter().filter(|s| s.stage.counts).filter_map(|s| s.frames.as_ref())
    }
    /// Frames a second over the scenes that count, and the same of their 1% lows.
    pub fn average(&self) -> f64 {
        middle(self.counted().map(|t| t.rate)).unwrap_or(0.0)
    }
    pub fn low(&self) -> f64 {
        middle(self.counted().map(|t| t.low)).unwrap_or(0.0)
    }
    pub fn scene(&self, key: &str) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.stage.key == key)
    }
    /// The slowest world of all the scenes.
    pub fn busiest(&self) -> Option<&Scene> {
        let ticks = |s: &&Scene| s.ticks.as_ref().map_or(0.0, |t| t.mean);
        self.scenes.iter().filter(|s| s.ticks.is_some()).max_by(|a, b| ticks(a).total_cmp(&ticks(b)))
    }
    /// The heat test: the slowest turn as a share of the fastest.
    pub fn steadiness(&self) -> Option<f64> {
        let turns = &self.scene("heat")?.turns;
        let best = turns.iter().map(|t| t.rate).fold(0.0, f64::max);
        let worst = turns.iter().map(|t| t.rate).fold(f64::INFINITY, f64::min);
        (turns.len() > 1 && best > 0.0).then(|| worst / best)
    }
    pub fn hottest(&self) -> Option<i32> {
        self.looks.iter().filter_map(|l| l.heat).max()
    }
    pub fn nearest(&self) -> Option<f32> {
        self.looks.iter().filter_map(|l| l.near).max_by(f32::total_cmp)
    }
    /// Percent of the battery used.
    pub fn battery(&self) -> Option<f64> {
        let mut all = self.looks.iter().filter_map(|l| l.battery);
        let first = all.next()?;
        Some((first - all.next_back()?).max(0.0))
    }

    /// What there is to know about the numbers, in plain words.
    pub fn findings(&self) -> Vec<String> {
        let c = &self.conditions;
        let mut out = Vec::new();
        let held: Vec<u32> = self.counted().filter_map(Times::held).collect();
        if let Some(rate) = held.first() {
            let all = held.len() == self.counted().count();
            let which = if all { "All scenes look" } else { "Some scenes look" };
            out.push(format!("{which} held to the screen's {rate} a second. The phone could do more there."));
        }
        if let (Some(Some(full)), Some(Some(half))) =
            (self.scene("village").map(|s| &s.frames), self.scene("half_pixels").map(|s| &s.frames))
            && full.held().is_none()
        {
            let gain = half.rate / full.rate;
            let said = format!("With half the resolution it draws {gain:.1} times as many frames");
            out.push(if gain >= 1.4 {
                format!("{said}: the graphics chip holds it back. Lower the resolution or the shaders.")
            } else if gain <= 1.12 {
                format!("{said}: the processor holds it back. Lower the render distance.")
            } else {
                format!("{said}: graphics chip and processor hold it back about alike.")
            });
        }
        if let Some(s) = self.busiest()
            && let Some(rate) = s.tick_rate.filter(|r| *r < 19.0)
        {
            out.push(format!("The world fell behind: {rate:.0} of its 20 ticks a second in \"{}\".", s.stage.name));
        }
        if let Some(steady) = self.steadiness() {
            out.push(format!("Its slowest half minute was at {:.0}% of its fastest.", steady * 100.0));
        }
        let missing: Vec<_> = self.scenes.iter().filter(|s| !s.loaded).map(|s| s.stage.name).collect();
        if !missing.is_empty() {
            out.push(format!("Not all the land was there in time: {}. Lower the render distance.", missing.join(", ")));
        }
        if c.dynamic {
            out.push("Dynamic resolution is on, so the picture was not equally sharp in all scenes.".into());
        }
        if c.seed.is_some_and(|s| s != SEED) {
            out.push(format!("This world's seed is not {SEED}. Compare only with runs in this world."));
        }
        out
    }

    pub fn device(&self) -> String {
        self.conditions.about.device.clone().unwrap_or_else(|| "Unknown device".into())
    }

    /// The settings that count most, short.
    pub fn settings(&self) -> String {
        let c = &self.conditions;
        let mut s = format!("{}x{} at {}%, {} chunks", c.window[0], c.window[1], c.scale, c.render_distance);
        if c.upscaling != "Native" {
            let _ = write!(s, ", upscaling {}", c.upscaling);
        }
        if c.frame_generation != "Off" {
            let _ = write!(s, ", frame generation {}", c.frame_generation);
        }
        if c.shaders {
            s.push_str(", shaders");
        }
        s
    }

    /// The phone's own numbers, a name and a value each.
    pub fn numbers(&self) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        if let Some(d) = self.scenes.iter().find_map(|s| s.device) {
            out.push(("Processor, 1 core", format!("{:.0} M steps/s", d.one)));
            out.push(("Processor, all", format!("{:.0} M steps/s ({} threads)", d.all, d.threads)));
            out.push(("Memory copy", format!("{:.1} GB/s", d.memory)));
            if let Some(s) = d.storage {
                out.push(("Storage write", format!("{:.0} MB/s", s.write)));
                if let Some(r) = s.read {
                    out.push(("Storage read", format!("{r:.0} MB/s")));
                }
                if let Some(p) = s.pieces {
                    out.push(("Storage, 4 KB reads", format!("{p:.0} a second")));
                }
            }
        }
        if let Some(peak) = self.peak {
            let of = self.conditions.memory.map(|m| format!(" of {:.1}", m / 1024.0)).unwrap_or_default();
            out.push(("Memory used, most", format!("{:.1}{of} GB", peak / 1024.0)));
        }
        if let Some(cores) = middle(self.scenes.iter().filter_map(|s| s.cores)) {
            out.push(("Processor cores busy", format!("{cores:.1} of {}", self.conditions.threads)));
        }
        if let Some(heat) = self.hottest() {
            out.push(("Heat, most", device::heat(heat).to_owned()));
        }
        if let Some(near) = self.nearest() {
            out.push(("Heat limit reached", format!("{:.0}%", near * 100.0)));
        }
        if let Some(used) = self.battery() {
            out.push(("Battery used", format!("{used:.0}%")));
        }
        out
    }

    /// Land and ticks, a name and a value each.
    pub fn world(&self) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        for (key, name) in [("new_land", "Making new land"), ("saved_land", "Reading saved land")] {
            if let Some((s, land)) = self.scene(key).and_then(|s| Some((s, s.land?))) {
                out.push((name, format!("{land:.0} chunks/s, whole view in {:.1} s", s.load)));
                if let Some(f) = &s.frames {
                    out.push(("  frames meanwhile", format!("{:.0} FPS, 1% low {:.0}", f.rate, f.low)));
                }
            }
        }
        if let Some((s, t)) = self.busiest().and_then(|s| Some((s, s.ticks.as_ref()?))) {
            out.push(("World's tick, busiest", format!("{:.1} ms of 50 ({})", t.mean, s.stage.name)));
        }
        let worst = self.scenes.iter().filter_map(|s| s.ticks.as_ref()).map(|t| t.max).fold(0.0, f64::max);
        if worst > 0.0 {
            out.push(("World's tick, slowest", format!("{worst:.0} ms")));
        }
        out
    }

    /// Lines to paste where people talk.
    pub fn text(&self) -> String {
        let c = &self.conditions;
        let mut s = format!("Starling Bench {VERSION}, {}\n", self.mode.name());
        let _ = writeln!(s, "{:.0} FPS on average, 1% low {:.0} FPS", self.average(), self.low());
        let chip = [Some(self.device()), c.about.chip.clone(), c.about.system.clone()];
        let _ = writeln!(s, "{}", chip.into_iter().flatten().collect::<Vec<_>>().join(", "));
        let _ = writeln!(s, "{}", self.settings());
        s.push('\n');
        for scene in self.scenes.iter().filter(|s| s.stage.seconds > 0.0) {
            let Some(f) = &scene.frames else { continue };
            let _ = write!(s, "{}: {:.0} FPS, 1% low {:.0}, slowest frame {:.0} ms", scene.stage.name, f.rate, f.low, f.max);
            if let Some(t) = &scene.ticks {
                let _ = write!(s, ", tick {:.1} ms", t.mean);
            }
            s.push('\n');
            for (i, t) in scene.turns.iter().enumerate() {
                let _ = writeln!(s, "  half minute {}: {:.0} FPS, 1% low {:.0}", i + 1, t.rate, t.low);
            }
        }
        s.push('\n');
        for (name, value) in self.world().into_iter().chain(self.numbers()) {
            let _ = writeln!(s, "{}: {value}", name.trim_start());
        }
        let findings = self.findings();
        if !findings.is_empty() {
            let _ = writeln!(s, "\n{}", findings.join("\n"));
        }
        let _ = writeln!(s, "\nMinecraft {}, Sunrise {}, {}", c.game, c.sunrise, self.created);
        s
    }

    /// A report as Sunrise's own benchmarks write it.
    pub fn json(&self) -> String {
        let c = &self.conditions;
        let mut hardware = vec![("os", text(std::env::consts::OS)), ("arch", text(std::env::consts::ARCH))];
        let mut add = |key, value: Option<String>| hardware.extend(value.map(|v| (key, v)));
        add("os_version", c.about.system.as_deref().map(text));
        add("cpu", c.about.chip.as_deref().map(text));
        add("cpu_threads", Some(c.threads.to_string()));
        add("ram_mb", c.memory.map(|m| format!("{m:.0}")));
        // Not one of Sunrise's own, which passes over it.
        add("device", c.about.device.as_deref().map(text));

        let scenario = format!("starling-bench-{}", self.mode.key());
        let mut conditions = vec![("scenario", text(&scenario))];
        conditions.extend(c.seed.map(|s| ("seed", text(&s.to_string()))));
        conditions.extend([
            ("render_distance", c.render_distance.to_string()),
            ("simulation_distance", c.simulation_distance.to_string()),
            ("window", format!("[{},{}]", c.window[0], c.window[1])),
            ("vsync", "false".into()),
            ("repeats", "1".into()),
            ("resolution_scale", c.scale.to_string()),
            ("dynamic_resolution", c.dynamic.to_string()),
            ("upscaling", text(&c.upscaling)),
            ("frame_generation", text(&c.frame_generation)),
            ("shaders", c.shaders.to_string()),
        ]);

        let mut metrics: Vec<(String, f64)> = vec![("average_fps".into(), self.average()), ("low_1pct_fps".into(), self.low())];
        for s in &self.scenes {
            let key = s.stage.key;
            let mut add = |what: &str, value: Option<f64>| metrics.extend(value.map(|v| (format!("{key}_{what}"), v)));
            add("load_s", (s.stage.kind != Kind::Device).then_some(s.load));
            add("chunks_per_s", s.land);
            add("tick_mean_ms", s.ticks.as_ref().map(|t| t.mean));
            add("tick_p95_ms", s.ticks.as_ref().map(|t| t.p95));
            add("tick_max_ms", s.ticks.as_ref().map(|t| t.max));
            add("ticks_per_s", s.tick_rate);
            add("cores_busy", s.cores);
            if let Some(d) = s.device {
                add("one_core_msteps", Some(d.one));
                add("all_cores_msteps", Some(d.all));
                add("memory_copy_gb_s", Some(d.memory));
                add("storage_write_mb_s", d.storage.map(|s| s.write));
                add("storage_read_mb_s", d.storage.and_then(|s| s.read));
                add("storage_4k_reads", d.storage.and_then(|s| s.pieces));
            }
        }
        metrics.extend(self.peak.map(|m| ("memory_peak_mb".into(), m)));
        metrics.extend(self.hottest().map(|h| ("thermal_status".into(), f64::from(h))));
        metrics.extend(self.nearest().map(|h| ("thermal_headroom".into(), f64::from(h))));
        metrics.extend(self.battery().map(|b| ("battery_used_percent".into(), b)));
        let metrics = metrics.into_iter().map(|(name, v)| {
            let v = number(v);
            (name, format!("{{\"n\":1,\"mean\":{v},\"stdev\":null,\"min\":{v},\"max\":{v},\"ci95\":null}}"))
        });

        let frames = self.scenes.iter().flat_map(|s| {
            let whole = s.frames.iter().filter(|_| s.turns.is_empty()).map(|t| (1, t));
            whole.chain(s.turns.iter().enumerate().map(|(i, t)| (i + 1, t))).map(|(n, t)| phase(s.stage.key, n, t))
        });
        let frames: Vec<_> = frames.collect();
        object([
            ("format", text("sunrise-benchmark-report")),
            ("version", "1".into()),
            ("kind", text("game")),
            ("created", text(&self.created)),
            ("app", object([
                ("name", text(app())),
                ("version", text(&c.sunrise)),
                ("mods", format!("[{}]", object([("name", text("starling_bench")), ("version", text(VERSION))]))),
            ])),
            ("hardware", object(hardware)),
            ("conditions", object(conditions)),
            ("metrics", object(metrics)),
            ("frames", format!("[{}]", frames.join(","))),
        ])
    }

    /// What a report's file is called, without its ending.
    pub fn file(&self) -> String {
        file(&self.created, self.mode.key())
    }

    /// One line for the list of runs.
    pub fn line(&self) -> String {
        let fields = [self.created.clone(), self.mode.name().into(), number(self.average()), number(self.low()), self.settings()];
        fields.map(|f| f.replace(['\t', '\n'], " ")).join("\t")
    }
}

/// An earlier run.
#[derive(Clone, Debug, PartialEq)]
pub struct Past {
    pub created: String,
    pub mode: String,
    pub average: f64,
    pub low: f64,
    pub settings: String,
}

impl Past {
    /// Its kind, as in the name of its files.
    pub fn key(&self) -> String {
        self.mode.to_lowercase()
    }
}

pub fn file(created: &str, mode: &str) -> String {
    let digits: String = created.chars().filter(char::is_ascii_digit).collect();
    format!("game-{digits}-starling-bench-{mode}")
}

/// The list of runs, the newest first. A line that is broken is passed over.
pub fn past(list: &str) -> Vec<Past> {
    let read = |line: &str| {
        let mut f = line.split('\t').map(str::to_owned);
        let (created, mode) = (f.next()?, f.next()?);
        let (average, low) = (f.next()?.parse().ok()?, f.next()?.parse().ok()?);
        Some(Past { created, mode, average, low, settings: f.next()? })
    };
    let mut all: Vec<_> = list.lines().filter_map(read).collect();
    all.reverse();
    all
}

pub fn app() -> &'static str {
    if cfg!(target_os = "android") { "Starling" } else { "Sunrise" }
}

fn phase(key: &str, n: usize, t: &Times) -> String {
    let buckets: Vec<_> = t.histogram.iter().map(u64::to_string).collect();
    object([
        ("phase", text(key)),
        ("repeat", n.to_string()),
        ("frames", t.count.to_string()),
        ("seconds", number(t.seconds)),
        ("avg_fps", number(t.rate)),
        ("low_1pct_fps", number(t.low)),
        ("low_01pct_fps", number(t.lowest)),
        ("p50_ms", number(t.p50)),
        ("p95_ms", number(t.p95)),
        ("p99_ms", number(t.p99)),
        ("p999_ms", number(t.p999)),
        ("max_ms", number(t.max)),
        ("histogram", format!("[{}]", buckets.join(","))),
    ])
}

fn number(v: f64) -> String {
    if v.is_finite() { format!("{:.3}", v) } else { "0".into() }
}

fn text(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out + "\""
}

fn object<K: AsRef<str>>(fields: impl IntoIterator<Item = (K, String)>) -> String {
    let fields: Vec<_> = fields.into_iter().map(|(k, v)| format!("{}:{v}", text(k.as_ref()))).collect();
    format!("{{{}}}", fields.join(","))
}

/// UTC as `YYYY-MM-DDTHH:MM:SSZ`, from the seconds since 1970.
pub fn date(seconds: u64) -> String {
    let (days, s) = ((seconds / 86_400) as i64, seconds % 86_400);
    // Years are counted from March, so that a leap day is a year's last.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day = z.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let d = of_year - (153 * month + 2) / 5 + 1;
    let m = if month < 10 { month + 3 } else { month - 9 };
    let y = year + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::device::{Device, Storage};
    use crate::plan::stages;

    /// A run of everything, where every scene but one has the same frames.
    pub fn made() -> Report {
        let scene = |stage: crate::plan::Stage| {
            let ms = match stage.key {
                "half_pixels" => 5.0,
                "crowd" => 25.0,
                _ => 10.5,
            };
            let timed = stage.kind != Kind::Device;
            let land = matches!(stage.kind, Kind::NewLand | Kind::SavedLand);
            Scene {
                stage,
                frames: timed.then(|| Times::of(&vec![ms; 1000]).unwrap()),
                ticks: timed.then(|| Times::of(&vec![ms / 2.0; 240]).unwrap()),
                tick_rate: timed.then_some(20.0),
                load: 1.5,
                loaded: true,
                land: land.then_some(80.0),
                cores: (stage.seconds > 0.0).then_some(2.5),
                device: (!timed).then_some(Device {
                    one: 210.0,
                    all: 990.0,
                    threads: 8,
                    memory: 9.5,
                    storage: Some(Storage { write: 400.0, read: Some(900.0), pieces: Some(12_000.0) }),
                }),
                turns: Vec::new(),
            }
        };
        Report {
            created: date(1_798_700_000),
            mode: Mode::Full,
            conditions: Conditions {
                about: About {
                    device: Some("Test \"One\"".into()),
                    chip: Some("Chip".into()),
                    system: Some("Android 16".into()),
                },
                threads: 8,
                memory: Some(8192.0),
                game: "26.3".into(),
                sunrise: "0.9.3".into(),
                seed: Some(SEED),
                render_distance: 8,
                simulation_distance: 6,
                window: [2400, 1080],
                scale: 100,
                dynamic: false,
                upscaling: "Native".into(),
                frame_generation: "Off".into(),
                shaders: false,
            },
            scenes: stages(Mode::Full, true).into_iter().map(scene).collect(),
            looks: vec![
                Look { heat: Some(0), near: Some(0.5), battery: Some(80.0), ..Look::default() },
                Look { heat: Some(2), near: Some(0.9), battery: Some(78.0), ..Look::default() },
            ],
            peak: Some(2048.0),
        }
    }

    #[test]
    fn the_version_is_one_and_the_same() {
        let line = format!("version = \"{VERSION}\"");
        for file in [include_str!("../sunrise-mod.toml"), include_str!("../Cargo.toml")] {
            assert!(file.lines().any(|l| l == line));
        }
    }

    #[test]
    fn the_average_is_of_the_scenes_that_count() {
        let r = made();
        // Five flights, particles and blocks at 95.2, and the crowd at 40.
        let want = ((1000.0f64 / 10.5).ln() * 7.0 + 40f64.ln()) / 8.0;
        assert!((r.average() - want.exp()).abs() < 1e-6);
        assert_eq!(r.busiest().unwrap().stage.key, "crowd");
        assert_eq!((r.hottest(), r.battery()), (Some(2), Some(2.0)));
    }

    #[test]
    fn it_says_what_holds_the_phone_back() {
        let mut r = made();
        assert_eq!(r.findings().len(), 1, "{:?}", r.findings());
        assert!(r.findings()[0].contains("2.1 times") && r.findings()[0].contains("graphics chip holds"));
        r.conditions.seed = Some(5);
        for s in &mut r.scenes {
            if s.frames.is_some() {
                s.frames = Times::of(&[8.333; 1000]);
                s.tick_rate = Some(11.0);
            }
        }
        r.scenes[3].loaded = false;
        let said = r.findings().join("\n");
        for word in ["All scenes look held to the screen's 120", "11 of its 20", "in time: Forest", "seed is not 1234"] {
            assert!(said.contains(word), "{word}: {said}");
        }
        assert!(!said.contains("half the resolution"), "a held rate says nothing of the chip");
    }

    #[test]
    fn the_heat_test_says_how_steady_it_was() {
        let mut r = made();
        r.scenes = vec![Scene { stage: stages(Mode::Heat, true)[0], ..r.scenes[2].clone() }];
        r.scenes[0].turns = [10.0, 12.5, 20.0].map(|ms| Times::of(&[ms; 500]).unwrap()).to_vec();
        assert_eq!(r.steadiness(), Some(0.5));
        assert!(r.findings().join("").contains("at 50% of its fastest"));
        assert!(r.text().contains("half minute 3: 50 FPS"));
        assert_eq!(r.json().matches("\"phase\":\"heat\"").count(), 3);
    }

    #[test]
    fn nothing_measured_is_no_trouble() {
        let r = Report { scenes: Vec::new(), looks: Vec::new(), peak: None, ..made() };
        assert_eq!((r.average(), r.low()), (0.0, 0.0));
        r.text();
        r.json();
        assert!(r.findings().is_empty());
    }

    #[test]
    fn dates_are_right() {
        assert_eq!(date(0), "1970-01-01T00:00:00Z");
        assert_eq!(date(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(date(1_798_761_599), "2026-12-31T23:59:59Z");
        assert_eq!(date(1_798_761_600), "2027-01-01T00:00:00Z");
    }

    #[test]
    fn a_list_of_runs_is_read_as_it_was_written() {
        let r = made();
        let list = format!("{}\nbroken\n{}\n", r.line(), r.line().replace("Everything", "Quick"));
        let past = past(&list);
        assert_eq!(past.len(), 2);
        assert_eq!((past[0].mode.as_str(), past[1].mode.as_str()), ("Quick", "Everything"));
        assert!((past[1].average - r.average()).abs() < 0.001);
        assert_eq!(past[1].settings, r.settings());
        assert_eq!(file(&past[1].created, &past[1].key()), r.file(), "its files are found by it");
    }

    #[test]
    fn the_report_is_whole_json() {
        let json = made().json();
        assert!(json.contains(r#""device":"Test \"One\"""#));
        // Brackets match, outside of what is quoted.
        let (mut open, mut quoted, mut skip) = (Vec::new(), false, false);
        for c in json.chars() {
            match c {
                _ if skip => skip = false,
                '\\' => skip = true,
                '"' => quoted = !quoted,
                '{' | '[' if !quoted => open.push(c),
                '}' if !quoted => assert_eq!(open.pop(), Some('{')),
                ']' if !quoted => assert_eq!(open.pop(), Some('[')),
                _ => {}
            }
        }
        assert!(open.is_empty() && !quoted);
        if let Ok(to) = std::env::var("BENCH_SAMPLE") {
            std::fs::write(to, json).unwrap();
        }
    }
}
