//! The mod itself: what Falcon calls, the keys and commands, and what is drawn.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use crate::game::falcon::{self as host, Falcon};
use crate::plan::{Act, Mode};
use crate::report::{Report, Row, report};
use crate::run::{Fill, Run, sweeping};

const MANIFEST_TEXT: &[u8] = include_bytes!("../falcon.mod.json");
#[unsafe(link_section = "falcon.mod")]
#[used]
static MANIFEST: [u8; MANIFEST_TEXT.len()] = *include_bytes!("../falcon.mod.json");

/// Falcon's numbers for its events.
const INIT: i32 = 0;
const TICK: i32 = 1;
const FRAME: i32 = 2;
const WORLD: i32 = 3;
const KEY: i32 = 13;
const COMMAND: i32 = 16;

const F9: i32 = 298;
const SPECTATOR: f32 = 3.0;
const COMMANDS: [&str; 5] = ["run", "quick", "stop", "show", "close"];

const WHITE: u32 = 0xFFFF_FFFF;
const GREY: u32 = 0xFFA8_B4BF;
const BLUE: u32 = 0xFF5F_D3FF;
const DARK: u32 = 0xD010_181F;
const BAND: u32 = 0x30FF_FFFF;

/// Something to tell Falcon. One a tick: each takes a while, and there are two milliseconds.
enum Word {
    Log(String),
    Chat(String),
    Number(&'static str, f32),
    Fill(Fill),
}

#[derive(Default)]
struct Bench {
    /// Ticks since the mod began, which with a frame's part of a tick is all the clock there is.
    ticks: u32,
    /// With it: where it took the player from, and the average of the last one like it.
    run: Option<(Run, Home, f32)>,
    /// The player is on the way back to it.
    home: Option<Home>,
    words: VecDeque<Word>,
    shown: Option<Report>,
    last: Option<Report>,
    /// The frames of late, for the line on top: how many, since when, and what they came to.
    recent: (u32, f64, String),
}

static BENCH: Mutex<Option<Bench>> = Mutex::new(None);

fn key(mode: Mode) -> &'static str {
    if mode == Mode::Full { "last_everything" } else { "last_quick" }
}

/// Where a run took the player from. It is kept in the mod's settings too, for a game that is cut off.
#[derive(Clone, Copy)]
struct Home {
    game_type: f32,
    at: [f32; 3],
    look: [f32; 2],
}

impl Home {
    fn here() -> Home {
        let of = host::player;
        Home { game_type: of(host::GAME_TYPE), at: [of(0), of(3), of(2)], look: [of(host::YAW), of(host::PITCH)] }
    }

    fn keep(&self) {
        let ([x, y, z], [yaw, pitch]) = (self.at, self.look);
        host::set_config("undo", &format!("{}\n{} {x} {y} {z} {yaw} {pitch}", host::world(), self.game_type));
    }

    /// What was kept in this world, if a run was cut off in it.
    fn kept() -> Option<Home> {
        let kept = host::config("undo");
        let (_, numbers) = kept.split_once('\n').filter(|(name, _)| *name == host::world())?;
        let n: Vec<f32> = numbers.split(' ').filter_map(|n| n.parse().ok()).collect();
        let &[game_type, x, y, z, yaw, pitch] = &n[..] else { return None };
        Some(Home { game_type, at: [x, y, z], look: [yaw, pitch] })
    }

    /// The next step of the way back. True when the player is there, as they were.
    /// A step a tick: Falcon refuses a second call when the first took long.
    fn back(&self) -> bool {
        let at = [host::player(0), host::player(3), host::player(2)];
        if (0..3).any(|i| (at[i] - self.at[i]).abs() > 1.0) {
            crate::game::Game::teleport(&mut Falcon, self.at.map(f64::from), self.look[0], self.look[1]);
            false
        } else if host::player(host::GAME_TYPE) != self.game_type {
            host::set_game_type(self.game_type);
            false
        } else {
            host::set_config("undo", "");
            true
        }
    }
}

impl Bench {
    fn chat(&mut self, text: &str) {
        self.words.push_back(Word::Chat(format!("[Falcon Bench] {text}")));
    }

    fn start(&mut self, mode: Mode) {
        if self.run.is_some() || self.home.is_some() {
            return self.chat("A benchmark is running already.");
        }
        if !host::open() {
            return;
        }
        if host::player(host::DIMENSION) != 0.0 {
            return self.chat("Go to the Overworld first.");
        }
        // Each run gets land that none has seen.
        let land = host::number("land");
        host::set_number("land", land + 1.0);
        let before = host::number(key(mode));
        let home = Home::here();
        home.keep();
        // Last, because it may take all the time there is.
        if !host::set_game_type(SPECTATOR) {
            host::set_config("undo", "");
            return self.chat("This is a server's world. Open one of your own.");
        }
        self.shown = None;
        self.run = Some((Run::new(mode, land as u32), home, before));
    }

    fn stop(&mut self) {
        if let Some((run, ..)) = &mut self.run {
            run.stop();
        }
    }

    fn tick(&mut self) {
        self.ticks += 1;
        let now = f64::from(self.ticks) * 0.05;
        if let Some(home) = self.home {
            if home.back() {
                self.home = None;
            }
            return;
        }
        let Some((run, home, before)) = &mut self.run else {
            match self.words.pop_front() {
                Some(Word::Log(text)) => host::write_log(&text),
                Some(Word::Chat(text)) => host::chat(&text),
                Some(Word::Number(key, value)) => host::set_number(key, value),
                Some(Word::Fill(fill)) => {
                    fill.run(&mut Falcon);
                }
                None => {}
            }
            return;
        };
        run.tick(now, &mut Falcon);
        if run.done() {
            let key = key(run.mode);
            self.home = Some(*home);
            if run.stopped {
                self.run = None;
                return self.chat("Stopped. You are back where you were.");
            }
            let done = report(run, f64::from(*before));
            self.run = None;
            self.words.extend(done.lines().into_iter().map(Word::Log));
            self.words.push_back(Word::Number(key, done.rate as f32));
            self.chat(&format!("{}. All of it is in Falcon's log too.", done.title));
            self.shown = Some(done);
        }
    }

    fn frame(&mut self, part: i32) {
        let now = f64::from(self.ticks) * 0.05 + f64::from(part) * 0.000_05;
        if let Some((run, ..)) = &mut self.run {
            run.frame(now);
            let (count, since, text) = &mut self.recent;
            *count += 1;
            if !(0.0..0.5).contains(&(now - *since)) {
                let fps = f64::from(*count) / (now - *since);
                *text = if (1.0..100_000.0).contains(&fps) { format!("{fps:.0} FPS") } else { String::new() };
                (*count, *since) = (0, now);
            }
            let (at, of, name, measured) = run.now();
            let middle = host::size().0 / 2;
            host::rect(middle - 105, 3, middle + 105, 27, DARK);
            host::text(1, middle, 6, WHITE, &format!("{at}/{of} {name}   {text}"));
            host::text(1, middle, 16, GREY, if measured { "measuring. F9 or /bench:stop ends it" } else { "loading the land..." });
        } else if let Some(shown) = &self.shown {
            draw(shown);
        }
    }

    fn command(&mut self, which: i32) {
        match COMMANDS.get(which as usize) {
            Some(&"run") => self.start(Mode::Full),
            Some(&"quick") => self.start(Mode::Quick),
            Some(&"stop") => self.stop(),
            Some(&"show") => self.shown = self.shown.take().or_else(|| self.last.take()),
            _ => self.close(),
        }
    }

    fn close(&mut self) {
        if let Some(shown) = self.shown.take() {
            self.last = Some(shown);
        }
    }

    fn pressed(&mut self) {
        if self.run.is_some() {
            self.stop();
        } else if self.shown.is_some() {
            self.close();
        } else {
            self.start(Mode::Full);
        }
    }

    /// A world was opened. Whatever ran before ended with its own.
    fn world(&mut self) {
        self.run = None;
        self.home = Home::kept();
        if self.home.is_some() {
            // The land of the floor is only there if they were near it. If not, none of it was saved either.
            self.words.extend([Act::Crowd, Act::Blocks].into_iter().flat_map(sweeping).map(Word::Fill));
            self.chat("The last benchmark was cut off. You are back where you were.");
        }
    }
}

/// The results, over the game.
fn draw(report: &Report) {
    let (width, height) = host::size();
    let half = 160.min(width / 2 - 4);
    let (left, right) = (width / 2 - half, width / 2 + half);
    let tall = 50 + report.rows.len() as i32 * 11;
    let mut y = ((height - tall) / 2).max(2);
    host::rect(left, y, right, y + tall, DARK);
    let columns = [right - 110, right - 60, right - 6];
    host::text(0, left + 6, y + 6, WHITE, &report.title);
    y += 20;
    for (x, name) in columns.into_iter().zip(["FPS", "1% low", "slowest"]) {
        host::text(2, x, y, GREY, name);
    }
    y += 11;
    for (i, row) in report.rows.iter().enumerate() {
        match row {
            Row::Scene { name, numbers } => {
                if i % 2 == 0 {
                    host::rect(left + 2, y - 1, right - 2, y + 9, BAND);
                }
                host::text(0, left + 6, y, WHITE, name);
                for (x, number) in columns.into_iter().zip(numbers) {
                    host::text(2, x, y, WHITE, number);
                }
            }
            Row::Words(words) => host::text(0, left + 6, y, GREY, words),
        }
        y += 11;
    }
    host::text(1, width / 2, y + 4, BLUE, "F9 or /bench:close closes this");
}

/// Falcon calls this for everything.
#[unsafe(no_mangle)]
pub extern "C" fn falcon_on_event(event: i32, a0: i32, _: i32) -> i32 {
    let mut bench = BENCH.lock().unwrap_or_else(PoisonError::into_inner);
    let bench = bench.get_or_insert_default();
    match event {
        INIT => {
            host::key("Falcon Bench: start, stop, close", F9);
            for name in COMMANDS {
                host::command(name);
            }
        }
        TICK => bench.tick(),
        FRAME => bench.frame(a0),
        WORLD => bench.world(),
        KEY => bench.pressed(),
        COMMAND => bench.command(a0),
        _ => {}
    }
    0
}
