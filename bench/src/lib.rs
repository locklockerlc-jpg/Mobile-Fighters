//! Starling Bench: how fast this phone runs the game, measured the same way every time. It flies over
//! the places of Sunrise's own benchmark, adds scenes with mobs, particles, block changes and rain,
//! times the making and the reading of land and the world's ticks, and measures the phone by itself.
//!
//! The client leads a run (run.rs) and draws; the server's side (world.rs) sets the scenes and puts
//! everything back. Both are in one game, and share one `State`.
mod device;
mod page;
mod plan;
mod report;
mod run;
mod stats;
mod world;

use device::{About, Device, Watch};
use mod_api::client::widgets::{Button, ScreenWidgetId};
use mod_api::*;
use page::{Page, Tab};
use plan::{Act, Mode};
use report::{Conditions, Past, Report};
use run::{Order, Run, Seen};
use std::collections::VecDeque;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Instant, SystemTime};

const MOD: &str = "starling_bench";
/// How many frames a second the game may draw while the phone is measured by itself.
const QUIET: i32 = 10;
/// The game's own word for no limit.
const UNLIMITED: i32 = 260;
/// How far above their feet a player's eyes are.
const EYES: f64 = 1.62;
/// Seconds a word to the player stays.
const NOTE: f64 = 8.0;
/// Ticks for the land to be there, before what an earlier game left is taken away.
const REPAIR: u32 = 60;
/// Seconds that the player is back where they were, before the results open.
const HOME: f64 = 1.0;

/// What the client asks of the world.
enum Task {
    /// Remember how it is, and get ready. The folder of the world, and the resolution to go back to.
    Begin { folder: String, scale: u16, dynamic: bool },
    Do(Order),
    End,
}

#[derive(Default)]
struct State {
    run: Option<Run>,
    /// A run that waits for the world to be ready.
    wanted: Option<Mode>,
    /// The world's answer to `Task::Begin`: its seed.
    ready: Option<Option<i64>>,
    tasks: VecDeque<Task>,
    /// What goes on over the floor, since when it was built, and whether it has all it needs.
    act: Option<(Act, Option<u32>)>,
    set: bool,
    floor: bool,
    /// What puts the world back.
    undo: Option<Vec<String>>,
    /// The same, of a game that was ended in the middle of a run, and ticks until then.
    repair: Option<(Vec<String>, u32)>,
    /// The world whose files were looked through for that.
    looked: Option<String>,
    /// The resolution to go back to.
    scale: Option<(u16, bool)>,
    conditions: Conditions,
    watch: Option<Watch>,
    /// Stops the measuring of the phone.
    halt: Arc<AtomicBool>,
    device: Arc<Mutex<Option<Device>>>,
    /// When this frame began.
    now: f64,
    report: Option<Report>,
    /// What the last run of an earlier game came to, in words.
    last: Option<String>,
    past: Vec<Past>,
    tab: Tab,
    note: Option<(String, f64)>,
    buttons: Vec<(ScreenWidgetId, Tab)>,
    copy: Option<ScreenWidgetId>,
    /// The screen is to open, once the game has been without any for so long, and since when it has been.
    open: Option<(f64, f64)>,
}

struct Shared {
    began: Instant,
    state: Mutex<State>,
    /// Sections in view that have something to draw.
    sections: AtomicUsize,
    loading: AtomicBool,
    about: OnceLock<About>,
    /// When the world's tick began.
    tick: Mutex<Option<Instant>>,
}

impl Default for Shared {
    fn default() -> Shared {
        Shared {
            began: Instant::now(),
            state: Mutex::default(),
            sections: AtomicUsize::new(0),
            loading: AtomicBool::new(false),
            about: OnceLock::new(),
            tick: Mutex::default(),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn folder(game: PathBuf) -> PathBuf {
    game.join("benchmarks")
}
fn undo_file(game: PathBuf) -> PathBuf {
    folder(game).join("starling-bench-undo.txt")
}
fn list_file(game: PathBuf) -> PathBuf {
    folder(game).join("starling-bench-runs.txt")
}

/// What an ended game leaves: the world's folder, the resolution, and the commands that put it back.
fn undo_text(world: &str, scale: u16, dynamic: bool, lines: &[String]) -> String {
    format!("{world}\n{scale} {dynamic}\n{}\n", lines.join("\n"))
}
fn undo_read(text: &str, world: &str) -> Option<(u16, bool, Vec<String>)> {
    let mut lines = text.lines();
    if lines.next()? != world {
        return None;
    }
    let (scale, dynamic) = lines.next()?.split_once(' ')?;
    let rest: Vec<_> = lines.map(str::to_owned).collect();
    (!rest.is_empty()).then_some((scale.parse().ok()?, dynamic.parse().ok()?, rest))
}

/// The first place for new land that this world has nothing of yet.
fn free_land(save: &Path) -> u32 {
    let regions = ["dimensions/minecraft/overworld/region", "region"].map(|r| save.join(r));
    let used = |n: &u32| {
        let [x, _, z] = plan::new_land(*n).at.map(|v| (v as i32).div_euclid(512));
        regions.iter().any(|r| r.join(format!("r.{x}.{z}.mca")).exists())
    };
    (0..1000).find(|n| !used(n)).unwrap_or(0)
}

impl Shared {
    fn now(&self) -> f64 {
        self.began.elapsed().as_secs_f64()
    }

    /// Why no run can start here, if none can.
    fn trouble(&self, host: &dyn ClientHost) -> Option<&'static str> {
        match host.client_session().client_server() {
            Some(server) if server.integrated_local && server.save_folder.is_some() => None,
            Some(_) => Some("This is somebody else's world. Open a world of your own for a benchmark."),
            None => Some("Open a world of your own first."),
        }
    }

    /// The player asks for a run.
    fn want(&self, host: &mut dyn ClientHost, mode: Mode) -> bool {
        if self.trouble(host).is_some() {
            return false;
        }
        let Some(folder) = host.client_session().client_server().and_then(|s| s.save_folder.map(str::to_owned)) else {
            return false;
        };
        let controls = host.render_controls();
        {
            let mut s = lock(&self.state);
            if s.run.is_some() || s.wanted.is_some() {
                return false;
            }
            (s.wanted, s.ready, s.note) = (Some(mode), None, None);
            s.scale = Some((controls.resolution_scale, controls.dynamic_resolution));
            s.tasks.push_back(Task::Begin {
                folder,
                scale: controls.resolution_scale,
                dynamic: controls.dynamic_resolution,
            });
        }
        // The world stands still while a screen is open.
        for _ in 0..4 {
            if host.playing() || !host.close_screen() {
                break;
            }
        }
        true
    }

    /// The world is ready: off it goes.
    fn begin(&self, host: &mut dyn ClientHost, mode: Mode, seed: Option<i64>) {
        let options = host.graphics_options();
        let controls = host.render_controls();
        let save = host.client_session().client_server().and_then(|s| s.save_folder.map(str::to_owned));
        let land = save.map_or(0, |f| free_land(&host.instance_dir().join("saves").join(f)));
        let conditions = Conditions {
            about: self.about.get_or_init(About::read).clone(),
            threads: std::thread::available_parallelism().map_or(1, usize::from),
            memory: device::all_memory(),
            game: host.game_version().to_owned(),
            sunrise: host.sunrise_version().to_owned(),
            seed,
            render_distance: options.render_distance,
            simulation_distance: options.simulation_distance,
            window: host.window_size().unwrap_or_default(),
            scale: controls.resolution_scale,
            dynamic: controls.dynamic_resolution,
            upscaling: format!("{:?}", controls.upscaling),
            frame_generation: format!("{:?}", controls.frame_generation),
            shaders: host.shader_pack_active(),
        };
        host.set_session_vsync(Some(false));
        host.set_session_view_bobbing(Some(false));
        // Half of it each way has to be a resolution that the game can draw.
        let mut run = Run::new(mode, controls.resolution_scale >= 100, options.render_distance, land);
        let now = self.now();
        let orders = run.begin(now);
        {
            let mut s = lock(&self.state);
            (s.now, s.conditions, s.run, s.watch) = (now, conditions, Some(run), Some(Watch::start()));
        }
        self.obey(host, orders);
    }

    fn obey(&self, host: &mut dyn ClientHost, orders: Vec<Order>) {
        for order in orders {
            match order {
                Order::Device => {
                    let (to, folder) = {
                        let mut s = lock(&self.state);
                        s.halt = Arc::default();
                        // What a run that was stopped found is not for this one.
                        *lock(&s.device) = None;
                        ((s.device.clone(), s.halt.clone()), folder(host.instance_dir()))
                    };
                    let _ = fs::create_dir_all(&folder);
                    let work = move || {
                        let found = device::measure(&folder, &to.1);
                        if !to.1.load(Ordering::Relaxed) {
                            *lock(&to.0) = Some(found);
                        }
                    };
                    if std::thread::Builder::new().name("bench-device".into()).spawn(work).is_err() {
                        *lock(&lock(&self.state).device) = Some(Device::default());
                    }
                }
                Order::Half(on) => {
                    let kept = lock(&self.state).scale;
                    if let Some((scale, dynamic)) = kept {
                        self.resolution(host, if on { scale / 2 } else { scale }, dynamic && !on);
                    }
                }
                Order::Finished => self.finish(host),
                order => {
                    let mut s = lock(&self.state);
                    if let Order::Act(act) = order {
                        s.set = act.is_none();
                    }
                    s.tasks.push_back(Task::Do(order));
                }
            }
        }
    }

    fn resolution(&self, host: &mut dyn ClientHost, scale: u16, dynamic: bool) {
        let now = host.render_controls();
        if (now.resolution_scale, now.dynamic_resolution) != (scale, dynamic) {
            let mut change = RenderControlsChange::default();
            change.resolution_scale = Some(scale);
            change.dynamic_resolution = Some(dynamic);
            host.apply_render_controls(&change);
        }
    }

    /// The client's settings as they were, and word to the world to do the same.
    fn put_back(&self, host: &mut dyn ClientHost) {
        let kept = {
            let mut s = lock(&self.state);
            s.halt.store(true, Ordering::Relaxed);
            (s.run, s.wanted, s.ready, s.watch) = (None, None, None, None);
            // What was ordered but not done yet is not to be done any more.
            s.tasks.retain(|t| matches!(t, Task::Begin { .. }));
            s.tasks.push_back(Task::End);
            s.scale.take()
        };
        host.set_session_vsync(None);
        host.set_session_view_bobbing(None);
        if let Some((scale, dynamic)) = kept {
            self.resolution(host, scale, dynamic);
        }
    }

    fn cancel(&self, host: &mut dyn ClientHost, why: &str) {
        self.put_back(host);
        let now = self.now();
        lock(&self.state).note = Some((format!("Benchmark stopped: {why}."), now));
    }

    fn finish(&self, host: &mut dyn ClientHost) {
        let report = {
            let mut s = lock(&self.state);
            let Some(run) = s.run.take() else { return };
            let seconds = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            Report {
                created: report::date(seconds),
                mode: run.mode,
                conditions: s.conditions.clone(),
                scenes: run.scenes,
                looks: s.watch.as_ref().map(Watch::looks).unwrap_or_default(),
                peak: device::memory("VmHWM:"),
            }
        };
        self.put_back(host);
        if let Err(e) = save(host.instance_dir(), &report) {
            let now = self.now();
            lock(&self.state).note = Some((format!("The report could not be written: {e}"), now));
        }
        let mut s = lock(&self.state);
        s.past = read_past(host.instance_dir());
        (s.report, s.tab, s.open) = (Some(report), Tab::Scenes, Some((HOME, f64::MAX)));
    }

    /// Shows and hides what belongs to the tab.
    fn dress(&self, host: &mut dyn ClientHost, tab: Tab) {
        let (buttons, copy, has) = {
            let mut s = lock(&self.state);
            s.tab = tab;
            (s.buttons.clone(), s.copy, s.report.is_some() || s.last.is_some())
        };
        if let Some(widgets) = host.screen_widgets() {
            for (id, of) in buttons {
                widgets.set_visible(id, of == tab);
            }
            if let Some(copy) = copy {
                widgets.set_active(copy, has);
            }
        }
    }
}

fn save(game: PathBuf, report: &Report) -> std::io::Result<()> {
    let to = folder(game.clone());
    fs::create_dir_all(&to)?;
    fs::write(to.join(format!("{}.json", report.file())), report.json())?;
    fs::write(to.join(format!("{}.txt", report.file())), report.text())?;
    let mut list = fs::OpenOptions::new().create(true).append(true).open(list_file(game))?;
    writeln!(list, "{}", report.line())
}

/// The words of the newest run that has its file still.
fn read_last(game: PathBuf, past: &[Past]) -> Option<String> {
    past.iter().find_map(|p| fs::read_to_string(folder(game.clone()).join(format!("{}.txt", report::file(&p.created, &p.key())))).ok())
}

fn read_past(game: PathBuf) -> Vec<Past> {
    report::past(&fs::read_to_string(list_file(game)).unwrap_or_default())
}

#[derive(Clone, Default)]
struct Bench {
    shared: Arc<Shared>,
}

impl Bench {
    /// The world's side of a tick: what the client asked for, and what goes on over the floor.
    fn work(&self, host: &mut dyn ServerHost) {
        let tasks: Vec<_> = lock(&self.shared.state).tasks.drain(..).collect();
        for task in tasks {
            match task {
                Task::Begin { folder, scale, dynamic } => self.ready(host, &folder, scale, dynamic),
                Task::Do(Order::Go(pose)) => world::go(host, pose),
                Task::Do(Order::Night(on)) => world::night(host, on),
                Task::Do(Order::Act(Some(act))) => {
                    world::hold(host, true);
                    let mut s = lock(&self.shared.state);
                    (s.act, s.floor) = (Some((act, None)), true);
                }
                Task::Do(Order::Act(None)) => self.clear(host),
                Task::Do(_) => {}
                Task::End => self.end(host),
            }
        }
        let act = lock(&self.shared.state).act;
        if let Some((act, since)) = act {
            let since = match since {
                None => world::build(host, act).then_some(0),
                Some(n) => {
                    world::act(host, act, n + 1);
                    Some(n + 1)
                }
            };
            let mut s = lock(&self.shared.state);
            s.act = Some((act, since));
            s.set = since.is_some_and(|n| n >= world::SET);
        }
        let repair = {
            let mut s = lock(&self.shared.state);
            match &mut s.repair {
                Some((_, wait)) if *wait > 0 => {
                    *wait -= 1;
                    (*wait == REPAIR - 1).then_some(None)
                }
                Some(_) => s.repair.take().map(|(lines, _)| Some(lines)),
                None => None,
            }
        };
        match repair {
            Some(None) => world::hold(host, true),
            Some(Some(lines)) => {
                world::clear(host);
                world::hold(host, false);
                if world::undo(host, &lines) {
                    let _ = fs::remove_file(undo_file(host.instance_dir()));
                }
            }
            None => {}
        }
    }

    fn ready(&self, host: &mut dyn ServerHost, world: &str, scale: u16, dynamic: bool) {
        let now = self.shared.now();
        let begun = world::remember(host).and_then(|before| {
            let (lines, file) = (before.undo(), undo_file(host.instance_dir()));
            let written = fs::create_dir_all(folder(host.instance_dir()))
                .and_then(|()| fs::write(file, undo_text(world, scale, dynamic, &lines)));
            // Without it a game that is ended in the middle would leave the player in the air.
            written.map_err(|_| "The game's folder cannot be written to.")?;
            world::prepare(host);
            Ok((lines, world::seed(host)))
        });
        let mut s = lock(&self.shared.state);
        match begun {
            Ok((lines, seed)) => (s.undo, s.ready) = (Some(lines), Some(seed)),
            Err(why) => (s.wanted, s.ready, s.note) = (None, None, Some((why.to_owned(), now))),
        }
    }

    fn clear(&self, host: &mut dyn ServerHost) {
        let was = {
            let mut s = lock(&self.shared.state);
            s.act = None;
            std::mem::take(&mut s.floor)
        };
        if was {
            world::clear(host);
            world::hold(host, false);
        }
    }

    /// Everything as it was.
    fn end(&self, host: &mut dyn ServerHost) {
        self.clear(host);
        let undo = lock(&self.shared.state).undo.take();
        if let Some(lines) = undo
            && world::undo(host, &lines)
        {
            let _ = fs::remove_file(undo_file(host.instance_dir()));
        }
    }

    /// Looks once in each world whether an earlier game was ended in the middle of a run.
    fn look(&self, host: &mut dyn ClientHost) {
        let world = host.client_session().client_server().and_then(|s| s.save_folder.map(str::to_owned));
        {
            let mut s = lock(&self.shared.state);
            if s.looked == world || s.run.is_some() || s.wanted.is_some() {
                return;
            }
            s.looked = world.clone();
        }
        let text = fs::read_to_string(undo_file(host.instance_dir())).ok();
        let Some((scale, dynamic, lines)) = text.zip(world).and_then(|(t, w)| undo_read(&t, &w)) else { return };
        self.shared.resolution(host, scale, dynamic);
        let now = self.shared.now();
        let mut s = lock(&self.shared.state);
        s.repair = Some((lines, REPAIR));
        s.note = Some(("The last benchmark was cut off. You and the world are put back.".into(), now));
    }
}

#[mod_api::sunrise_mod]
impl Hooks for Bench {
    // ------------------------------------------------------------------ the world's side

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        match event.phase {
            ServerTickPhase::ServerTickStart { .. } => {
                *lock(&self.shared.tick) = Some(Instant::now());
                self.work(host);
            }
            ServerTickPhase::ServerTickEnd { .. } => {
                if let Some(began) = lock(&self.shared.tick).take()
                    && let Some(run) = &mut lock(&self.shared.state).run
                {
                    run.tick(began.elapsed().as_secs_f64() * 1000.0);
                }
            }
            _ => {}
        }
    }

    fn chunk_load(&self, _: &mut dyn ServerHost, event: &mut ChunkLoadEvent<'_>) {
        let now = self.shared.now();
        if let Some(run) = &mut lock(&self.shared.state).run {
            run.chunk(now, event.new);
        }
    }

    /// The world closes in the middle of a run: it is saved as it was before.
    fn server_stopping(&self, host: &mut dyn ServerHost, _: &mut ServerStoppingEvent) {
        self.end(host);
        let mut s = lock(&self.shared.state);
        s.tasks.clear();
        (s.repair, s.looked, s.wanted, s.ready) = (None, None, None, None);
    }

    // ------------------------------------------------------------------ the client's side

    fn render_frame_pre(&self, host: &mut dyn ClientHost, _: &mut RenderFramePreEvent) {
        let now = self.shared.now();
        let (active, ready) = {
            let mut s = lock(&self.shared.state);
            s.now = now;
            (s.run.is_some(), s.wanted.zip(s.ready))
        };
        if let Some((mode, seed)) = ready.filter(|_| !active) {
            let mut s = lock(&self.shared.state);
            (s.wanted, s.ready) = (None, None);
            drop(s);
            self.shared.begin(host, mode, seed);
            return;
        }
        if !active {
            return;
        }
        if !host.playing() {
            // Another world, or none: the server has put it back by itself, or will.
            self.shared.cancel(host, "a menu was opened");
            return;
        }
        let loads = lock(&self.shared.state).run.as_ref().is_some_and(Run::loads);
        self.shared.loading.store(loads, Ordering::Relaxed);
        let mut seen = Seen::default();
        if loads {
            let player = host.local_player().map(|p| p.entity());
            seen.at = player
                .filter(|p| p.level(host).is_some_and(|l| l.dimension() == DimensionKey::OVERWORLD))
                .and_then(|p| p.position(host));
            let _ = host.visit_rendered_chunk_columns(&mut |_| {
                seen.columns += 1;
                std::ops::ControlFlow::Continue(())
            });
            seen.sections = self.shared.sections.load(Ordering::Relaxed);
        }
        let answer = {
            let mut s = lock(&self.shared.state);
            seen.set = s.act.is_none() && !s.tasks.iter().any(|t| matches!(t, Task::Do(Order::Act(_)))) || s.set;
            let found = lock(&s.device).take();
            let Some(run) = &mut s.run else { return };
            if let Some(found) = found {
                run.device(found);
            }
            run.frame(now, seen, device::busy)
        };
        match answer {
            Ok(orders) => self.shared.obey(host, orders),
            Err(why) => self.shared.cancel(host, why),
        }
    }

    fn prepare_render_buffers(&self, _: &dyn ClientHost, event: &mut PrepareRenderBuffersEvent<'_>) {
        if self.shared.loading.load(Ordering::Relaxed) {
            let drawn = event.view.sections.iter().filter(|s| !s.empty).count();
            self.shared.sections.store(drawn, Ordering::Relaxed);
        }
    }

    fn framerate_limit(&self, _: &dyn ClientHost, event: &mut FramerateLimitEvent) {
        if let Some(run) = &lock(&self.shared.state).run {
            event.limit = if run.quiet() { QUIET } else { UNLIMITED };
        }
    }

    fn camera_position(&self, _: &dyn ClientHost, event: &mut CameraPositionEvent<'_>) {
        let s = lock(&self.shared.state);
        if let Some(pose) = s.run.as_ref().and_then(|r| r.pose(s.now)) {
            // The places are where the player stands, as in Sunrise's benchmark.
            let [x, y, z] = pose.at;
            let _ = event.position.set([Some(x), Some(y + EYES), Some(z)]);
        }
    }

    fn compute_camera_angles(&self, _: &dyn ClientHost, event: &mut ComputeCameraAnglesEvent) {
        let s = lock(&self.shared.state);
        if let Some(pose) = s.run.as_ref().and_then(|r| r.pose(s.now)) {
            [event.yaw, event.pitch, event.roll] = [pose.yaw, pose.pitch, 0.0];
        }
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let (to, open) = {
            let mut s = lock(&self.shared.state);
            let to = s.run.as_ref().filter(|r| r.moves()).and_then(|r| r.pose(s.now));
            // On the way back, to the Nether for one, the game closes every screen.
            let free = host.playing() && s.tasks.is_empty();
            let now = s.now;
            let open = s.open.as_mut().is_some_and(|(wait, since)| {
                *since = if free { since.min(now) } else { f64::MAX };
                now - *since >= *wait
            });
            if open {
                s.open = None;
            }
            (to, open)
        };
        if let (Some(pose), Some(player)) = (to, host.local_player()) {
            // The land is loaded round the player, so they come along with the eye.
            let _ = player.entity().set_pos(host, pose.at);
            let _ = host.set_local_rotation(pose.yaw, pose.pitch);
        }
        if open {
            host.mod_screen_open(MOD);
        }
        if host.playing() {
            self.look(host);
        }
    }

    fn register_client_commands(&self, _: &mut dyn ClientHost, event: &mut RegisterClientCommandsEvent<'_>) {
        let shared = self.shared.clone();
        event.commands.push(Command::new("bench").executes_client(move |_, _| {
            // The chat closes after this, so the screen is opened a little later.
            lock(&shared.state).open = Some((0.0, f64::MAX));
            Some(1)
        }));
    }

    // ------------------------------------------------------------------ the screens

    fn screen_init_post(&self, host: &dyn ClientHost, event: &mut ScreenInitPostEvent<'_>) {
        if event.screen.mod_screen == Some(MOD) {
            self.fill(host, event);
        } else if event.screen.id == "paused" {
            self.offer(event);
        }
    }

    fn screen_render_background(&self, host: &dyn ClientHost, event: &mut ScreenRenderBackgroundEvent<'_>) {
        if event.screen.mod_screen != Some(MOD) {
            return;
        }
        let s = lock(&self.shared.state);
        let page = Page {
            tab: s.tab,
            report: s.report.as_ref(),
            last: s.last.as_deref(),
            past: &s.past,
            trouble: self.shared.trouble(host),
            note: s.note.as_ref().map(|(text, _)| text.as_str()),
        };
        page::draw(&mut *event.draw, &page);
    }

    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        if !host.playing() {
            return;
        }
        let s = lock(&self.shared.state);
        if let Some(run) = &s.run {
            let (at, of, name, doing) = run.progress(s.now);
            let heat = s.watch.as_ref().and_then(|w| w.looks().last().and_then(|l| l.heat));
            page::going(&mut *event.draw, &page::Going { scene: (at, of), name, doing, rate: run.rate(), heat });
        } else if let Some((text, since)) = &s.note
            && s.now - since < NOTE
        {
            page::note(&mut *event.draw, text);
        }
    }
}

impl Bench {
    /// The mod's own screen: the tabs, the three runs, Copy and Done.
    fn fill(&self, host: &dyn ClientHost, event: &mut ScreenInitPostEvent<'_>) {
        let [_, _, w, h] = event.screen.rect;
        let l = page::layout([w, h]);
        let can = self.shared.trouble(host).is_none();
        let (tab, has) = {
            let mut s = lock(&self.shared.state);
            if s.past.is_empty() {
                s.past = read_past(host.instance_dir());
            }
            if s.report.is_none() && s.last.is_none() {
                s.last = read_last(host.instance_dir(), &s.past);
            }
            (s.tab, s.report.is_some() || s.last.is_some())
        };
        for (rect, (tab, name)) in l.tabs.into_iter().zip(page::TABS) {
            let shared = self.shared.clone();
            event.widgets.add_button(Button::new(rect, Text::literal(name), move |_, host| shared.dress(host, tab)));
        }
        let mut buttons = Vec::new();
        for (rect, mode) in page::starts(&l).into_iter().zip([Mode::Quick, Mode::Full, Mode::Heat]) {
            let shared = self.shared.clone();
            let press = move |_: &mut _, host: &mut dyn ClientHost| {
                shared.want(host, mode);
            };
            let button = Button::new(rect, Text::literal(mode.name()), press).active(can).visible(tab == Tab::Start);
            buttons.push((event.widgets.add_button(button), Tab::Start));
        }
        let shared = self.shared.clone();
        let copy = Button::new(l.foot[0], Text::literal("Copy result"), move |state, host| {
            let text = {
                let s = lock(&shared.state);
                s.report.as_ref().map(Report::text).or_else(|| s.last.clone())
            };
            let done = text.is_some_and(|t| host.set_clipboard_text(&t));
            state.message = Text::literal(if done { "Copied" } else { "Could not copy" });
        });
        let copy = event.widgets.add_button(copy.active(has));
        event.widgets.add_button(Button::new(l.foot[1], Text::translate("gui.done", vec![]), |_, host| {
            host.mod_screen_close(MOD);
        }));
        let mut s = lock(&self.shared.state);
        (s.buttons, s.copy) = (buttons, Some(copy));
    }

    /// The button on the game's own menu, in the first corner that nothing is in.
    fn offer(&self, event: &mut ScreenInitPostEvent<'_>) {
        let [_, _, w, h] = event.screen.rect;
        let (bw, bh) = (90.0, 20.0);
        let corners = [[4.0, h - bh - 4.0], [w - bw - 4.0, h - bh - 4.0], [4.0, 4.0], [w - bw - 4.0, 4.0]];
        let free = |[x, y]: [f32; 2]| {
            event.widgets.children().iter().filter(|c| c.visible).all(|c| {
                let [cx, cy, cw, ch] = c.rect;
                cx >= x + bw || cx + cw <= x || cy >= y + bh || cy + ch <= y
            })
        };
        let [x, y] = corners.into_iter().find(|c| free(*c)).unwrap_or(corners[0]);
        let shared = self.shared.clone();
        event.widgets.add_button(Button::new([x, y, bw, bh], Text::literal("Benchmark"), move |_, host| {
            {
                let mut s = lock(&shared.state);
                s.tab = if s.report.is_some() { s.tab } else { Tab::Start };
            }
            host.mod_screen_open_child(MOD);
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plan::Kind;

    #[test]
    fn what_an_ended_game_leaves_is_for_its_own_world_alone() {
        let lines = vec!["tp".to_owned(), "gamemode survival".to_owned()];
        let text = undo_text("New World (2)", 100, true, &lines);
        assert_eq!(undo_read(&text, "New World (2)"), Some((100, true, lines)));
        assert_eq!(undo_read(&text, "New World"), None);
        for broken in ["", "New World (2)", "New World (2)\n100", "New World (2)\n100 true\n"] {
            assert_eq!(undo_read(broken, "New World (2)"), None);
        }
    }

    #[test]
    fn new_land_is_where_nothing_is() {
        let save = std::env::temp_dir().join(format!("starling-bench-land-{}", std::process::id()));
        let region = save.join("dimensions/minecraft/overworld/region");
        fs::create_dir_all(&region).unwrap();
        assert_eq!(free_land(&save), 0);
        fs::write(region.join("r.58.58.mca"), []).unwrap();
        assert_eq!(free_land(&save), 1);
        fs::remove_dir_all(&save).unwrap();
    }

    #[test]
    fn every_kind_of_scene_is_known() {
        for stage in plan::stages(Mode::Full, true) {
            assert_eq!(stage.seconds == 0.0, matches!(stage.kind, Kind::Device | Kind::NewLand | Kind::SavedLand));
        }
    }
}
