//! Mobile Fighters: jets to board and fly, made for a phone's touch screen. The flight model, the
//! shape, the paint (tools/paint.py) and the sounds (tools/sounds.py) are all this mod's own.
//!
//! The server flies the jet. The pilot's client sends its stick, look and trigger each tick, and
//! gets back what the instruments show.
mod arms;
mod effects;
mod feel;
mod hitbox;
mod model;
mod radar;
mod rules;
mod turn;
mod ui;
mod voice;

use mod_api::*;
use rules::{Controls, Flight};
use std::collections::HashMap;
use std::ops::ControlFlow;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use turn::Turn;

const JET: &str = "mobile_fighters:fighter";
/// The fireball a lost jet leaves: an entity, so that it is drawn as the jet is.
const FIREBALL: &str = "mobile_fighters:fireball";
const MISSILE: &str = "mobile_fighters:missile";
/// What the jet is called on the screen.
const AIRCRAFT: &str = "F-22 RAPTOR";
const MOD: &str = "mobile_fighters";
/// The item that parks the jet.
const ITEM: &str = "mobile_fighters:fighter";
const TEXTURE: &str = "mobile_fighters:entity/fighter";
/// The pilot's place in the jet: up, and ahead of its middle.
const SEAT: [f64; 2] = [0.85, 5.2];
/// Ticks without word from the pilot's client before the stick is taken as let go.
const STALE: u32 = 20;
const GUN_RANGE: f64 = 160.0;
const GUN_DAMAGE: f32 = 7.0;
/// What stops at the jet's skin.
const SHOTS: [&str; 5] = [
    "minecraft:arrow",
    "minecraft:spectral_arrow",
    "minecraft:snowball",
    "minecraft:small_fireball",
    "minecraft:egg",
];

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Pilot's client to server, each tick while flying.
#[derive(Clone, Copy, Debug, Default, PartialEq, Wire)]
struct Stick {
    throttle: f32,
    side: f32,
    mode: u8,
    fire: bool,
    /// Get out: only asked for while the game shows the pilot no jet to get out of.
    leave: bool,
    /// How far the finger, or the mouse, has gone: right and down, in degrees.
    drag: [f32; 2],
    /// Pressed since the last word: a missile off, a salvo of flares out.
    launch: bool,
    flare: bool,
    /// The colour of the trail, 0 for none.
    smoke: u8,
    /// The first word of a flight: nothing of the last one's goes with it.
    fresh: bool,
    /// In the air: which way this client has already turned the jet, in yaw, pitch and roll.
    flown: bool,
    facing: [f32; 3],
}

impl Stick {
    /// Takes the place of `last`, of which no drag may be lost.
    fn after(mut self, last: Option<Stick>) -> Self {
        let last = last.filter(|_| !self.fresh);
        let before = last.map_or([0.0; 2], |l| l.drag);
        self.drag = std::array::from_fn(|i| {
            let sum = self.drag[i] + before[i];
            if sum.is_finite() { sum.clamp(-180.0, 180.0) } else { 0.0 }
        });
        self.launch |= last.is_some_and(|l| l.launch);
        self.flare |= last.is_some_and(|l| l.flare);
        self
    }
}

/// A player's client to server: they used or struck the jet's drawn shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Wire)]
struct Touch {
    jet: u32,
    strike: bool,
}
/// How far a player reaches to the jet's skin, and the leeway the server gives.
const REACH: f64 = 4.5;
const LEEWAY: f64 = 1.5;

/// Server to those near: a jet went up, here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Wire)]
struct Blast {
    jet: u32,
    at: [f64; 3],
    /// How it was moving.
    go: [f64; 3],
    size: f32,
}

/// Server to those near: someone hangs from a parachute, or no longer does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Wire)]
struct Chute {
    who: u32,
    open: bool,
}
/// Lower than this above the ground there is no time for a parachute, nor need of one.
const EJECT_HEIGHT: f64 = 7.0;
/// Blocks a tick at the speed of sound.
const SOUND: f64 = 17.15;

/// Server to those who see the jet, each tick while it moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Wire)]
struct Panel {
    entity: u32,
    throttle: f32,
    speed: f32,
    roll: f32,
    burner: bool,
    /// Full throttle with the stick let go: the next push lights the afterburner.
    armed: bool,
    gear: bool,
    stalling: bool,
    at: [f64; 3],
    yaw: f32,
    pitch: f32,
    /// Counts up, so that a panel arriving twice is told from the next.
    tick: u32,
    /// The radar is holding it above the land.
    guided: bool,
    /// It is about to hit something.
    pull_up: bool,
    /// What the hull has lost, of 100.
    damage: f32,
    /// Set in the copy sent to the pilot alone, until they are out.
    mine: bool,
    missiles: u8,
    salvos: u8,
    /// Salvos fired in all, so that each is seen once.
    flared: u8,
    smoke: u8,
    /// How far the seeker is to a lock, 0 to 1, and on what.
    lock: f32,
    target: [f64; 3],
    /// A missile is after it.
    hunted: bool,
    /// On its wheels.
    grounded: bool,
    /// Degrees the nose is off the pilot's aim, for a climb the radar flies.
    lean: f32,
    firing: bool,
}

/// Server to the pilot: one of [`voice::CUES`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Wire)]
struct Cue {
    which: u8,
    volume: f32,
    pitch: f32,
}

/// One jet on the server. Kept by entity id, so a reloaded jet starts at rest.
#[derive(Default)]
struct Jet {
    flight: Flight,
    grounded: bool,
    started: bool,
    age: u32,
    /// Who was told they fly it.
    pilot: Option<EntityRef>,
    guide: radar::Guide,
    /// Degrees the nose is off the pilot's aim while the radar flies the climb.
    lean: f32,
    /// It waits for land to load.
    waited: bool,
    /// It is over land that has not loaded.
    blind: bool,
    /// What was last heard of it: the burner lit, the gear out, faster than sound.
    lit: bool,
    geared: Option<bool>,
    boomed: bool,
    /// What the hull has lost, of 100, and the age before which another scrape is the same one.
    damage: f64,
    spared: u32,
    /// Whether others can stand on it and bump into it, and how its boxes were last turned.
    solid: Option<Option<[f32; 3]>>,
    rack: arms::Rack,
    /// What the seeker is on, and for how many ticks.
    target: Option<(EntityRef, u32)>,
    flared: u8,
    /// The age until which its flares draw missiles off, and until which it is warned of one.
    drawing: u32,
    hunted: u32,
    /// What missiles did to it since its last tick.
    struck: f64,
    /// In the water.
    wet: bool,
}

/// A missile on its way.
#[derive(Clone, Copy, Debug)]
struct Shot {
    target: Option<EntityRef>,
    /// The flares it was drawn off to.
    lure: Option<[f64; 3]>,
    go: [f64; 3],
    age: u32,
    jet: EntityRef,
    pilot: EntityRef,
}
/// Slower than this the jet is solid to others. Faster, it strikes them.
const SOLID: f64 = 0.35;

#[derive(Default)]
struct ServerState {
    jets: HashMap<EntityRef, Jet>,
    /// By the pilot's entity id: the last stick, and its age in ticks.
    sticks: HashMap<u32, (Stick, u32)>,
    /// Who touched which jet since its last tick.
    touches: Vec<(EntityRef, Touch)>,
    /// Who hangs from a parachute, and for how many ticks.
    chutes: HashMap<EntityRef, u32>,
    shots: HashMap<EntityRef, Shot>,
    /// Explosions to come at the end of this tick, and how strong. Not at once: the game sweeps out
    /// what is gone when something explodes, and while it goes through its entities that ends it.
    booms: Vec<(LevelRef, [f64; 3], f32)>,
}

/// A jet faster than the world arrives is in chunks this client has not been sent, and the game
/// hides what is in those: it takes the jet away and the pilot off it. The server still flies
/// both, and its panels still come, so the client goes by them until the jet is back.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bridge {
    jet: u32,
    /// Client ticks since the last panel.
    quiet: u32,
}
/// Ticks without a panel before the pilot is taken as out after all: a slow server gets time.
const BRIDGE_LOST: u32 = 100;
/// `Player`'s own attachment: how far below the seat its feet are.
const FEET: f64 = 0.6;

struct ClientState {
    /// The jet the server last said this player flies.
    mine: Option<Bridge>,
    /// Whether that jet is hidden, and drawn and flown from its panels.
    bridged: bool,
    keys: MovementKeys,
    vector: [f32; 2],
    /// The speed mode asked for, kept from one flight to the next.
    mode: u8,
    /// Sprint as the last tick had it: pressing it steps the mode.
    sprint: bool,
    /// By jet: how far its wheels have turned, in radians, and how far out they are, 0 to 1.
    wheels: HashMap<u32, [f32; 2]>,
    /// Jets heard of since the last tick.
    moved: Vec<u32>,
    /// Crashes still burning, and their age.
    blasts: Vec<(Blast, u32)>,
    /// Fireballs seen, so that none starts twice.
    noticed: Vec<u32>,
    /// By who hangs from one: the parachute's age.
    chutes: HashMap<u32, u32>,
    /// Whether this player was among them last tick.
    hanging: bool,
    /// How hard the view shakes, 0 to 1.
    shake: f32,
    ticks: u32,
    /// Ticks the mode's name still shows large.
    announce: u32,
    /// The jet the player sits in.
    riding: Option<u32>,
    /// The jet this client is turning, while it is in the air.
    own: Option<Own>,
    /// How far time has gone at the frames, past the last tick, in ticks.
    ahead: f32,
    /// The finger's drag since the server was last told, and what of it pulls on the runway.
    dragged: [f32; 2],
    runway: f32,
    /// By jet: the client tick it was last heard from, and its loops.
    heard: HashMap<u32, u32>,
    voices: HashMap<u32, Voice>,
    /// By jet: the last two panels, to draw between them.
    panels: HashMap<u32, (Panel, Panel)>,
    /// What this mod last set the pilot's view to: what it is off that is the finger's drag.
    held: Option<[f32; 2]>,
    /// By jet: the attitude it is drawn at, last tick and now. It goes after the panels at an even
    /// pace, for they do not come one a tick.
    drawn: HashMap<u32, (Turn, Turn)>,
    /// Which of [`VIEWS`] the pilot has.
    view: usize,
    /// The view's name still shows large for so many ticks.
    view_named: u32,
    /// How the outside camera is turned, last tick and now.
    camera: Option<(Turn, Turn)>,
    /// Where the steady views look, and for how long the jet has been on its back.
    heading: f32,
    turned_over: u32,
    /// The tick in which the pilot's jet was last drawn about the pilot.
    drew: Option<u32>,
    /// Ticks in the jet, for the icons to come up one by one.
    aboard: u32,
    /// How the player looked out before climbing in.
    looked: Option<CameraType>,
    /// Attack and Use, whether they are down and whether they went down since the last tick.
    held_keys: [bool; 2],
    pressed: [bool; 2],
    smoke: u8,
    /// The phone's buttons, read on boarding.
    layout: Option<ui::Layout>,
    /// This mod has hidden the game's own HUD, and with it the phone's own pictures.
    hidden: bool,
    /// The player asked the flight menu for the bag: let it open.
    bag: bool,
    /// The flight menu's size when last drawn.
    menu: [f32; 2],
    contacts: Vec<([f64; 3], ui::Contact)>,
    /// Flares burning: where, how they fall, and their age.
    flares: Vec<([f64; 3], [f64; 3], u32)>,
    /// By missile: where it was last tick.
    trails: HashMap<u32, [f64; 3]>,
}

/// The pilot's own jet as this client flies it: nothing it does waits for the server.
#[derive(Clone, Copy, Debug, Default)]
struct Own {
    turn: Turn,
    yaw: f32,
    feel: feel::Feel,
    lean: f32,
}

impl Own {
    /// As it is drawn: with the nose up or down the climb the radar flies.
    fn drawn(&self) -> Turn {
        if self.lean.abs() < 0.05 {
            return self.turn;
        }
        let [yaw, pitch, roll] = self.turn.angles(self.yaw);
        Turn::new(yaw, (pitch + self.lean).clamp(-90.0, 90.0), roll)
    }
}

/// The loops playing for one jet, and whether they are those of the player's own.
#[derive(Default)]
struct Voice {
    own: bool,
    loops: Vec<(voice::Level, Option<SoundRef>)>,
}
/// Client ticks without word of a jet before it falls silent.
const FALLS_SILENT: u32 = 30;

/// A view from outside.
struct View {
    name: &'static str,
    /// Blocks behind the jet, and above.
    back: f32,
    up: f64,
    /// It turns over with the jet, or stays upright and lets the jet do the moving.
    turns: bool,
}
const VIEWS: [View; 4] = [
    View { name: "CHASE", back: 17.0, up: 3.2, turns: true },
    View { name: "FAR", back: 36.0, up: 5.5, turns: true },
    View { name: "STEADY CHASE", back: 17.0, up: 3.2, turns: false },
    View { name: "STEADY FAR", back: 36.0, up: 5.5, turns: false },
];
/// How much of the way to the last panel the drawn jet goes in a tick.
const GLIDES: f64 = 0.62;
/// The same for a steady view and the jet's heading, and the ticks upside down before it minds.
const SWINGS: f32 = 0.16;
const TURNED_OVER: u32 = 50;
/// Ticks the outside camera is behind the jet's turns: the jet is seen to move, and no more.
const FOLLOWS: f32 = 0.7;

impl Panel {
    fn turn(&self) -> Turn {
        Turn::new(self.yaw, self.pitch, self.roll)
    }
}

impl Default for ClientState {
    fn default() -> Self {
        Self {
            mine: None,
            bridged: false,
            keys: MovementKeys::default(),
            vector: [0.0; 2],
            mode: rules::DEFAULT_MODE,
            sprint: false,
            announce: 0,
            wheels: HashMap::new(),
            moved: Vec::new(),
            blasts: Vec::new(),
            noticed: Vec::new(),
            chutes: HashMap::new(),
            hanging: false,
            shake: 0.0,
            ticks: 0,
            riding: None,
            own: None,
            ahead: 0.0,
            dragged: [0.0; 2],
            runway: 0.0,
            heard: HashMap::new(),
            voices: HashMap::new(),
            panels: HashMap::new(),
            held: None,
            drawn: HashMap::new(),
            view: 0,
            view_named: 0,
            camera: None,
            heading: 0.0,
            turned_over: 0,
            drew: None,
            aboard: 0,
            looked: None,
            held_keys: [false; 2],
            pressed: [false; 2],
            smoke: 0,
            layout: None,
            hidden: false,
            bag: false,
            menu: [0.0; 2],
            contacts: Vec::new(),
            flares: Vec::new(),
            trails: HashMap::new(),
        }
    }
}

impl ClientState {
    /// The attitude to draw jet `id` at.
    fn attitude(&self, id: u32, partial: f32) -> Option<Turn> {
        if let Some(own) = self.own.filter(|_| self.riding == Some(id)) {
            return Some(own.drawn());
        }
        self.drawn
            .get(&id)
            .map(|(last, now)| last.toward(*now, partial.into()))
            .or_else(|| self.panels.get(&id).map(|p| p.1.turn()))
    }

    /// Once a tick, however many panels came in it: none, one or two.
    fn glide(&mut self) {
        let own = self.riding.zip(self.own);
        for (id, (_, now)) in &self.panels {
            if let Some((_, own)) = own.filter(|o| o.0 == *id) {
                let is = own.drawn();
                self.drawn.insert(*id, (is, is));
                continue;
            }
            let to = now.turn();
            let drawn = self.drawn.entry(*id).or_insert((to, to));
            *drawn = (drawn.1, drawn.1.toward(to, GLIDES));
        }
        self.drawn.retain(|id, _| self.panels.contains_key(id));
    }

    /// The camera button: the next view.
    fn next_view(&mut self) {
        self.set_view((self.view + 1) % VIEWS.len());
    }

    fn set_view(&mut self, view: usize) {
        self.view = view;
        self.view_named = 50;
        self.camera = None;
        self.follow();
    }

    /// The finger's drag since the last tick, from where the pilot's view is now.
    fn drag(&self, [yaw, pitch]: [f32; 2]) -> [f32; 2] {
        // A view thrown round by the game itself, on arriving somewhere, is no drag of 90 degrees.
        self.held.map_or([0.0; 2], |[y, p]| [rules::wrap(yaw - y), pitch - p].map(|d| d.clamp(-60.0, 60.0)))
    }

    /// Takes the finger's drag up to now.
    fn finger(&mut self, look: [f32; 2]) -> [f32; 2] {
        let by = self.drag(look);
        self.held = self.held.map(|_| look);
        self.dragged = std::array::from_fn(|i| self.dragged[i] + by[i]);
        by
    }

    /// At every frame, `ticks` after the last: the jet and the view go with the finger at once.
    fn frame(&mut self, look: [f32; 2], ticks: f32, partial: f32) {
        // While the game is paused frames still come, and no ticks: then time stands still.
        let ticks = ticks.clamp(0.0, (4.0 - self.ahead).max(0.0));
        self.ahead += ticks;
        let by = self.finger(look);
        self.fly(by, ticks, partial);
    }

    /// At every tick: makes up for frames that did not come.
    fn catch_up(&mut self, look: [f32; 2]) {
        self.ahead -= 1.0;
        let late = (-1.0 - self.ahead).max(0.0);
        self.ahead += late;
        let by = self.finger(look);
        self.fly(by, late, 1.0);
    }

    /// Turns the pilot's jet, if it is in the air. On its wheels the server steers it.
    fn fly(&mut self, by: [f32; 2], ticks: f32, partial: f32) {
        let Some((jet, now)) = self.riding.and_then(|j| Some((j, self.panels.get(&j)?.1))) else {
            self.own = None;
            return;
        };
        let (t, speed) = (rules::tuning(self.mode), f64::from(now.speed));
        if now.grounded {
            self.own = None;
            self.runway = (self.runway + by[1] * feel::PULL).clamp(-25.0, 5.0);
        } else {
            let mut own = self.own.unwrap_or_else(|| {
                // It carries on from how it is drawn, and with what is left of the pull.
                let turn = self.attitude(jet, partial).unwrap_or_else(|| now.turn());
                let [yaw, pitch, _] = turn.angles(now.yaw);
                let left = if self.runway < 0.0 { (self.runway - pitch).min(0.0) } else { 0.0 };
                Own { turn, yaw, feel: feel::Feel { asked: [left, 0.0], ..Default::default() }, lean: 0.0 }
            });
            self.runway = 0.0;
            own.feel.finger(by, t, speed);
            let side = rules::shape(self.vector)[0];
            own.turn = own.feel.steer(own.turn, t, speed, side, ticks).0;
            let [yaw, pitch, roll] = own.turn.angles(own.yaw);
            own.yaw = yaw;
            if now.stalling {
                own.turn = Turn::new(yaw, rules::sag(pitch, ticks), roll);
            }
            own.lean += (now.lean - own.lean) * feel::part(ticks, 2.0);
            self.own = Some(own);
        }
        if VIEWS[self.view].turns && let Some(to) = self.attitude(jet, partial) {
            let was = self.camera.map_or(to, |c| c.1);
            let eye = was.toward(to, feel::part(ticks, FOLLOWS).into());
            self.camera = Some((eye, eye));
        }
    }

    /// Keeps the outside camera's own heading, and brings a steady view round after the jet.
    fn follow(&mut self) {
        self.view_named = self.view_named.saturating_sub(1);
        let Some(jet) = self.riding.and_then(|j| self.attitude(j, 1.0)) else {
            self.camera = None;
            return;
        };
        // The steady views stay behind the jet's heading, but not through a loop, where that
        // turns about and back.
        let upright = jet.apply([0.0, 1.0, 0.0])[1];
        self.turned_over = if upright > 0.15 { 0 } else { self.turned_over.saturating_add(1) };
        let nose = jet.apply([0.0, 0.0, 1.0]);
        let yaw = jet.angles(self.heading)[0];
        if self.camera.is_none() {
            self.heading = yaw;
        } else if nose[0].hypot(nose[2]) > 0.3 && (upright > 0.15 || self.turned_over > TURNED_OVER) {
            self.heading = rules::wrap(self.heading + rules::wrap(yaw - self.heading) * SWINGS);
        }
        if VIEWS[self.view].turns {
            // The frames bring this one round.
            self.camera = self.camera.or(Some((jet, jet)));
        } else {
            let to = Turn::new(self.heading, 4.0, 0.0);
            self.camera = Some((self.camera.map_or(to, |c| c.1), to));
        }
    }

    /// Takes in a panel. The pilot gets each twice, and which comes first is no matter.
    fn hear(&mut self, panel: Panel) {
        if panel.mine {
            self.mine = Some(Bridge { jet: panel.entity, quiet: 0 });
        } else if panel.tick == u32::MAX && self.mine.is_some_and(|m| m.jet == panel.entity) {
            self.mine = None;
            return;
        }
        let last = self.panels.get(&panel.entity).map_or(panel, |p| p.1);
        if last.tick != panel.tick || !self.panels.contains_key(&panel.entity) {
            self.panels.insert(panel.entity, (last, panel));
            self.heard.insert(panel.entity, self.ticks);
            let out = f32::from(u8::from(panel.gear));
            let [spin, down] = self.wheels.entry(panel.entity).or_insert([0.0, out]);
            *down += (out - *down).clamp(-0.05, 0.05);
            if panel.gear {
                *spin = (*spin - panel.speed / 0.38) % std::f32::consts::TAU;
            }
            if self.moved.len() < 64 {
                self.moved.push(panel.entity);
            }
        }
    }

    /// Takes in a blast. When too many burn, a small one makes room, or else the oldest: a crash
    /// is never the one left out.
    fn boom(&mut self, blast: Blast) {
        // The pilot is told twice.
        if self.blasts.iter().any(|(b, _)| b.jet == blast.jet) {
            return;
        }
        if self.blasts.len() >= 8 {
            let first = (0..self.blasts.len()).max_by_key(|&i| (self.blasts[i].0.size < 1.0, self.blasts[i].1));
            first.map(|i| self.blasts.remove(i));
        }
        // Its engine is heard no more.
        self.heard.remove(&blast.jet);
        self.blasts.push((blast, 0));
    }

    /// Takes in a fireball that is in sight: a crash not heard of, unless it is one that was.
    fn notice(&mut self, id: u32, at: [f64; 3]) {
        let known = self.blasts.iter().any(|(b, _)| b.size >= 1.0 && (0..3).all(|i| (b.at[i] - at[i]).abs() < 4.0));
        if !known && !self.noticed.contains(&id) {
            let blast = Blast { jet: id, at: [at[0], at[1] + 1.0, at[2]], go: [0.0; 3], size: 1.3 };
            self.boom(blast);
        }
        if !self.noticed.contains(&id) {
            self.noticed.push(id);
            if self.noticed.len() > 16 {
                self.noticed.remove(0);
            }
        }
    }

    /// Settles which jet this player flies: the one `ridden`, or while the game shows none, the
    /// one the server says, unless it is in sight (`seen`) and so really was left.
    fn settle(&mut self, ridden: Option<u32>, seen: impl Fn(u32) -> bool) -> Option<u32> {
        if let Some(m) = &mut self.mine {
            m.quiet += 1;
            if m.quiet > BRIDGE_LOST || (ridden.is_none() && seen(m.jet)) {
                self.mine = None;
            }
        }
        self.bridged = ridden.is_none() && self.riding.is_some() && self.riding == self.mine.map(|m| m.jet);
        ridden.or(if self.bridged { self.riding } else { None })
    }

    /// Which of Attack and Use went down since the last tick, a quick tap between two too.
    fn press(&mut self, down: [bool; 2]) -> [bool; 2] {
        let new = std::array::from_fn(|i| self.pressed[i] || down[i] && !self.held_keys[i]);
        self.held_keys = down;
        new
    }

    /// Steps the speed mode when Sprint goes down. On a phone set so that pushing the stick up
    /// past its edge sends Sprint, a press only counts while the stick is not pushed up.
    /// With Sprint set to toggle, each press flips it instead.
    fn sprint_key(&mut self, toggles: bool) {
        let pressed = self.keys.sprint != self.sprint && (toggles || self.keys.sprint);
        self.sprint = self.keys.sprint;
        let edge = self.layout.as_ref().is_some_and(ui::Layout::sprints);
        if pressed && (!edge || self.vector[1] < 0.15) {
            self.mode = (self.mode + 1) % rules::MODES.len() as u8;
            self.announce = 40;
        }
    }
}

#[derive(Default)]
struct Mod {
    /// The shape, for drawing a jet the game hides.
    quads: OnceLock<Vec<model::Quad>>,
    server: Arc<Mutex<ServerState>>,
    client: Arc<Mutex<ClientState>>,
    stick: OnceLock<ToServer<Stick>>,
    touch: OnceLock<ToServer<Touch>>,
    panel: Arc<OnceLock<ToClient<Panel>>>,
    blast: Arc<OnceLock<ToClient<Blast>>>,
    chute: Arc<OnceLock<ToClient<Chute>>>,
    cue: Arc<OnceLock<ToClient<Cue>>>,
    cues: Arc<Mutex<Vec<Cue>>>,
    puffs: OnceLock<Puffs>,
}

/// The particles the client draws with.
struct Puffs {
    blast: ParticleKey,
    burst: ParticleKey,
    flame: ParticleKey,
    ember: ParticleKey,
    smoke: ParticleKey,
    column: ParticleKey,
    vapour: ParticleKey,
    dust: ParticleKey,
    spark: ParticleKey,
}

/// How `jet` stands, by the game's own record of it.
fn pose(host: &dyn Host, jet: EntityRef, roll: f32) -> Option<hitbox::Pose> {
    let [yaw, pitch] = jet.rotation(host)?;
    Some(hitbox::Pose { at: jet.position(host)?, yaw, pitch, roll })
}

/// The effect that holds a parachute's rider up.
const SOFT: &str = "minecraft:slow_falling";

/// Sends `chute` to its rider and those who see them.
fn tell(host: &mut dyn ServerHost, channel: &OnceLock<ToClient<Chute>>, who: EntityRef, chute: Chute) {
    let Some(channel) = channel.get() else { return };
    let _ = channel.send_tracking_entity(host, who, false, &chute);
    if let Some(player) = host.living(who).and_then(|l| l.player(host)) {
        let _ = channel.send(host, player, &chute);
    }
}

impl Mod {
    /// Brings everyone under a parachute down softly, and packs it when they land.
    fn hang(&self, host: &mut dyn ServerHost, here: LevelRef) {
        let hanging: Vec<_> = lock(&self.server).chutes.iter().map(|(p, age)| (*p, *age)).collect();
        for (who, age) in hanging {
            let level = who.level(host);
            if level.is_some_and(|l| l != here) {
                continue;
            }
            let down = level.is_none()
                || who.vehicle(host).is_some()
                || age > 6000
                || age > 5 && (who.on_ground(host) != Some(false) || who.is_in_water(host) == Some(true));
            if !down {
                if let Some(age) = lock(&self.server).chutes.get_mut(&who) {
                    *age += 1;
                }
                continue;
            }
            lock(&self.server).chutes.remove(&who);
            if let (Some(living), Some(key)) = (host.living(who), host.effect_key(SOFT)) {
                let _ = living.remove_effect(host, key);
            }
            tell(host, &self.chute, who, Chute { who: who.id(), open: false });
        }
    }

    /// The glare of a crash over the whole view.
    fn dazzle(&self, host: &dyn ClientHost, event: &mut GuiLayerPostEvent<'_>) {
        let Some(eye) = host.local_player().and_then(|p| p.entity().position(host)) else { return };
        let c = lock(&self.client);
        let glare = c.blasts.iter().map(|(b, age)| {
            let far = (0..3).map(|i| (eye[i] - b.at[i]).powi(2)).sum::<f64>().sqrt();
            effects::glare(*age as f32, far / f64::from(b.size.clamp(0.1, 1.0)))
        });
        let glare = glare.fold(0.0, f32::max);
        if glare > 0.01 {
            let [w, h] = event.draw.size();
            event.draw.fill([0.0, 0.0, w, h], ((glare * 255.0) as u32) << 24 | 0xFF_F1D2);
        }
    }

    /// One tick of what only this client draws: crashes, wing vapour, and the shaking view.
    fn show(&self, host: &mut dyn ClientHost) {
        let Some(puffs) = self.puffs.get() else { return };
        let me = host.local_player().map(|p| p.entity());
        let eye = me.and_then(|p| p.position(host));
        // A fireball in sight is a crash, whether or not word of it came.
        let mut seen = Vec::new();
        let mut shots = Vec::new();
        if let Some((level, eye)) = me.and_then(|p| p.level(host)).zip(eye) {
            let _ = level.visit_entities_in(host, eye.map(|v| v - 96.0), eye.map(|v| v + 96.0), &mut |e| {
                match e.kind(host).and_then(|k| k.id(host)).as_deref() {
                    Some(FIREBALL) => seen.extend(e.position(host).map(|at| (e.id(), at))),
                    Some(MISSILE) => shots.extend(e.position(host).map(|at| (e.id(), at))),
                    _ => {}
                }
                ControlFlow::Continue(())
            });
        }
        let (blasts, jets, switched) = {
            let mut c = lock(&self.client);
            c.ticks = c.ticks.wrapping_add(1);
            for (id, at) in seen {
                c.notice(id, at);
            }
            let blasts = c.blasts.clone();
            c.blasts.iter_mut().for_each(|b| b.1 += 1);
            c.blasts.retain(|b| b.1 < effects::LASTS);
            c.chutes.values_mut().for_each(|age| *age += 1);
            let mut moved = std::mem::take(&mut c.moved);
            moved.sort_unstable();
            moved.dedup();
            let jets: Vec<_> = moved.iter().filter_map(|j| c.panels.get(j).copied()).collect();
            c.shake *= 0.85;
            for (b, age) in &blasts {
                let far = eye.map_or(f64::INFINITY, |e| (0..3).map(|i| (e[i] - b.at[i]).powi(2)).sum::<f64>().sqrt());
                c.shake = c.shake.max(effects::shake(*age as f32, far / f64::from(b.size.clamp(0.1, 1.0))));
            }
            // Through the sound barrier with a thump.
            if jets.iter().any(|(last, now)| Some(now.entity) == c.riding && passes_sound(last.speed, now.speed)) {
                c.shake = c.shake.max(0.35);
            }
            let hanging = me.is_some_and(|m| c.chutes.contains_key(&m.id()));
            let switched = (hanging != c.hanging).then_some(hanging);
            c.hanging = hanging;
            (blasts, jets, switched)
        };
        // The parachute in view on the way down.
        if let Some(hanging) = switched {
            let looked = lock(&self.client).looked.unwrap_or(CameraType::FirstPerson);
            host.set_camera_type(if hanging { CameraType::ThirdPersonBack } else { looked });
        }
        for (b, age) in blasts {
            for spark in effects::fireball(b.jet, age, b.go, f64::from(b.size)) {
                let key = match spark.puff {
                    effects::Puff::Blast => puffs.blast,
                    effects::Puff::Burst => puffs.burst,
                    effects::Puff::Flame => puffs.flame,
                    effects::Puff::Ember => puffs.ember,
                    effects::Puff::Smoke => puffs.smoke,
                    effects::Puff::Column => puffs.column,
                };
                let at = std::array::from_fn(|i| b.at[i] + spark.at[i]);
                let _ = host.add_particle(&ParticleOptions::simple(key), at, spark.go);
            }
        }
        self.trail(host, puffs, shots, &jets);
        // A badly hurt jet trails smoke.
        let smoke = ParticleOptions::simple(puffs.column);
        for (_, now) in jets.iter().filter(|(_, now)| now.damage > 50.0) {
            let pose = hitbox::Pose { at: now.at, yaw: now.yaw, pitch: now.pitch, roll: now.roll };
            let _ = host.add_particle(&smoke, pose.world([0.6, 2.1, -4.0]), [0.0, 0.03, 0.0]);
        }
        // Vapour off the wingtips in hard turns and near the speed of sound.
        let vapour = ParticleOptions::simple(puffs.vapour);
        for (last, now) in jets {
            let pull = rules::wrap(now.yaw - last.yaw).abs().max((now.pitch - last.pitch).abs());
            let near_sound = (now.speed as f64 - SOUND).abs() < 1.6;
            if now.gear || now.speed < 1.2 || !(pull > 2.4 || near_sound) {
                continue;
            }
            let stand = |p: &Panel| hitbox::Pose { at: p.at, yaw: p.yaw, pitch: p.pitch, roll: p.roll };
            for tip in [[5.7, 1.62, -2.1], [-5.7, 1.62, -2.1]] {
                let (a, b) = (stand(&last).world(tip), stand(&now).world(tip));
                for step in 0..4 {
                    let t = f64::from(step) / 4.0;
                    let at = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
                    let _ = host.add_particle(&vapour, at, [0.0; 3]);
                }
            }
        }
    }
}

impl Mod {
    /// The smoke behind missiles and jets, and flares as they fall.
    fn trail(&self, host: &mut dyn ClientHost, puffs: &Puffs, shots: Vec<(u32, [f64; 3])>, jets: &[(Panel, Panel)]) {
        let white = ParticleOptions::simple(puffs.vapour);
        let glow = ParticleOptions::simple(puffs.spark);
        let flame = ParticleOptions::simple(puffs.flame);
        let mut puff = Vec::new();
        {
            let mut c = lock(&self.client);
            let mut trails = HashMap::new();
            for (id, at) in shots {
                let was = c.trails.get(&id).copied().unwrap_or(at);
                for i in 0..6 {
                    let t = f64::from(i) / 6.0;
                    puff.push((white.clone(), std::array::from_fn(|k| was[k] + (at[k] - was[k]) * t), [0.0, 0.01, 0.0]));
                }
                trails.insert(id, at);
            }
            c.trails = trails;
            for (last, now) in jets {
                let stand = |p: &Panel| hitbox::Pose { at: p.at, yaw: p.yaw, pitch: p.pitch, roll: p.roll };
                if now.flared != last.flared {
                    for i in 0..10 {
                        // Out to both sides and down, left behind by the jet.
                        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                        let out = f64::from(i / 2 + 1) * 0.07;
                        let pose = stand(now);
                        let (from, to) = (pose.world([side, 1.0, -4.0]), pose.world([side * (1.0 + out), 0.75 + out * 0.3, -4.0]));
                        let go = std::array::from_fn(|k| to[k] - from[k] + (now.at[k] - last.at[k]) * 0.55);
                        if c.flares.len() < 80 {
                            c.flares.push((from, go, i));
                        }
                    }
                }
                if now.smoke > 0 && !now.gear {
                    let tint = ui::SMOKES[usize::from(now.smoke).min(ui::SMOKES.len() - 1)].1;
                    let rgb = [16, 8, 0].map(|s| (tint >> s & 255) as f32 / 255.0);
                    let dust = ParticleOptions::dust(puffs.dust, rgb, 4.0);
                    let (a, b) = (stand(last).world([0.0, 1.7, -5.8]), stand(now).world([0.0, 1.7, -5.8]));
                    let long = (0..3).map(|k| (b[k] - a[k]).powi(2)).sum::<f64>().sqrt();
                    let n = ((long / 0.7).ceil() as u32).clamp(1, 24);
                    for i in 0..n {
                        let t = f64::from(i) / f64::from(n);
                        puff.push((dust.clone(), std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t), [0.0; 3]));
                    }
                }
            }
            for (at, go, age) in &mut c.flares {
                *at = std::array::from_fn(|k| at[k] + go[k]);
                *go = [go[0] * 0.92, go[1] * 0.96 - 0.035, go[2] * 0.92];
                *age += 1;
                puff.push((glow.clone(), *at, [0.0; 3]));
                puff.push((flame.clone(), *at, [0.0; 3]));
                if *age % 2 == 0 {
                    puff.push((white.clone(), *at, [0.0, 0.02, 0.0]));
                }
            }
            c.flares.retain(|f| f.2 < 60);
        }
        for (what, at, go) in puff {
            let _ = host.add_particle(&what, at, go);
        }
    }

    /// The phone's own pictures give way to the jet's while it is flown, and come back at once
    /// for any screen. A HUD the player hid is left alone.
    fn dress(&self, host: &mut dyn ClientHost) {
        let playing = host.playing();
        let (want, read) = {
            let c = lock(&self.client);
            (cfg!(target_os = "android") && c.riding.is_some() && playing, c.riding.is_some() && c.layout.is_none())
        };
        if read {
            // The game's own file, beside its options: only read, and only here.
            let text = cfg!(target_os = "android").then(|| std::fs::read_to_string("sunrise-touch.json").ok()).flatten();
            lock(&self.client).layout = Some(ui::Layout::read(text.as_deref()));
        }
        let hidden = lock(&self.client).hidden;
        if want && !hidden && host.hud_mode() == HudMode::AllVisible {
            host.set_hud_mode(HudMode::NoHud);
            lock(&self.client).hidden = true;
        } else if !want && hidden {
            if host.hud_mode() == HudMode::NoHud {
                host.set_hud_mode(HudMode::AllVisible);
            }
            lock(&self.client).hidden = false;
        }
        if !playing {
            // The layout may be changed meanwhile.
            lock(&self.client).layout = None;
        }
    }

    /// Keeps every jet's loops going with it, and plays what the server says the pilot hears.
    fn sing(&self, host: &dyn ClientHost) {
        let ear = host.local_player().and_then(|p| p.entity().position(host));
        for cue in std::mem::take(&mut *lock(&self.cues)) {
            if let Some(name) = voice::CUES.get(usize::from(cue.which)) {
                let mut sound = SoundPlay::ui(&format!("{MOD}:{name}")).with_volume(cue.volume.clamp(0.0, 1.0)).with_pitch(cue.pitch);
                sound.source = SoundSource::Neutral;
                let _ = host.play_local_sound(&sound, 0);
            }
        }
        let mut guard = lock(&self.client);
        let c = &mut *guard;
        let ticks = c.ticks;
        c.heard.retain(|_, at| ticks.wrapping_sub(*at) < 200);
        let mut voices = std::mem::take(&mut c.voices);
        for (id, _) in &c.heard {
            voices.entry(*id).or_default();
        }
        voices.retain(|id, v| {
            let own = c.riding == Some(*id);
            if v.own != own || v.loops.is_empty() {
                v.loops.iter().filter_map(|l| l.1).for_each(|s| { let _ = s.fade(host, 0.0, 4); });
                let n = if own { voice::OWN.len() } else { voice::FAR.len() };
                *v = Voice { own, loops: vec![Default::default(); n] };
            }
            let here = c.heard.get(id).is_some_and(|at| ticks.wrapping_sub(*at) < FALLS_SILENT);
            let (last, now) = c.panels.get(id).copied().unwrap_or_default();
            let go: [f64; 3] = std::array::from_fn(|i| now.at[i] - last.at[i]);
            let closing = ear.map_or(0.0, |e| {
                let to: [f64; 3] = std::array::from_fn(|i| e[i] - now.at[i]);
                let far = to.iter().map(|v| v * v).sum::<f64>().sqrt().max(1.0);
                (0..3).map(|i| to[i] * go[i]).sum::<f64>() / far
            });
            let pull = match c.own {
                Some(o) if own => o.feel.rate[0].abs(),
                _ => 0.0,
            };
            let heard = if here {
                let (throttle, burner, speed) = (now.throttle, now.burner, now.speed);
                voice::Heard { throttle, burner, speed, pull, firing: now.firing, shift: voice::doppler(closing) }
            } else {
                voice::Heard { shift: 1.0, ..Default::default() }
            };
            let want: Vec<[f32; 2]> = if own { voice::own(heard).to_vec() } else { voice::far(heard).to_vec() };
            let names: &[&str] = if own { &voice::OWN } else { &voice::FAR };
            let mut any = here;
            for (((level, sound), want), name) in v.loops.iter_mut().zip(want).zip(names) {
                level.follow(want, name.ends_with("gun"));
                if level.volume <= 0.0 {
                    if let Some(s) = sound.take() {
                        let _ = s.stop(host);
                    }
                    continue;
                }
                any = true;
                if sound.is_none_or(|s| s.state(host).is_none_or(|s| s == SoundState::Stopped)) {
                    let id = format!("{MOD}:{name}");
                    let mut play = if own { SoundPlay::ui(&id) } else { SoundPlay::at(&id, SoundSource::Neutral, now.at) };
                    play.source = SoundSource::Neutral;
                    *sound = host.play_local_sound(&play.with_volume(level.volume).with_pitch(level.pitch).looping(0), 0);
                } else if let Some(s) = *sound {
                    let _ = s.fade(host, level.volume, 1);
                    let _ = s.set_pitch(host, level.pitch);
                    if !own {
                        let _ = s.move_to(host, now.at);
                    }
                }
            }
            any
        });
        c.voices = voices;
    }

    /// What the scope shows: whoever this client knows of.
    fn listen(&self, host: &dyn ClientHost) {
        let jet = {
            let c = lock(&self.client);
            if c.riding.is_none() || c.ticks % 4 != 0 {
                return;
            }
            c.riding
        };
        let Some(me) = host.local_player().map(|p| p.entity()) else { return };
        let (Some(level), Some(at)) = (me.level(host), me.position(host)) else { return };
        let mut found = Vec::new();
        let _ = level.visit_entities_in(host, at.map(|v| v - SCOPE), at.map(|v| v + SCOPE), &mut |e| {
            if e != me && Some(e.id()) != jet && let Some(p) = e.position(host) {
                let what = match e.kind(host).and_then(|k| k.id(host)).as_deref() {
                    Some(JET) => Some(ui::Contact::Jet),
                    Some(MISSILE) => Some(ui::Contact::Missile),
                    Some("minecraft:player") => Some(ui::Contact::Person),
                    _ => hostile(host, e).then_some(ui::Contact::Hostile),
                };
                found.extend(what.map(|w| (p, w)));
            }
            if found.len() < 40 { ControlFlow::Continue(()) } else { ControlFlow::Break(()) }
        });
        lock(&self.client).contacts = found;
    }

    /// What a tap on the flight menu does.
    fn pick(&self, host: &mut dyn ClientHost, pick: ui::Pick) {
        {
            let mut c = lock(&self.client);
            match pick {
                ui::Pick::View(v) => c.set_view(v),
                ui::Pick::Mode(m) => {
                    c.mode = m;
                    c.announce = 40;
                }
                ui::Pick::Smoke(s) => c.smoke = s,
                ui::Pick::Bag => c.bag = true,
                ui::Pick::Close => {}
            }
        }
        match pick {
            ui::Pick::Close => host.mod_screen_close(MOD),
            ui::Pick::Bag => {
                host.mod_screen_close(MOD);
                let _ = host.open_inventory();
                lock(&self.client).bag = false;
            }
            _ => {}
        }
    }

    /// The jet's buttons, the scope and what the seeker is on.
    fn glass(&self, host: &dyn ClientHost, draw: &mut dyn DrawContext) {
        let c = lock(&self.client);
        let Some(jet) = c.riding else { return };
        let Some((_, now)) = c.panels.get(&jet).copied() else { return };
        let [w, h] = draw.size();
        let (mut out, mut words) = (Vec::new(), Vec::new());
        let time = c.ticks as f32;

        // The view and the layout are of the whole screen, and this is drawn within its margins.
        let scale = host.gui_scale().unwrap_or(1).max(1) as f32;
        let full = host.window_size().map_or([w, h], |s| s.map(|v| v as f32 / scale));
        let margin = [((full[0] - w) / 2.0).max(0.0), ((full[1] - h) / 2.0).max(0.0)];

        // Where the nose points and what the seeker is on, in the world.
        let on = |at: [f64; 3]| {
            let [x, y, _] = host.project(at)?;
            (x.abs() < 1.0 && y.abs() < 1.0).then_some([(x + 1.0) / 2.0 * full[0] - margin[0], (1.0 - y) / 2.0 * full[1] - margin[1]])
        };
        if !now.gear {
            let ahead = c.attitude(jet, 1.0).unwrap_or_else(|| now.turn()).apply([0.0, 0.0, 1.0]);
            if let Some(p) = on(std::array::from_fn(|i| now.at[i] + ahead[i] * 160.0 + if i == 1 { 1.75 } else { 0.0 })) {
                ui::nose(&mut out, p, 7.0);
            }
        }
        if now.lock > 0.0 && let Some(p) = on(now.target) {
            ui::target(&mut out, p, 8.0, now.lock, time);
            let far = (0..3).map(|i| (now.target[i] - now.at[i]).powi(2)).sum::<f64>().sqrt();
            let text = if now.lock >= 1.0 { format!("LOCK {far:.0}") } else { format!("{far:.0}") };
            words.push((text, [p[0], p[1] + 14.0], 0.7, if now.lock >= 1.0 { 0xFFFF5A4A } else { 0xFF66FF88 }));
        }

        // The scope: up is where the jet goes.
        let (s, k) = f64::from(now.yaw).to_radians().sin_cos();
        let spots: Vec<_> = c
            .contacts
            .iter()
            .map(|(p, what)| {
                let (x, z) = ((p[0] - now.at[0]) / SCOPE, (p[2] - now.at[2]) / SCOPE);
                ([(-x * k - z * s) as f32, (-x * s + z * k) as f32], *what)
            })
            .collect();
        ui::scope(&mut out, [36.0, 36.0], 28.0, time / 60.0, &spots);

        if c.hidden && let Some(layout) = &c.layout {
            let shift = |b: &mut ui::Button| (0..2).for_each(|i| b.at[i] -= margin[i]);
            let grown = |n: usize| ((c.aboard as f32 - 4.0 - n as f32 * 1.5) / 6.0).clamp(0.0, 1.0);
            let (stick, buttons) = layout.buttons(full);
            if let Some(mut b) = stick {
                shift(&mut b);
                ui::throttle(&mut out, &b, c.vector, now.throttle, now.burner, grown(0));
            }
            for (n, mut b) in buttons.into_iter().enumerate() {
                shift(&mut b);
                let mut count = None;
                match &mut b.icon {
                    ui::Icon::Speed(m) => *m = c.mode,
                    ui::Icon::View(v) => *v = c.view as u8,
                    ui::Icon::Missile => count = Some(now.missiles),
                    ui::Icon::Flares => count = Some(now.salvos),
                    _ => {}
                }
                let held = match b.key {
                    ui::Key::Jump => c.keys.jump,
                    ui::Key::Sneak => c.keys.sneak,
                    ui::Key::Sprint => c.keys.sprint,
                    ui::Key::Attack => c.held_keys[0],
                    ui::Key::Use => c.held_keys[1],
                    ui::Key::None => false,
                };
                let grown = grown(n + 1);
                ui::button(&mut out, &b, held, count != Some(0), grown);
                if grown < 1.0 {
                    continue;
                }
                let half = b.half[0].min(b.half[1]);
                let name = if b.icon == ui::Icon::Key { b.text.as_str() } else { b.icon.label() };
                if half > 13.0 && !name.is_empty() {
                    let y = if b.icon == ui::Icon::Key { b.at[1] - 3.0 } else { b.at[1] + half * 0.60 };
                    words.push((name.to_owned(), [b.at[0], y], (half / 46.0).clamp(0.4, 0.75), 0xFFE9FFF0));
                }
                if let Some(n) = count {
                    words.push((format!("{n}"), [b.at[0] + half * 0.72, b.at[1] - half * 0.98], 0.8, 0xFFFFE060));
                }
            }
        }

        // The views, while they change.
        if c.view_named > 0 {
            for (i, r) in ui::strip(w, h, VIEWS.len()).into_iter().enumerate() {
                let on = i == c.view;
                ui::plate(&mut out, r, if on { 0xD01F_4030 } else { 0xA010_1A16 }, if on { 0xFF66_FF88 } else { 0xFF4A_5A52 });
                ui::icon(&mut out, ui::Icon::View(i as u8), [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0], r[3] * 0.42, 1.0);
                if on {
                    words.push((format!("{} VIEW", VIEWS[i].name), [w / 2.0, r[1] + r[3] + 4.0], 1.0, 0xFFFFE060));
                }
            }
        }
        // Aboard: which jet, and what a phone without the buttons for it does instead.
        if (6..70).contains(&c.aboard) {
            words.push((AIRCRAFT.into(), [w / 2.0, h * 0.30], 2.0, 0xFF66FF88));
        }
        if c.hidden && c.aboard < 160 && c.layout.as_ref().is_some_and(|l| !l.aims()) {
            words.push(("TAP THE SKY: FLARES   HOLD: MISSILE".into(), [w / 2.0, h * 0.30 + 24.0], 1.0, 0xFFE9FFF0));
        }
        drop(c);
        for (q, color) in out {
            draw.quad(q, color);
        }
        for (text, [x, y], size, color) in words {
            let x = x - draw.text_width(&text) * size / 2.0;
            draw.text_scaled(&text, [x, y], size, color, true);
        }
    }
}

/// How far the scope reaches.
const SCOPE: f64 = 160.0;

/// Whether the seeker and the scope take it for an enemy.
fn hostile(host: &dyn Host, e: EntityRef) -> bool {
    e.kind(host).is_some_and(|k| {
        k.category(host) == Some(MobCategory::Monster) || k.id(host).as_deref() == Some("minecraft:ender_dragon")
    })
}

/// Whether going from one speed to the other breaks the sound barrier.
fn passes_sound(last: f32, now: f32) -> bool {
    f64::from(last) < SOUND && f64::from(now) >= SOUND
}

fn board(host: &mut dyn ServerHost, jet: EntityRef, player: EntityRef) -> InteractionResult {
    if player.vehicle(host).is_some() || pilot_of(host, jet).is_some() {
        return InteractionResult::Consume;
    }
    match player.start_riding(host, jet, false) {
        Ok(()) => InteractionResult::SuccessServer,
        Err(_) => InteractionResult::Fail,
    }
}

/// An empty jet back into its item.
fn pack(host: &mut dyn ServerHost, jet: EntityRef, player: PlayerRef) {
    if jet.discard(host)
        && player.is_creative(host) != Some(true)
        && let Ok(id) = Identifier::parse(ITEM)
        && let Some(item) = host.item_key(&id)
        && let Some(stack) = ItemStack::new(item, 1)
    {
        let _ = player.give_stack(host, stack);
    }
}

/// Where the pilot sits in a jet that is `at` and points so.
fn seat(at: [f64; 3], yaw: f32, pitch: f32) -> [f64; 3] {
    let ahead = rules::forward(yaw, pitch);
    std::array::from_fn(|i| at[i] + ahead[i] * SEAT[1] + if i == 1 { SEAT[0] } else { 0.0 })
}

fn is_jet(host: &dyn Host, entity: EntityRef) -> bool {
    entity.kind(host).and_then(|k| k.id(host)).is_some_and(|k| &*k == JET)
}

fn pilot_of(host: &dyn Host, jet: EntityRef) -> Option<EntityRef> {
    let mut first = None;
    let _ = jet.visit_passengers(host, &mut |p| {
        first = Some(p);
        ControlFlow::Break(())
    });
    first
}

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    fn items(&self, _: &RegistrationContext, event: &mut ItemsEvent<'_>) {
        let mut jet = Item::new(ITEM, "minecraft:stick");
        jet.max_stack_size = Some(1);
        event.register(jet).expect("the jet's item");
    }

    /// The jet is with the tools in the creative inventory.
    fn build_creative_mode_tab_contents(&self, host: HostSide<'_>, event: &mut BuildCreativeModeTabContentsEvent<'_>) {
        if event.tab != "minecraft:tools_and_utilities" {
            return;
        }
        let host: &dyn Host = match &host {
            HostSide::Server(h) => &**h,
            HostSide::Client(h) => &**h,
        };
        if let Some(item) = Identifier::parse(ITEM).ok().and_then(|id| host.item_key(&id)) {
            let _ = event.output.insert(
                CreativeTabPlacement::Last,
                ItemStack::of(item),
                CreativeTabVisibility::Both,
            );
        }
    }

    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.declare_general_entity(
            "fighter",
            GeneralEntityCategory::Misc,
            2.6,
            2.4,
            Some([0.0, SEAT[0], SEAT[1]]),
            GeneralSavePolicy::Save,
            true,
            true,
            true,
            None,
            16,
            1,
            1,
            &[],
        )
        .expect("the jet's entity type");
        r.declare_general_entity(
            "fireball",
            GeneralEntityCategory::Misc,
            // As big as it looks, so that it is not taken for out of sight.
            16.0,
            16.0,
            None,
            GeneralSavePolicy::NoSave,
            false,
            false,
            true,
            None,
            16,
            20,
            1,
            &[],
        )
        .expect("the fireball's entity type");
        r.entity_part(FIREBALL, FireballPart::default());
        r.declare_general_entity(
            "missile",
            GeneralEntityCategory::Misc,
            0.6,
            0.6,
            None,
            GeneralSavePolicy::NoSave,
            false,
            false,
            true,
            None,
            16,
            1,
            1,
            &[],
        )
        .expect("the missile's entity type");
        r.entity_part(MISSILE, MissilePart { server: self.server.clone(), blast: self.blast.clone() });
        let tracer = r.particle_key("minecraft:crit");
        let hit = r.particle_key("minecraft:poof");
        r.entity_part(
            JET,
            JetPart {
                server: self.server.clone(),
                client: self.client.clone(),
                panel: self.panel.clone(),
                blast: self.blast.clone(),
                cue: self.cue.clone(),
                chute: self.chute.clone(),
                tracer,
                hit,
                radar: OnceLock::new(),
            },
        );

        let _ = self.puffs.set(Puffs {
            blast: r.particle_key("minecraft:explosion_emitter"),
            burst: r.particle_key("minecraft:explosion"),
            flame: r.particle_key("minecraft:flame"),
            ember: r.particle_key("minecraft:lava"),
            smoke: r.particle_key("minecraft:large_smoke"),
            column: r.particle_key("minecraft:campfire_signal_smoke"),
            vapour: r.particle_key("minecraft:cloud"),
            dust: r.particle_key("minecraft:dust"),
            spark: r.particle_key("minecraft:firework"),
        });

        let mut payloads = r.payload_handlers();
        let mut v1 = payloads.registrar("1");
        let server = self.server.clone();
        let up = v1.play_to_server_typed::<Stick>(
            PayloadId("mobile_fighters:stick".into()),
            move |stick, ctx| {
                if let Ok(player) = ctx.player() {
                    let mut s = lock(&server);
                    let last = s.sticks.get(&player.entity().id()).map(|l| l.0);
                    s.sticks.insert(player.entity().id(), (stick.after(last), 0));
                }
                Ok(())
            },
        );
        let server = self.server.clone();
        let touch = v1.play_to_server_typed::<Touch>(
            PayloadId("mobile_fighters:touch".into()),
            move |touch, ctx| {
                if let Ok(player) = ctx.player() {
                    let mut s = lock(&server);
                    if s.touches.len() < 64 {
                        s.touches.push((player.entity(), touch));
                    }
                }
                Ok(())
            },
        );
        let _ = self.touch.set(touch);
        let client = self.client.clone();
        let down = v1.play_to_client_typed::<Panel>(
            PayloadId("mobile_fighters:panel".into()),
            move |panel, _| {
                let mut c = lock(&client);
                c.hear(panel);
                Ok(())
            },
        );
        let client = self.client.clone();
        let blast = v1.play_to_client_typed::<Blast>(
            PayloadId("mobile_fighters:blast".into()),
            move |blast, _| {
                let mut c = lock(&client);
                c.boom(blast);
                Ok(())
            },
        );
        let _ = self.blast.set(blast);
        let client = self.client.clone();
        let chute = v1.play_to_client_typed::<Chute>(
            PayloadId("mobile_fighters:chute".into()),
            move |chute, _| {
                let mut c = lock(&client);
                if chute.open {
                    c.chutes.entry(chute.who).or_insert(0);
                } else {
                    c.chutes.remove(&chute.who);
                }
                Ok(())
            },
        );
        let _ = self.chute.set(chute);
        let cues = self.cues.clone();
        let cue = v1.play_to_client_typed::<Cue>(
            PayloadId("mobile_fighters:cue".into()),
            move |cue, _| {
                let mut c = lock(&cues);
                if c.len() < 32 {
                    c.push(cue);
                }
                Ok(())
            },
        );
        let _ = self.cue.set(cue);
        let _ = self.stick.set(up);
        let _ = self.panel.set(down);
    }

    fn register_entity_renderers(
        &self,
        _: &RegistrationContext,
        event: &mut RegisterEntityRenderersEvent<'_>,
    ) {
        event.renderers.register(
            JET.into(),
            Arc::new(JetRenderer {
                quads: model::jet(),
                client: self.client.clone(),
            }),
        );
        event.renderers.register(FIREBALL.into(), Arc::new(FireballRenderer));
        event.renderers.register(MISSILE.into(), Arc::new(MissileRenderer));
    }

    /// The jet's item parks a jet on the ground it is used on.
    fn right_click_block(&self, host: HostSide, event: &mut RightClickBlockEvent<'_>) -> Flow {
        let click = event.click;
        let Some(stack) = click.stack else {
            return Flow::Continue;
        };
        let known: &dyn Host = match &host {
            HostSide::Server(h) => &**h,
            HostSide::Client(h) => &**h,
        };
        if click.hit.face != [0, 1, 0] || !is_jet_item(known, stack) {
            return Flow::Continue;
        }
        *event.cancellation_result = match host {
            HostSide::Server(host) => {
                let parked = host
                    .player(click.player)
                    .and_then(|p| park(host, p, click.pos, click.hand, stack));
                if parked.is_some() {
                    InteractionResult::SuccessServer
                } else {
                    InteractionResult::Fail
                }
            }
            HostSide::Client(_) => InteractionResult::Success,
        };
        Flow::Cancel
    }

    /// Climbing in: right-click, or a tap on a phone.
    fn entity_interact(
        &self,
        host: HostSide,
        event: &mut EntityInteractEvent<'_>,
    ) -> Option<InteractionResult> {
        if event.kind != JET || event.hand != Hand::Main {
            return None;
        }
        let HostSide::Server(host) = host else {
            return Some(InteractionResult::Success);
        };
        let player = host.players().acting_player()?.entity();
        let jet = EntityRef::new(player.epoch(), event.entity as u32);
        Some(board(host, jet, player))
    }

    /// The crosshair, or the finger, finds the jet by its drawn shape: a wingtip is the jet, and
    /// the air beside the nose is not.
    fn client_pick(&self, host: &mut dyn ClientHost, event: &mut ClientPickEvent<'_>) {
        let host: &dyn ClientHost = host;
        let Some(me) = host.local_player().map(|p| p.entity()) else { return };
        if me.vehicle(host).is_some() || lock(&self.client).riding.is_some() {
            return;
        }
        let Some(level) = me.level(host) else { return };
        let from = event.origin;
        let mut jets = Vec::new();
        let _ = level.visit_entities_in(host, from.map(|v| v - 14.0), from.map(|v| v + 14.0), &mut |e| {
            if is_jet(host, e) {
                jets.push(e);
            }
            ControlFlow::Continue(())
        });
        if jets.is_empty() {
            return;
        }
        let point = match &*event.result {
            Some(CrosshairTarget::Block { hit, .. }) => Some(hit.point),
            Some(CrosshairTarget::Entity { entity, .. }) if jets.contains(entity) => None,
            Some(CrosshairTarget::Entity { point, .. }) => Some(*point),
            _ => None,
        };
        let far = |to: [f64; 3]| (0..3).map(|i| (to[i] - from[i]).powi(2)).sum::<f64>().sqrt();
        // Along the ray that was picked with, a finger's too, or else the way they look.
        let (aim, reach) = match point.map(|p| (p, far(p))) {
            Some((p, d)) if d > 0.05 => (std::array::from_fn(|i| (p[i] - from[i]) / d), d.min(REACH)),
            _ => match me.rotation(host) {
                Some([yaw, pitch]) => (rules::forward(yaw, pitch), REACH),
                None => return,
            },
        };
        let to: [f64; 3] = std::array::from_fn(|i| from[i] + aim[i] * reach);
        let hit = jets
            .into_iter()
            .filter_map(|j| pose(host, j, 0.0)?.ray(from, to, 0.05).map(|t| (t, j)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((t, entity)) = hit {
            let point = std::array::from_fn(|i| from[i] + aim[i] * reach * t);
            *event.result = Some(CrosshairTarget::Entity { entity, point });
        } else if matches!(&*event.result, Some(CrosshairTarget::Entity { entity, .. }) if is_jet(host, *entity)) {
            *event.result = event.block_candidate.clone();
        }
    }

    /// Using or striking the jet anywhere on its shape. The game itself would only allow it near
    /// the middle, so it goes by this mod's own message.
    fn interaction_key_mapping_triggered(
        &self,
        host: &mut dyn ClientHost,
        event: &mut InteractionKeyMappingTriggeredEvent,
    ) -> Flow {
        let strike = event.key == InteractionKey::Attack;
        {
            // Nothing is dug or used from the cockpit: Attack is a missile, and Use is flares.
            let mut c = lock(&self.client);
            if c.riding.is_some() {
                let which = match event.key {
                    InteractionKey::Attack => 0,
                    InteractionKey::Use => 1,
                    _ => return Flow::Continue,
                };
                if event.attempt == InteractionAttempt::Press && !c.held_keys[which] {
                    c.pressed[which] = true;
                    c.held_keys[which] = true;
                }
                return Flow::Cancel;
            }
        }
        if !strike && event.key != InteractionKey::Use {
            return Flow::Continue;
        }
        let Some(CrosshairTarget::Entity { entity, .. }) = host.crosshair_target() else {
            return Flow::Continue;
        };
        if !is_jet(host, entity) {
            return Flow::Continue;
        }
        if event.attempt == InteractionAttempt::Press
            && (strike || event.hand == Hand::Main)
            && let Some(channel) = self.touch.get()
        {
            let _ = channel.send(host, &Touch { jet: entity.id(), strike });
        }
        Flow::Cancel
    }

    fn movement_input_update(
        &self,
        _: &dyn ClientHost,
        event: &mut MovementInputUpdateEvent<'_>,
    ) {
        let mut c = lock(&self.client);
        c.keys = event.input.key_presses;
        c.vector = event.input.move_vector;
    }

    fn level_tick_post(&self, side: HostSide, event: &mut LevelTickPostEvent) {
        if let HostSide::Server(host) = side {
            self.hang(host, event.level);
            let booms: Vec<_> = lock(&self.server).booms.extract_if(.., |b| b.0 == event.level).collect();
            for (level, at, power) in booms {
                let _ = level.explode(host, None, at, power, false, ExplosionInteraction::Block, ExplosionSettings::default());
            }
        }
    }

    /// The finger is read and the jet turned at every frame, just before it is drawn.
    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        if lock(&self.client).riding.is_none() {
            return;
        }
        let Some(look) = host.local_player().and_then(|p| p.entity().rotation(host)) else { return };
        lock(&self.client).frame(look, event.elapsed.as_secs_f32() * 20.0, event.world_partial_tick);
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        self.show(host);
        let player = host.local_player().map(|p| p.entity());
        let jet = player
            .and_then(|p| p.vehicle(host))
            .filter(|v| is_jet(host, *v));
        let toggles = host.input_options().toggle_sprint;
        let down = ["key.attack", "key.use"]
            .map(|k| host.vanilla_key_mapping(k).ok().and_then(|m| m.is_down(host).ok()).unwrap_or(false));
        let (boarded, left, keys, vector, mode, hidden, [launch, flare], smoke) = {
            let mut c = lock(&self.client);
            let was = c.riding;
            c.riding = c.settle(jet.map(|j| j.id()), |id| host.entity(id).is_some());
            c.announce = c.announce.saturating_sub(1);
            if was.is_none() && c.riding.is_some() {
                // Sprint held while climbing in is not a press.
                c.sprint = c.keys.sprint;
                c.announce = 60;
            } else if c.riding.is_some() {
                c.sprint_key(toggles);
            }
            if player.is_none() {
                c.panels.clear();
                c.drawn.clear();
                c.wheels.clear();
                c.blasts.clear();
                c.chutes.clear();
                c.flares.clear();
                c.trails.clear();
                (c.mine, c.riding, c.bridged) = (None, None, false);
                c.heard.clear();
            }
            if was != c.riding {
                (c.own, c.camera, c.ahead, c.runway, c.dragged) = (None, None, 0.0, 0.0, [0.0; 2]);
            }
            c.glide();
            c.follow();
            if c.riding.is_none() {
                c.contacts.clear();
            }
            c.aboard = if c.riding.is_some() { c.aboard.saturating_add(1) } else { 0 };
            // What was held on climbing in is let go first.
            let pressed = if c.aboard > 1 { c.press(down) } else { c.held_keys = down; [false; 2] };
            c.pressed = [false; 2];
            let hidden = c.riding.filter(|_| c.bridged).and_then(|j| c.panels.get(&j)).map(|p| p.1);
            (
                was.is_none() && c.riding.is_some(),
                was.is_some() && c.riding.is_none(),
                c.keys,
                c.vector,
                c.mode,
                hidden,
                pressed,
                c.smoke,
            )
        };
        self.dress(host);
        self.listen(host);
        self.sing(host);
        // The whole jet in view on boarding; the camera key still changes it.
        if boarded {
            lock(&self.client).looked = Some(host.camera_type());
            host.set_camera_type(CameraType::ThirdPersonBack);
        } else if left {
            // As it was before, but not over the view of a parachute that is already open.
            let (hanging, looked) = {
                let c = lock(&self.client);
                (c.hanging, c.looked.unwrap_or(CameraType::FirstPerson))
            };
            if !hanging {
                host.set_camera_type(looked);
            }
            host.mod_screen_close(MOD);
        }
        let (Some(player), Some(channel)) = (player, self.stick.get()) else {
            return;
        };
        // The pilot's view is held to the jet's heading. What moved it since is a drag, and flies.
        let look = player.rotation(host).unwrap_or_default();
        let (drag, flown) = {
            let mut c = lock(&self.client);
            c.catch_up(look);
            c.held = None;
            (std::mem::take(&mut c.dragged), c.own.map(|o| o.turn.angles(o.yaw)))
        };
        if left {
            let _ = host.set_local_rotation(look[0], 0.0);
        }
        if jet.is_none() && hidden.is_none() {
            return;
        }
        if let Some(p) = hidden {
            let seat = seat(p.at, p.yaw, p.pitch);
            let _ = player.set_pos(host, [seat[0], seat[1] - FEET, seat[2]]);
            let _ = player.set_delta_movement(host, [0.0; 3]);
        }
        {
            let mut c = lock(&self.client);
            let heading = flown.map(|f| f[0]).or_else(|| c.riding.and_then(|j| c.panels.get(&j)).map(|p| p.1.yaw)).unwrap_or(look[0]);
            let held = if host.set_local_rotation(heading, 0.0).is_ok() { [heading, 0.0] } else { look };
            c.held = Some(held);
        }
        let [side, throttle] = rules::shape(vector);
        let _ = channel.send(
            host,
            &Stick {
                throttle,
                side,
                mode,
                fire: keys.jump,
                leave: hidden.is_some() && keys.sneak,
                drag,
                launch,
                flare,
                smoke,
                fresh: boarded,
                flown: flown.is_some(),
                facing: flown.unwrap_or_default(),
            },
        );
    }

    fn camera_distance(&self, _: &dyn ClientHost, event: &mut CameraDistanceEvent<'_>) {
        let c = lock(&self.client);
        if c.riding.is_some() {
            event.distance = VIEWS[c.view].back;
        }
    }

    /// In the jet the camera button goes through this mod's views, none of them the cockpit.
    fn camera_type_cycle(&self, _: &mut dyn ClientHost, event: &mut CameraTypeCycleEvent) {
        let mut c = lock(&self.client);
        if c.riding.is_some() {
            c.next_view();
            *event.next = CameraType::ThirdPersonBack;
        }
    }

    /// A crash lights up the land around it, and its fire goes on glowing.
    fn visuals(&self, host: &dyn ClientHost, event: &mut VisualsEvent<'_>) {
        let Some(me) = host.local_player().and_then(|p| p.entity().position(host)) else { return };
        // The game takes eight at most: the brightest fire near enough gets them.
        let brightest = lock(&self.client)
            .blasts
            .iter()
            .map(|&(b, age)| {
                let (rgb, strength) = effects::glow(b.jet, age as f32);
                let far = (0..3).map(|i| (b.at[i] - me[i]).powi(2)).sum::<f64>().sqrt();
                (b, rgb, strength * b.size.min(1.0), effects::reaches(far))
            })
            .max_by(|a, b| (a.2 * (a.3 + 0.01)).total_cmp(&(b.2 * (b.3 + 0.01))));
        let Some((b, rgb, strength, _)) = brightest else { return };
        if strength < 0.02 {
            return;
        }
        for (place, share) in effects::LIGHTS {
            let at: [f64; 3] = std::array::from_fn(|i| b.at[i] + place[i]);
            let far = (0..3).map(|i| (at[i] - me[i]).powi(2)).sum::<f64>().sqrt();
            let shines = strength * share * effects::reaches(far);
            if shines > 0.004 {
                event.lights.push(ColoredLight::new(at, rgb, 16.0, shines));
            }
        }
    }

    /// Crouching near a jet shows its hitboxes.
    fn submit_custom_geometry(&self, host: &dyn ClientHost, event: &mut SubmitCustomGeometryEvent<'_>) {
        {
            let c = lock(&self.client);
            if !c.keys.sneak || c.riding.is_some() {
                return;
            }
        }
        let Some(me) = host.local_player().map(|p| p.entity()) else { return };
        let (Some(level), Some(at)) = (me.level(host), me.position(host)) else { return };
        let mut jets = Vec::new();
        let _ = level.visit_entities_in(host, at.map(|v| v - 16.0), at.map(|v| v + 16.0), &mut |e| {
            if is_jet(host, e) {
                jets.push(e);
            }
            ControlFlow::Continue(())
        });
        for jet in jets.into_iter().take(4) {
            let roll = lock(&self.client).panels.get(&jet.id()).map_or(0.0, |p| p.1.roll);
            let Some(pose) = pose(host, jet, roll) else { continue };
            let lines: Vec<_> = pose
                .edges()
                .into_iter()
                .map(|[a, b]| WorldLine::new(a, b, 0xFF_FFFF_FF, 2.0, WorldDepth::Tested))
                .collect();
            let _ = event.draw.lines(&lines);
        }
    }

    /// The view turns with the jet, all the way over: from the cockpit at once, from outside a
    /// little late, so that the jet is seen to move.
    fn compute_camera_angles(&self, host: &dyn ClientHost, event: &mut ComputeCameraAnglesEvent) {
        let inside = host.camera_type() == CameraType::FirstPerson;
        let c = lock(&self.client);
        let part = event.partial;
        let turn = match c.camera {
            Some((last, now)) if !inside => Some(last.toward(now, part.into())),
            _ => c.riding.and_then(|jet| c.attitude(jet, part)),
        };
        if let Some(turn) = turn.filter(|_| c.riding.is_some()) {
            [event.yaw, event.pitch, event.roll] = turn.angles(event.yaw);
        }
        if c.shake > 0.01 {
            let t = (c.ticks % 10_000) as f32 + part;
            event.roll += (t * 2.3).sin() * c.shake * 3.0;
            event.pitch += (t * 2.9).sin() * c.shake * 1.8;
        }
    }

    /// From above the tail, whichever way up, so that the jet does not hide what it flies at.
    fn camera_position(&self, host: &dyn ClientHost, event: &mut CameraPositionEvent<'_>) {
        if host.camera_type() != CameraType::ThirdPersonBack {
            return;
        }
        let c = lock(&self.client);
        if let (Some(_), Some((last, now))) = (c.riding, c.camera) {
            let up = last.toward(now, event.partial.into()).apply([0.0, VIEWS[c.view].up, 0.0]);
            let at = event.position.coordinates();
            let _ = event.position.set(std::array::from_fn(|i| Some(at[i] + up[i])));
        }
    }

    /// The pilot is inside, under a canopy nobody sees through.
    fn render_player_pre(&self, host: &dyn ClientHost, event: &mut RenderPlayerPreEvent<'_>) -> Flow {
        // The pilot's own jet is drawn here, about its pilot, as the camera goes by the pilot too:
        // drawn by itself it would shiver against the view, or be hidden in land not yet sent.
        if event.who.local {
            let mut guard = lock(&self.client);
            let c = &mut *guard;
            if let Some(jet) = c.riding
                && let Some(turn) = c.attitude(jet, event.player.partial)
                && let Some((_, now)) = c.panels.get(&jet)
            {
                c.drew = Some(c.ticks);
                let [yaw, pitch, _] = turn.angles(now.yaw);
                let up = seat([0.0; 3], yaw, pitch);
                let draw = &mut *event.draw;
                draw.push();
                // The frame is at the pilot's feet and turned with them.
                draw.rotate_about([0.0, 1.0, 0.0], event.player.body_yaw, [0.0; 3]);
                draw.translate([-up[0] as f32, (FEET - up[1]) as f32, -up[2] as f32]);
                let wheels = c.wheels.get(&jet).copied().unwrap_or([0.0, 1.0]);
                draw_jet(draw, self.quads.get_or_init(model::jet), now, wheels, turn, event.player.age);
                draw.pop();
                return Flow::Cancel;
            }
        }
        if let Some(age) = lock(&self.client).chutes.get(&(event.player.id as u32)).copied() {
            let open = ((age as f32 + event.player.partial) / 12.0).clamp(0.0, 1.0);
            for q in model::canopy(open) {
                event.draw.quad(TEXTURE, q.corners, q.uv, q.tint);
            }
        }
        let flying = host
            .entity(event.player.id)
            .and_then(|p| p.vehicle(host))
            .is_some_and(|v| is_jet(host, v));
        if flying { Flow::Cancel } else { Flow::Continue }
    }

    /// In the jet the bag's button opens the flight menu, and the bag is in there.
    fn screen_opening(&self, _: &dyn ClientHost, event: &mut ScreenOpeningEvent<'_>) -> Option<ScreenOpening> {
        let c = lock(&self.client);
        let bag = matches!(event.new.id, "inventory" | "creative") && event.new.menu.is_none() && event.new.mod_screen.is_none();
        (bag && c.riding.is_some() && !c.bag).then_some(ScreenOpening::ModScreen)
    }

    fn screen_render_post(&self, _: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if event.screen.mod_screen != Some(MOD) {
            return;
        }
        let size = event.draw.size();
        let (view, mode, smoke) = {
            let mut c = lock(&self.client);
            c.menu = size;
            (c.view, c.mode, c.smoke)
        };
        let menu = flight_menu(size);
        let mut out = Vec::new();
        ui::plate(&mut out, menu.frame, 0xE00C_1512, 0xFF66_FF88);
        for t in &menu.tiles {
            let [x, y, w, h] = t.rect;
            let on = match t.pick {
                ui::Pick::View(v) => v == view,
                ui::Pick::Mode(m) => m == mode,
                ui::Pick::Smoke(s) => s == smoke,
                _ => false,
            };
            ui::plate(&mut out, t.rect, if on { 0xD01F_4030 } else { 0xC016_211C }, if on { 0xFF66_FF88 } else { 0xFF4A_5A52 });
            ui::icon(&mut out, t.icon, [x + w / 2.0, y + h * 0.38], h * 0.30, 1.0);
        }
        for (q, color) in out {
            event.draw.quad(q, color);
        }
        let title = AIRCRAFT;
        let x = (size[0] - event.draw.text_width(title)) / 2.0;
        event.draw.text(title, [x, menu.frame[1] + 7.0], 0xFF66FF88, true);
        for (head, at) in menu.heads {
            event.draw.text_scaled(head, at, 0.75, 0xFF9FB6A8, true);
        }
        for t in &menu.tiles {
            let [x, y, w, h] = t.rect;
            let wide = event.draw.text_width(t.name).max(1.0);
            let by = ((w - 6.0) / wide).min(0.8);
            event.draw.text_scaled(t.name, [x + (w - wide * by) / 2.0, y + h - 2.0 - 8.0 * by], by, 0xFFE9FFF0, true);
        }
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if event.screen.mod_screen != Some(MOD) {
            return Flow::Continue;
        }
        let size = lock(&self.client).menu;
        let tile = flight_menu(size).tiles.into_iter().find(|t| t.holds(event.screen.mouse));
        let Some(tile) = tile else { return Flow::Continue };
        self.pick(host, tile.pick);
        Flow::Cancel
    }

    /// Over everything else of the HUD.
    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        if host.playing() {
            self.glass(host, &mut *event.draw);
        }
    }

    /// The instruments, above the hotbar.
    fn gui_layer_post(&self, host: &dyn ClientHost, event: &mut GuiLayerPostEvent<'_>) {
        if event.layer != "minecraft:hotbar" {
            return;
        }
        self.dazzle(host, event);
        let (panel, mode, announce, low) = {
            let c = lock(&self.client);
            let Some(jet) = c.riding else { return };
            let panel = c.panels.get(&jet).map(|p| p.1).unwrap_or_default();
            (panel, rules::tuning(c.mode), c.announce, if c.hidden { 30.0 } else { 0.0 })
        };
        let height = host
            .local_player()
            .and_then(|p| p.entity().position(host))
            .map_or(0.0, |p| p[1]);
        let [w, h] = event.draw.size();
        // Down where the hotbar was, once that is hidden.
        let h = h + low;
        let line = format!(
            "{}  SPD {:.0}  ALT {:.0}  THR {:.0}%{}",
            mode.name,
            panel.speed * mode.shown,
            height,
            panel.throttle * 100.0,
            if panel.burner { " AB" } else { "" }
        );
        let mach = f64::from(panel.speed) / SOUND;
        let line = if panel.damage >= 1.0 { format!("{line}  HULL {:.0}%", 100.0 - panel.damage) } else { line };
        let line = if mach >= 1.0 { format!("{line}  MACH {mach:.1}") } else { line };
        let mut centred = |text: &str, y: f32, color: u32| {
            let x = (w - event.draw.text_width(text)) / 2.0;
            event.draw.text(text, [x, y], color, true);
        };
        centred(&line, h - 72.0, 0xFF66FF88);
        if !panel.gear && panel.stalling {
            centred("STALL - THROTTLE UP", h - 84.0, 0xFFFF5050);
        } else if panel.pull_up {
            // It blinks.
            if panel.tick / 4 % 2 == 0 {
                centred("PULL UP", h - 84.0, 0xFFFF3030);
            }
        } else if panel.hunted {
            if panel.tick / 3 % 2 == 0 {
                centred("MISSILE - FLARES!", h - 84.0, 0xFFFF3030);
            }
        } else if announce > 0 {
            centred(&format!("{} MODE", mode.name), h - 84.0, 0xFFFFE060);
        } else if panel.gear && panel.speed < 0.05 {
            centred("Stick up: throttle   Drag: steer   Sprint: speed mode", h - 84.0, 0xFFFFFFFF);
        } else if panel.gear && f64::from(panel.speed) >= mode.takeoff {
            centred("DRAG UP TO TAKE OFF", h - 84.0, 0xFFFFE060);
        } else if panel.guided {
            centred("TERRAIN RADAR", h - 84.0, 0xFF66FF88);
        } else if panel.armed && !panel.burner {
            centred("PUSH UP AGAIN: AFTERBURNER", h - 84.0, 0xFFFF8A30);
        }
        let bar = [w / 2.0 - 40.0, h - 61.0];
        event.draw.fill([bar[0], bar[1], 80.0, 2.0], 0x80000000);
        let color = if panel.burner { 0xFFFF8A30 } else { 0xFF66FF88 };
        event
            .draw
            .fill([bar[0], bar[1], 80.0 * panel.throttle.clamp(0.0, 1.0), 2.0], color);
    }
}

/// The flight menu for a screen of `size`.
fn flight_menu(size: [f32; 2]) -> ui::Menu {
    let views: Vec<_> = VIEWS.iter().map(|v| v.name).collect();
    let modes: Vec<_> = rules::MODES.iter().map(|m| m.name).collect();
    ui::menu(size, &views, &modes)
}

/// Whether the jet's item is what `stack` holds.
fn is_jet_item(host: &dyn Host, stack: &ItemStack) -> bool {
    stack.item().id(host).is_some_and(|id| &*id == ITEM)
}

/// Parks a jet on top of block `pos`, facing where the player looks, and takes the item used.
fn park(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    pos: [i32; 3],
    hand: Hand,
    stack: &ItemStack,
) -> Option<EntityRef> {
    let body = player.entity();
    if body.vehicle(host).is_some() {
        return None;
    }
    let level = body.level(host)?;
    let mut spawn = EntitySpawn::new(SpawnBody::General);
    spawn.rotation = Some([body.rotation(host)?[0], 0.0]);
    let [x, y, z] = pos.map(f64::from);
    let jet = level.spawn_entity(host, JET, [x + 0.5, y + 1.0, z + 0.5], &spawn)?;
    if player.is_creative(host) != Some(true)
        && let Some(living) = host.living(body)
    {
        let left = stack.count().saturating_sub(1);
        let rest = (left > 0).then(|| {
            let mut stack = stack.clone();
            let _ = stack.set_count(left);
            stack
        });
        let _ = living.set_hand_item(host, hand, rest);
    }
    Some(jet)
}

struct JetPart {
    server: Arc<Mutex<ServerState>>,
    client: Arc<Mutex<ClientState>>,
    panel: Arc<OnceLock<ToClient<Panel>>>,
    blast: Arc<OnceLock<ToClient<Blast>>>,
    cue: Arc<OnceLock<ToClient<Cue>>>,
    chute: Arc<OnceLock<ToClient<Chute>>>,
    tracer: ParticleKey,
    hit: ParticleKey,
    /// Started by the first jet that flies fast enough to need it.
    radar: OnceLock<Option<radar::Radar<LevelRef>>>,
}

impl JetPart {
    /// Plays a sound of the jet's: to its pilot in the jet, and to others where it is.
    #[allow(clippy::too_many_arguments)]
    fn sound(&self, host: &mut dyn ServerHost, level: LevelRef, pilot: Option<EntityRef>, sound: &str, at: [f64; 3], volume: f32, pitch: f32) {
        let player = pilot.and_then(|p| host.living(p)).and_then(|l| l.player(host));
        let which = sound.split(':').nth(1).and_then(|n| voice::CUES.iter().position(|c| *c == n));
        let told = match (player, which, self.cue.get()) {
            (Some(player), Some(which), Some(channel)) => {
                let _ = channel.send(host, player, &Cue { which: which as u8, volume, pitch });
                Some(player)
            }
            _ => None,
        };
        let _ = level.play_sound(host, sound, at, SoundSource::Neutral, volume, pitch, told);
    }

    fn gun(&self, host: &mut dyn ServerHost, jet: EntityRef, pilot: EntityRef, from: [f64; 3], aim: [f64; 3]) {
        let Some(level) = jet.level(host) else { return };
        let far: [f64; 3] = std::array::from_fn(|i| from[i] + aim[i] * GUN_RANGE);
        let end = match level.clip(host, from, far, ClipBlock::Collider, ClipFluid::None, CollisionContext::Entity(jet)) {
            Ok(ClipOutcome::Hit(hit)) => hit.location,
            _ => far,
        };
        let hit = level
            .ray_trace_entities(host, from, end, 0.6, Some(jet))
            .and_then(|hits| hits.into_iter().find(|h| h.entity != pilot && h.entity != jet));
        let struck = hit.is_some() || (0..3).any(|i| (end[i] - far[i]).abs() > 0.01);
        let end = hit.as_ref().map_or(end, |h| h.location);
        if struck {
            let _ = level.send_particles(host, &ParticleOptions::simple(self.hit), None, end, [0.25; 3], 0.05, 6);
            let _ = level.play_sound(host, "mobile_fighters:cannon_impact", end, SoundSource::Neutral, 1.5, 1.0, None);
        }
        if let Some(hit) = hit {
            // The gun's own damage type, for its death message, or vanilla's nearest.
            for kind in ["mobile_fighters:cannon", "minecraft:mob_projectile"] {
                if hit.entity.hurt(host, kind, GUN_DAMAGE, Some(jet), Some(pilot)) == Some(true) {
                    break;
                }
            }
        }
        let tracer = ParticleOptions::simple(self.tracer);
        let length = (0..3).map(|i| (end[i] - from[i]).powi(2)).sum::<f64>().sqrt();
        for step in 1..=8 {
            let d = length * f64::from(step) / 8.0;
            let at = std::array::from_fn(|i| from[i] + aim[i] * d);
            let _ = level.send_particles(host, &tracer, None, at, [0.05; 3], 0.0, 1);
        }
    }

    /// The seeker looks ahead, the pilot's presses are acted on, and the bays filled. What the
    /// pilot is shown of it.
    fn fight(&self, host: &mut dyn ServerHost, jet: EntityRef, pilot: Option<EntityRef>, stick: Stick, pose: hitbox::Pose, go: [f64; 3], rest: bool) -> (f32, [f64; 3]) {
        let aim = rules::forward(pose.yaw, pose.pitch);
        let from = pose.world([0.0, 1.5, 7.0]);
        let Some(level) = jet.level(host) else { return (0.0, [0.0; 3]) };
        let (held, age) = {
            let mut s = lock(&self.server);
            let Some(j) = s.jets.get_mut(&jet) else { return (0.0, [0.0; 3]) };
            j.rack.tick(rest);
            (j.target, j.age)
        };
        let armed = pilot.is_some() && !rest;
        let middle = |host: &dyn ServerHost, e: EntityRef| {
            let [x, y, z] = e.position(host)?;
            Some([x, y + if is_jet(host, e) { hitbox::AXIS } else { 0.9 }, z])
        };
        let mut target = held.filter(|_| armed);
        if armed && (age % 3 == 0 || target.is_some()) {
            // Everything ahead, now and then; the one in hand, every tick.
            let mut best: Option<(f64, EntityRef)> = None;
            let mut seen = Vec::new();
            if age % 3 == 0 {
                let c: [f64; 3] = std::array::from_fn(|i| from[i] + aim[i] * arms::SEES / 2.0);
                let r = arms::SEES * 0.62;
                let _ = level.visit_entities_in(host, c.map(|v| v - r), c.map(|v| v + r), &mut |e| {
                    seen.push(e);
                    if seen.len() < 512 { ControlFlow::Continue(()) } else { ControlFlow::Break(()) }
                });
            }
            let now = target.map(|t| t.0);
            seen.extend(now);
            for e in seen {
                if e == jet || Some(e) == pilot || !Self::fair(host, e) {
                    continue;
                }
                let Some(at) = middle(host, e) else { continue };
                if let Some(worth) = arms::worth(from, aim, at, Some(e) == now)
                    && best.is_none_or(|b| worth > b.0)
                {
                    best = Some((worth, e));
                }
            }
            // Not through the land.
            let best = best.map(|b| b.1).filter(|e| {
                age % 3 != 0 && Some(*e) == now
                    || middle(host, *e).is_some_and(|at| {
                        !matches!(level.clip(host, from, at, ClipBlock::Collider, ClipFluid::None, CollisionContext::Entity(jet)), Ok(ClipOutcome::Hit(_)))
                    })
            });
            target = best.map(|e| (e, if Some(e) == now { target.map_or(0, |t| t.1) + 1 } else { 0 }));
        }
        let locked = target.filter(|t| t.1 >= arms::LOCKS);
        let (launched, flared) = {
            let mut s = lock(&self.server);
            let Some(j) = s.jets.get_mut(&jet) else { return (0.0, [0.0; 3]) };
            j.target = target;
            let launched = armed && stick.launch && j.rack.launch();
            let flared = armed && stick.flare && j.rack.flare();
            if flared {
                j.flared = j.flared.wrapping_add(1);
                j.drawing = j.age + arms::DRAWS;
            }
            (launched, flared)
        };
        let mut play = |sound: &str, volume: f32, pitch: f32| self.sound(host, level, pilot, sound, pose.at, volume, pitch);
        if flared {
            play("mobile_fighters:flare_dispense", 3.0, 1.0);
        } else if armed && stick.flare || armed && stick.launch && !launched {
            play("mobile_fighters:cannon_empty", 1.0, 1.0);
        }
        if let Some((_, ticks)) = target {
            if ticks == arms::LOCKS {
                play("mobile_fighters:weapon_select", 1.2, 1.6);
            } else if ticks < arms::LOCKS && ticks % 5 == 0 {
                play("mobile_fighters:weapon_select", 0.5, 1.2);
            }
        }
        if launched && let Some(pilot) = pilot {
            play("mobile_fighters:weapon_bay_open", 2.0, 1.0);
            play("mobile_fighters:missile_launch", 4.0, 1.0);
            let at = pose.world([0.0, 0.2, 3.0]);
            let speed = go.iter().map(|v| v * v).sum::<f64>().sqrt() + 1.6;
            let go = aim.map(|v| v * speed);
            let [yaw, pitch] = arms::angles(go);
            let mut spawn = EntitySpawn::new(SpawnBody::General);
            spawn.rotation = Some([yaw, pitch]);
            if let Some(shot) = level.spawn_entity(host, MISSILE, at, &spawn) {
                let target = locked.map(|t| t.0);
                lock(&self.server).shots.insert(shot, Shot { target, lure: None, go, age: 0, jet, pilot });
            }
        }
        match target.and_then(|t| Some((middle(host, t.0)?, t.1))) {
            Some((at, ticks)) => ((ticks as f32 / arms::LOCKS as f32).clamp(0.02, 1.0), at),
            None => (0.0, [0.0; 3]),
        }
    }

    /// What a missile may be sent after: enemies, other players and the jets they fly.
    fn fair(host: &dyn ServerHost, e: EntityRef) -> bool {
        if is_jet(host, e) {
            return pilot_of(host, e).is_some();
        }
        let Some(living) = host.living(e) else { return false };
        if living.health(host).is_none_or(|h| h <= 0.0) {
            return false;
        }
        match living.player(host) {
            Some(p) => p.is_spectator(host) != Some(true) && p.is_creative(host) != Some(true) && e.vehicle(host).is_none(),
            None => hostile(host, e),
        }
    }

    /// Players who used or struck the jet's shape. True when it was packed away.
    fn touched(&self, host: &mut dyn ServerHost, jet: EntityRef) -> bool {
        let touches: Vec<_> = {
            let mut s = lock(&self.server);
            if s.touches.is_empty() {
                return false;
            }
            let (mine, rest) = std::mem::take(&mut s.touches).into_iter().partition(|(_, t)| t.jet == jet.id());
            s.touches = rest;
            // One for a jet that is gone is never taken: they do not pile up.
            if s.touches.len() > 16 {
                s.touches.clear();
            }
            mine
        };
        for (player, touch) in touches {
            let near = player
                .eye_position(host)
                .zip(pose(host, jet, 0.0))
                .is_some_and(|(eye, pose)| pose.distance(eye) <= REACH + LEEWAY);
            let same = player.level(host).is_some() && player.level(host) == jet.level(host);
            let Some(who) = host.living(player).and_then(|l| l.player(host)) else { continue };
            if !near || !same || who.is_spectator(host) == Some(true) {
                continue;
            }
            if !touch.strike {
                let _ = board(host, jet, player);
            } else if pilot_of(host, jet).is_none() {
                lock(&self.server).jets.remove(&jet);
                pack(host, jet, who);
                return true;
            }
        }
        false
    }

    /// The land to clear ahead: what is loaded by its own height map, and further out by radar.
    /// Or only that further out, as it is.
    fn needs(&self, host: &dyn ServerHost, level: LevelRef, at: [f64; 3], yaw: f32, all: bool) -> Vec<(f64, f64)> {
        let f = rules::forward(yaw, 0.0);
        let aim = [f[0], f[2]];
        let mut columns = Vec::new();
        for along in 0..48 {
            let d = f64::from(along) * 4.0;
            for side in [-5.0, 0.0, 5.0] {
                columns.push((
                    (at[0] + aim[0] * d - aim[1] * side).floor() as i32,
                    (at[2] + aim[1] * d + aim[0] * side).floor() as i32,
                ));
            }
        }
        let (mut needs, mut seen, mut n) = (Vec::new(), -1.0f64, 0);
        let _ = level.visit_surface_heights(host, &columns, Heightmap::MotionBlocking, &mut |_, height| {
            let d = f64::from(n / 3) * 4.0;
            n += 1;
            if let Some(h) = height {
                if all {
                    needs.push((d, f64::from(h) + radar::CLEAR_SEEN));
                }
                seen = seen.max(d);
            }
            ControlFlow::Continue(())
        });
        if let Some(radar) = self.radar.get_or_init(radar::Radar::start) {
            let told = radar.sweep(level, at, aim, || level.detached_generator(host));
            needs.extend(told.into_iter().filter(|(d, _)| *d > seen).map(|(d, h)| (d, if all { h + radar::CLEAR_TOLD } else { h })));
        }
        needs
    }

    /// Whether a wing, the nose or the tail ran into a block on the way from `was` to `is`.
    /// Leaves give way, and ground under it is the wheels' matter, as is a block they would climb
    /// while the tail hangs low in a take-off.
    fn clipped(host: &dyn ServerHost, jet: EntityRef, was: hitbox::Pose, is: hitbox::Pose) -> bool {
        let Some(level) = jet.level(host) else { return false };
        hitbox::PROBES.iter().any(|p| {
            let (from, to) = (was.world(*p), is.world(*p));
            let Ok(ClipOutcome::Hit(hit)) =
                level.clip(host, from, to, ClipBlock::Collider, ClipFluid::None, CollisionContext::Entity(jet))
            else {
                return false;
            };
            let leaves = Self::is_leaves(host, level, hit.block);
            let low = is.roll.abs() < 45.0 && hit.location[1] < is.at[1] + 1.05;
            !hit.inside && !low && hit.face != BlockFace::Up && !leaves
        })
    }

    /// What the nose, the belly or a wing runs into in the loaded world, going on by `go`: how far
    /// on, 0 to 1, and which side of it. Leaves give way.
    fn struck(host: &dyn ServerHost, jet: EntityRef, pose: hitbox::Pose, go: [f64; 3]) -> Option<(f64, BlockFace)> {
        let level = jet.level(host)?;
        let long = go.iter().map(|v| v * v).sum::<f64>().sqrt().max(1.0e-6);
        [[0.0, 1.8, 8.0], [0.0, 1.0, 0.0], [5.0, 1.65, -1.0], [-5.0, 1.65, -1.0]]
            .into_iter()
            .filter_map(|p| {
                let mut from = pose.world(p);
                let to: [f64; 3] = std::array::from_fn(|i| from[i] + go[i]);
                // Through a wood it goes on looking behind each tree.
                for _ in 0..12 {
                    let Ok(ClipOutcome::Hit(hit)) =
                        level.clip(host, from, to, ClipBlock::Collider, ClipFluid::None, CollisionContext::Entity(jet))
                    else {
                        return None;
                    };
                    let at = hit.location;
                    if !Self::is_leaves(host, level, hit.block) {
                        let left = (0..3).map(|i| (to[i] - at[i]).powi(2)).sum::<f64>().sqrt();
                        return Some(((1.0 - left / long).clamp(0.0, 1.0), hit.face));
                    }
                    from = std::array::from_fn(|i| at[i] + go[i] / long * 1.2);
                    if (0..3).map(|i| (to[i] - from[i]) * go[i]).sum::<f64>() <= 0.0 {
                        return None;
                    }
                }
                None
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Whether all that stands in the body's way is leaves.
    fn only_leaves(host: &dyn ServerHost, jet: EntityRef, at: [f64; 3], go: [f64; 3]) -> bool {
        let Some(level) = jet.level(host) else { return false };
        let far = go[0].hypot(go[2]).max(1.0e-6);
        let (x, z) = (go[0] / far, go[2] / far);
        let mut leaves = false;
        for side in [-1.4, -0.7, 0.0, 0.7, 1.4] {
            for up in [0.1, 0.8, 1.5, 2.3] {
                let from = [at[0] - z * side, at[1] + up, at[2] + x * side];
                let to = [from[0] + x * (far + 1.9), from[1] + go[1], from[2] + z * (far + 1.9)];
                let hit = level.clip(host, from, to, ClipBlock::Collider, ClipFluid::None, CollisionContext::Entity(jet));
                if let Ok(ClipOutcome::Hit(hit)) = hit {
                    if !Self::is_leaves(host, level, hit.block) {
                        return false;
                    }
                    leaves = true;
                }
            }
        }
        leaves
    }

    fn is_leaves(host: &dyn ServerHost, level: LevelRef, block: [i32; 3]) -> bool {
        level.block(host, block).and_then(|b| b.id(host)).is_some_and(|id| id.ends_with("_leaves"))
    }

    /// Takes `harm` off the hull, once for blows close together. True when nothing is left of it.
    fn dent(&self, host: &mut dyn ServerHost, jet: EntityRef, at: [f64; 3], harm: f64, scrape: bool) -> bool {
        if harm <= 0.0 {
            return false;
        }
        let lost = {
            let mut s = lock(&self.server);
            let Some(j) = s.jets.get_mut(&jet) else { return false };
            if scrape {
                if harm < 100.0 && j.age < j.spared {
                    return false;
                }
                j.spared = j.age + 15;
            }
            j.damage += harm;
            j.damage >= 100.0
        };
        if !lost && let Some(level) = jet.level(host) {
            let pilot = pilot_of(host, jet);
            self.sound(host, level, pilot, "mobile_fighters:impact", at, 2.0, 1.0);
        }
        lost
    }

    /// What the jet's shape meets: the living are struck as it goes by, and shots stop at it.
    fn meet(&self, host: &mut dyn ServerHost, jet: EntityRef, pilot: Option<EntityRef>, pose: hitbox::Pose, speed: f64) {
        let Some(level) = jet.level(host) else { return };
        let (mut struck, mut shots) = (Vec::new(), Vec::new());
        let _ = level.visit_entities_in(host, pose.at.map(|v| v - 11.0), pose.at.map(|v| v + 11.0), &mut |e| {
            if e == jet || Some(e) == pilot || e.vehicle(host) == Some(jet) {
                return ControlFlow::Continue(());
            }
            let Some(at) = e.position(host) else { return ControlFlow::Continue(()) };
            if host.living(e).is_some() {
                if speed > 0.4 && pose.distance([at[0], at[1] + 0.9, at[2]]) < 0.8 {
                    struck.push(e);
                }
            } else if let Some(kind) = e.kind(host).and_then(|k| k.id(host))
                && SHOTS.contains(&&*kind)
                && let Some(v) = e.delta_movement(host)
                && v.iter().map(|v| v * v).sum::<f64>() > 0.05
                && pose.ray(at, std::array::from_fn(|i| at[i] + v[i]), 0.1).is_some()
            {
                shots.push((e, at));
            }
            ControlFlow::Continue(())
        });
        for e in struck {
            let _ = e.hurt(host, "minecraft:mob_projectile", (speed * 9.0).min(24.0) as f32, Some(jet), pilot);
        }
        for (shot, at) in shots {
            if shot.discard(host) {
                let _ = level.play_sound(host, "minecraft:entity.iron_golem.damage", at, SoundSource::Neutral, 0.7, 1.7, None);
            }
        }
    }

    /// Tells the last pilot that they are out.
    fn released(&self, host: &mut dyn ServerHost, jet: EntityRef, pilot: Option<EntityRef>) {
        if let Some(player) = pilot.and_then(|p| host.living(p)).and_then(|l| l.player(host))
            && let Some(channel) = self.panel.get()
        {
            let off = Panel { entity: jet.id(), tick: u32::MAX, ..Panel::default() };
            let _ = channel.send(host, player, &off);
        }
    }

    /// Out of the cockpit and down beside it, not left standing inside the solid body.
    fn step_down(host: &mut dyn ServerHost, jet: EntityRef, pilot: EntityRef, pose: hitbox::Pose) {
        let Some(level) = jet.level(host) else { return };
        let near = pilot.position(host).is_some_and(|p| (0..3).all(|i| (p[i] - pose.at[i]).abs() < 12.0));
        if !near {
            return;
        }
        let from = pose.world([0.0, 1.75, 5.2]);
        let context = CollisionContext::Entity(jet);
        // The left, the right, or else on top.
        let side = [2.3, -2.3].into_iter().find_map(|x| {
            let to = pose.world([x, 1.0, 5.2]);
            let clear = |a, b| matches!(
                level.clip(host, a, b, ClipBlock::Collider, ClipFluid::None, context),
                Ok(outcome) if !matches!(outcome, ClipOutcome::Hit(_))
            );
            let far = pose.world([x * 1.2, 1.0, 5.2]);
            (clear(from, far) && clear(to, [to[0], to[1] + 1.0, to[2]])).then_some([to[0], pose.at[1] + 0.05, to[2]])
        });
        let _ = pilot.teleport_to(host, side.unwrap_or(pose.world([0.0, 2.8, 4.0])), None);
    }

    /// Keeps the jet's boxes solid to others while it stands or taxis.
    fn solidify(&self, host: &mut dyn ServerHost, jet: EntityRef, pose: hitbox::Pose, slow: bool) {
        let want = slow.then_some([pose.yaw, pose.pitch, pose.roll]);
        let was = {
            let mut s = lock(&self.server);
            let Some(j) = s.jets.get_mut(&jet) else { return };
            j.solid.replace(want)
        };
        if was == Some(want) {
            return;
        }
        let turn = pose.turn().0.map(|v| v as f32);
        let stand = ColliderPose::new(turn, [0.0, hitbox::AXIS, 0.0]);
        let _ = match (was, want) {
            (Some(Some(_)), Some(_)) => jet.set_collider_pose(host, stand),
            (_, Some(_)) => {
                let boxes = hitbox::BOXES.iter().map(|[mid, half]| {
                    ColliderBox {
                        min: std::array::from_fn(|i| mid[i] - half[i]),
                        max: std::array::from_fn(|i| mid[i] + half[i]),
                    }
                });
                let mut collider = Collider::new(boxes.collect());
                collider.pose = stand;
                jet.set_collider(host, Some(collider))
            }
            (_, None) => jet.set_collider(host, None),
        };
    }

    /// The pilot got out in the air: the seat fires, and a parachute brings them down.
    fn ejected(&self, host: &mut dyn ServerHost, pilot: EntityRef, at: [f64; 3]) {
        let (Some(living), Some(level), Some(key)) = (host.living(pilot), pilot.level(host), host.effect_key(SOFT))
        else {
            return;
        };
        if !living.add_effect(host, &ActiveEffect::new(key, 6000, 0, false, false, false)) {
            return;
        }
        // Clear of the fins.
        let _ = pilot.teleport_to(host, [at[0], at[1] + 6.0, at[2]], None);
        lock(&self.server).chutes.insert(pilot, 0);
        for (sound, volume) in [("mobile_fighters:ejection_seat_fire", 3.0), ("mobile_fighters:parachute_open", 2.0)] {
            let _ = level.play_sound(host, sound, at, SoundSource::Neutral, volume, 1.0, None);
        }
        tell(host, &self.chute, pilot, Chute { who: pilot.id(), open: true });
    }

    /// The jet is lost, with whoever is in it: a blast that tears a crater, more the faster it
    /// came in, and a fireball over it.
    fn wreck(&self, host: &mut dyn ServerHost, jet: EntityRef, at: [f64; 3], go: [f64; 3]) {
        let gone = lock(&self.server).jets.remove(&jet);
        let pilot = gone.and_then(|j| j.pilot);
        let speed = go.iter().map(|v| v * v).sum::<f64>().sqrt();
        let middle = [at[0], at[1] + 1.0, at[2]];
        let blast = Blast { jet: jet.id(), at: middle, go, size: (1.0 + speed * 0.15).min(1.6) as f32 };
        if let Some(channel) = self.blast.get() {
            let _ = channel.send_tracking_entity(host, jet, false, &blast);
            if let Some(player) = pilot.and_then(|p| host.living(p)).and_then(|l| l.player(host)) {
                let _ = channel.send(host, player, &blast);
            }
        }
        self.released(host, jet, pilot);
        let _ = jet.eject_passengers(host);
        if let Some(level) = jet.level(host) {
            lock(&self.server).booms.push((level, middle, (4.5 + speed).min(8.0) as f32));
            let _ = level.spawn_entity(host, FIREBALL, at, &EntitySpawn::new(SpawnBody::General));
            for (sound, volume) in [("mobile_fighters:catastrophic_explosion", 8.0), ("mobile_fighters:explosion_far", 14.0)] {
                let _ = level.play_sound(host, sound, middle, SoundSource::Neutral, volume, 1.0, None);
            }
        }
        let _ = jet.discard(host);
    }

    /// Whether the jet, going on by `go` a tick, meets something within a second and a half.
    fn closing(host: &dyn ServerHost, jet: EntityRef, at: [f64; 3], go: [f64; 3]) -> bool {
        let from = [at[0], at[1] + 1.5, at[2]];
        let speed = go.iter().map(|v| v * v).sum::<f64>().sqrt();
        let ticks = (240.0 / speed.max(0.1)).min(30.0);
        let to = std::array::from_fn(|i| from[i] + go[i] * ticks);
        let context = CollisionContext::Entity(jet);
        jet.level(host).is_some_and(|l| {
            // Water counts too, where the game answers for it.
            let hit = l
                .clip(host, from, to, ClipBlock::Collider, ClipFluid::Any, context)
                .or_else(|_| l.clip(host, from, to, ClipBlock::Collider, ClipFluid::None, context));
            matches!(hit, Ok(ClipOutcome::Hit(_)))
        })
    }
}

#[mod_api::sunrise_part]
impl EntityPart for JetPart {
    fn general_entity_tick(&self, event: &mut GeneralEntityTickEvent<'_>) {
        let Some((jet, at, [yaw, pitch])) = event
            .subject
            .with_view(|v| (v.handle(), v.position(), v.rotation()))
        else {
            return;
        };
        let host = event.subject.host();
        let mut pilot = pilot_of(host, jet);
        let leaves = |p: EntityRef| lock(&self.server).sticks.get(&p.id()).is_some_and(|(k, age)| k.leave && *age == 0);
        if pilot.is_some_and(leaves) {
            let _ = jet.eject_passengers(host);
            pilot = None;
        }
        if self.touched(host, jet) {
            return;
        }
        if pilot.is_none() {
            pilot = pilot_of(host, jet);
        }
        let high = at[1] >= rules::CEILING;
        let level = jet.level(host);
        let column = [(at[0].floor() as i32, at[2].floor() as i32)];
        let mut surface = None;
        if let Some(level) = level {
            let _ = level.visit_surface_heights(host, &column, Heightmap::MotionBlocking, &mut |_, h| {
                surface = h.map(f64::from);
                ControlFlow::Continue(())
            });
        }
        // Under a roof, or in the Nether, which is all roof, there is no room for top speed.
        let sky = level.is_some_and(|l| l.dimension() != DimensionKey::NETHER)
            && surface.is_none_or(|h| at[1] + 0.5 >= h);
        let (want, flight, stick, was_grounded, starting, age, before, was_pose) = {
            let mut s = lock(&self.server);
            let stick = pilot
                .and_then(|p| s.sticks.get_mut(&p.id()))
                .and_then(|(stick, age)| {
                    *age += 1;
                    let now = *stick;
                    // A drag is flown once, and a press is one shot.
                    stick.drag = [0.0; 2];
                    (stick.launch, stick.flare) = (false, false);
                    (*age <= STALE).then_some(now)
                });
            let state = s.jets.entry(jet).or_insert_with(|| Jet {
                flight: Flight { yaw, pitch, ..Flight::default() },
                ..Jet::default()
            });
            state.age = state.age.wrapping_add(1);
            let before = std::mem::replace(&mut state.pilot, pilot).filter(|p| Some(*p) != pilot);
            let open = sky || state.flight.speed > rules::LOW_SPEED;
            let was_pose = hitbox::Pose { at, yaw, pitch, roll: state.flight.roll };
            let controls = match (stick, pilot) {
                (Some(k), _) => Controls {
                    throttle: k.throttle,
                    side: k.side,
                    mode: k.mode,
                    drag: k.drag,
                    high,
                    open,
                    held: k.flown.then_some(k.facing),
                },
                // Nobody flying: hold the course while the engine winds down.
                _ => Controls {
                    throttle: if pilot.is_none() { -1.0 } else { 0.0 },
                    mode: state.flight.mode,
                    high,
                    open,
                    ..Controls::default()
                },
            };
            let was = state.grounded;
            let want = state.flight.step(controls, was);
            let starting = !state.started && state.flight.throttle > 0.0;
            state.started = state.flight.throttle > 0.0;
            (want, state.flight, stick, was, starting, state.age, before, was_pose)
        };
        self.released(host, jet, before);
        if let Some(out) = before
            && !was_grounded
            && out.vehicle(host).is_none()
            && surface.is_none_or(|h| at[1] - h > EJECT_HEIGHT)
        {
            self.ejected(host, out, at);
        } else if let Some(out) = before
            && was_grounded
            && out.vehicle(host).is_none()
        {
            Self::step_down(host, jet, out, was_pose);
        }
        // Faster than the world loads, the radar flies the height if it is on: over the land,
        // loaded or still to come, and back down to the pilot's height behind it.
        let radar = rules::tuning(flight.mode).radar;
        let fast = flight.speed > rules::LOW_SPEED;
        let mut want = want;
        let mut guided = false;
        let mut lean = 0.0;
        if fast && !radar && let Some(level) = level {
            // Off, the pilot does: only land that nobody can see yet makes way for the jet.
            let along = want[0].hypot(want[2]);
            let unseen = self.needs(host, level, at, flight.yaw, false);
            let climb = radar::lift(at[1], along, want[1], unseen.into_iter());
            let lifted = climb > want[1] + 0.5;
            want[1] = climb;
            if let Some(state) = lock(&self.server).jets.get_mut(&jet) {
                state.guide = radar::Guide::default();
                let path = -(climb.atan2(along.max(1.0)).to_degrees()) as f32;
                let off = if lifted { (path - flight.pitch).clamp(-60.0, 60.0) } else { 0.0 };
                state.lean += (off - state.lean) * 0.25;
                lean = state.lean;
            }
        } else if fast && let Some(level) = level {
            let along = flight.speed;
            let needs = self.needs(host, level, at, flight.yaw, true);
            let mut s = lock(&self.server);
            if let Some(state) = s.jets.get_mut(&jet) {
                let climb = state.guide.climb(at[1], along, want[1], needs.into_iter());
                guided = (climb - want[1]).abs() > 0.5;
                if want[1] < 0.0 && climb > want[1] {
                    // Held out of a dive, it goes forward with what the dive had.
                    let level = (flight.speed.powi(2) - climb.powi(2)).max(0.0).sqrt();
                    let f = rules::forward(flight.yaw, 0.0);
                    let level = level.max(want[0].hypot(want[2]));
                    (want[0], want[2]) = (f[0] * level, f[2] * level);
                }
                want[1] = climb;
                // The nose shows the climb the radar flies.
                let path = -(climb.atan2(along.max(1.0)).to_degrees()) as f32;
                let off = if guided { (path - flight.pitch).clamp(-60.0, 60.0) } else { 0.0 };
                state.lean += (off - state.lean) * 0.25;
                lean = state.lean;
            }
        } else if let Some(state) = lock(&self.server).jets.get_mut(&jet) {
            state.guide = radar::Guide::default();
            state.lean *= 0.8;
            lean = state.lean;
        }
        let nose = (flight.pitch + lean).clamp(-90.0, 90.0);
        // Slower, never past what has loaded: it could be a mountain. It waits at the edge with
        // its speed kept, and flies on as the world arrives.
        let ahead = want[0].hypot(want[2]).max(1.0e-6);
        let reach = (ahead * 2.0 + 16.0) / ahead;
        // Asked at a height every world has: above the build limit nothing counts as loaded.
        let edge = [at[0] + want[0] * reach, 64.0, at[2] + want[2] * reach].map(|v| v.floor() as i32);
        let waits = !fast && !high && ahead > 0.5 && level.is_some_and(|l| !l.is_loaded(host, edge));
        if waits {
            want = [0.0; 3];
        }
        let waited = lock(&self.server).jets.get_mut(&jet).is_some_and(|j| std::mem::replace(&mut j.waited, waits));
        let here = [at[0], 64.0, at[2]].map(|v| v.floor() as i32);
        let blind = level.is_some_and(|l| !l.is_loaded(host, here));
        let blinded = lock(&self.server).jets.get_mut(&jet).is_some_and(|j| std::mem::replace(&mut j.blind, blind));
        if (waited || blinded && !blind) && let Some(h) = surface.filter(|h| at[1] < *h) {
            // The land came up around it: out on top.
            let _ = jet.set_pos(host, [at[0], h + 4.0, at[2]]);
            return;
        }

        // Too fast for the game's own collisions, it still hits what it flies into.
        if fast && !radar {
            let going = hitbox::Pose { at, yaw: flight.yaw, pitch: nose, roll: flight.roll };
            match Self::struck(host, jet, going, want) {
                Some((_, BlockFace::Up)) if want[1] > -1.0 => want[1] = want[1].max(0.3),
                Some((part, _)) => {
                    let end = std::array::from_fn(|i| at[i] + want[i] * part);
                    self.wreck(host, jet, end, want);
                    return;
                }
                None => {}
            }
        }

        let mut got = if fast || high {
            if jet.set_pos(host, std::array::from_fn(|i| at[i] + want[i])).is_err() {
                return;
            }
            want
        } else {
            let Ok(got) = jet.move_by(host, want, MoveCause::SelfMovement) else {
                return;
            };
            got
        };
        // How hard it came down, before the wheels climb anything.
        let fell = got[1];
        let left = [want[0] - got[0], 0.0, want[2] - got[2]];
        if left[0].hypot(left[2]) > 0.05 {
            let base: [f64; 3] = std::array::from_fn(|i| at[i] + got[i]);
            if !was_grounded && Self::only_leaves(host, jet, at, want) {
                // Through the treetops.
                if jet.set_pos(host, std::array::from_fn(|i| at[i] + want[i])).is_ok() {
                    got = want;
                }
            } else {
                // Few runways are flat: it rides up over a block, or over two at flying speed.
                let steps: &[f64] = if flight.speed > rules::CRASH_SPEED { &[1.05, 2.05] } else { &[1.05] };
                for step in steps {
                    let Ok(up) = jet.move_by(host, [0.0, *step, 0.0], MoveCause::SelfMovement) else { break };
                    let on = jet.move_by(host, left, MoveCause::SelfMovement).unwrap_or_default();
                    if (left[0] - on[0]).hypot(left[2] - on[2]) > 0.05 && jet.set_pos(host, base).is_ok() {
                        continue;
                    }
                    let down = if was_grounded {
                        jet.move_by(host, [0.0, -up[1], 0.0], MoveCause::SelfMovement).unwrap_or_default()
                    } else {
                        [0.0; 3]
                    };
                    got = std::array::from_fn(|i| got[i] + up[i] + on[i] + down[i]);
                    break;
                }
            }
        }
        let _ = jet.set_rotation(host, flight.yaw, nose);
        let _ = jet.set_delta_movement(host, got);
        let now: [f64; 3] = std::array::from_fn(|i| at[i] + got[i]);
        let blow = rules::impact(want, [got[0], if got == want { want[1] } else { fell }, got[2]]);
        // Water stops a jet too: a dive breaks it, and one that skims in is dragged to a halt.
        let wet = !fast
            && level
                .and_then(|l| l.block(host, [now[0], now[1] + 0.6, now[2]].map(|v| v.floor() as i32)))
                .and_then(|b| b.id(host))
                .is_some_and(|id| &*id == "minecraft:water");
        let splashed = lock(&self.server).jets.get_mut(&jet).is_some_and(|j| {
            if wet {
                j.flight.speed *= 0.9;
                j.flight.fall = j.flight.fall.min(0.12);
            }
            wet && !std::mem::replace(&mut j.wet, wet) || { j.wet = wet; false }
        });
        let blow = if splashed { blow.max(rules::splash(want)) } else { blow };
        if splashed && let Some(level) = level {
            let _ = level.play_sound(host, "minecraft:entity.generic.splash", now, SoundSource::Neutral, 3.0, 0.7, None);
        }
        // Nobody aboard to save it: it goes up where it comes down.
        let doomed = pilot.is_none() && !was_grounded && blow > 0.4;
        let struck = lock(&self.server).jets.get_mut(&jet).map_or(0.0, |j| std::mem::take(&mut j.struck));
        if doomed || self.dent(host, jet, now, rules::harm(blow), true) || self.dent(host, jet, now, struck, false) {
            self.wreck(host, jet, now, want);
            return;
        }
        // The rest of the shape: the box the game moves is only its middle. A wing that catches on
        // something is torn free, at a price.
        let is_pose = hitbox::Pose { at: now, yaw: flight.yaw, pitch: nose, roll: flight.roll };
        // Held up by something under the wheels.
        let grounded = want[1] <= 0.0 && fell - want[1] > 1.0e-4;
        if !fast
            && !high
            && flight.speed > rules::CRASH_SPEED
            && Self::clipped(host, jet, was_pose, is_pose)
        {
            let fresh = lock(&self.server).jets.get(&jet).is_some_and(|j| j.age >= j.spared);
            if self.dent(host, jet, now, rules::scrape(flight.speed), true) {
                self.wreck(host, jet, now, want);
                return;
            }
            if fresh && let Some(state) = lock(&self.server).jets.get_mut(&jet) {
                state.flight.speed *= 0.85;
            }
        }
        self.solidify(host, jet, is_pose, grounded && flight.speed < SOLID);
        if !fast {
            self.meet(host, jet, pilot, hitbox::Pose { at: now, ..is_pose }, flight.speed);
        }
        {
            let mut s = lock(&self.server);
            if let Some(state) = s.jets.get_mut(&jet) {
                state.grounded = grounded;
                // The ground crew: a jet at rest is whole again in some twenty seconds.
                if grounded && flight.speed < 0.02 {
                    state.damage = (state.damage - 0.25).max(0.0);
                }
                // Stopped by a wall too gentle to wreck it.
                let kept = got[0].hypot(got[2]);
                if kept + 0.05 < want[0].hypot(want[2]) {
                    state.flight.speed = kept;
                }
            }
        }

        let burner = flight.burner;
        let gear = grounded || flight.speed < rules::tuning(flight.mode).takeoff;
        let (lit, geared, boomed, damage) = {
            let mut s = lock(&self.server);
            let Some(j) = s.jets.get_mut(&jet) else { return };
            let lit = burner && !std::mem::replace(&mut j.lit, burner);
            let geared = j.geared.replace(gear).is_some_and(|was| was != gear);
            // Once each time, not back and forth about the line.
            let boomed = flight.speed >= SOUND && !j.boomed;
            j.boomed = flight.speed >= SOUND || j.boomed && flight.speed > SOUND - 2.0;
            (lit, geared, boomed, j.damage)
        };
        let flying = !grounded && !(fast && radar) && !gear && pilot.is_some();
        let pull_up = flying && Self::closing(host, jet, now, want);
        if let Some(level) = level {
            let mut play = |sound: &str, volume: f32| self.sound(host, level, pilot, sound, now, volume, 1.0);
            if lit {
                play("mobile_fighters:afterburner_ignite", 4.0);
            }
            if geared {
                play("mobile_fighters:landing_gear", 1.5);
            }
            if boomed {
                play("mobile_fighters:sonic_boom", 10.0);
            }
            if pull_up && age % 10 == 0 {
                play("mobile_fighters:missile_warning", 0.6);
            }
            if pilot.is_some() && !grounded && was_grounded == grounded && flight.stalling() && age % 30 == 0 {
                play("mobile_fighters:stall_warning", 0.6);
            }
        }
        if starting {
            if let Some(level) = level {
                self.sound(host, level, pilot, "mobile_fighters:engine_start", now, 2.0, 1.0);
            }
        }
        let mut firing = false;
        if let (Some(pilot), Some(stick)) = (pilot, stick)
            && stick.fire
            && !(grounded && was_grounded && flight.speed < 0.05)
        {
            firing = true;
            let aim = rules::forward(flight.yaw, flight.pitch);
            let from: [f64; 3] =
                std::array::from_fn(|i| now[i] + aim[i] * 9.5 + if i == 1 { 1.75 } else { 0.0 });
            if age % 2 == 0 {
                self.gun(host, jet, pilot, from, aim);
            }
        }

        let rest = grounded && flight.speed < 0.3;
        let (seeker, target) = self.fight(host, jet, pilot, stick.unwrap_or_default(), is_pose, got, rest);
        let (rack, flared, hunted) = {
            let s = lock(&self.server);
            let Some(j) = s.jets.get(&jet) else { return };
            (j.rack, j.flared, j.age < j.hunted)
        };
        if hunted && age % 8 == 0 && let Some(level) = level {
            self.sound(host, level, pilot, "mobile_fighters:missile_warning", now, 1.0, 1.3);
        }

        let moving = flight.speed > 0.0 || flight.throttle > 0.0;
        if (moving || pilot.is_some() || age % 40 == 0) && let Some(channel) = self.panel.get() {
            let panel = Panel {
                    entity: jet.id(),
                    throttle: flight.throttle as f32,
                    speed: flight.speed as f32,
                    roll: flight.roll,
                    burner,
                    armed: flight.armed,
                    gear,
                    stalling: flight.stalling(),
                    at: now,
                    yaw: flight.yaw,
                    pitch: nose,
                    guided,
                    pull_up,
                    damage: damage as f32,
                    tick: age.min(u32::MAX - 1),
                    mine: false,
                    missiles: rack.missiles,
                    salvos: rack.salvos,
                    flared,
                    smoke: stick.map_or(0, |k| k.smoke),
                    lock: seeker,
                    target,
                    hunted,
                    grounded,
                    lean,
                    firing,
            };
            let _ = channel.send_tracking_entity(host, jet, false, &panel);
            if let Some(player) = pilot.and_then(|p| host.living(p)).and_then(|l| l.player(host)) {
                let _ = channel.send(host, player, &Panel { mine: true, ..panel });
            }
        }
    }

    /// The seat turns and pitches with the jet. The pilot's client goes by the jet's last panel:
    /// the game's own angles for it go the long way round at the top of a loop.
    fn rider_position(&self, host: &dyn Host, event: &mut RiderPositionEvent) -> Option<[f64; 3]> {
        let at = event.vehicle.position(host)?;
        let [yaw, pitch] = event.vehicle.rotation(host)?;
        let served = lock(&self.server).jets.contains_key(&event.vehicle);
        let told = lock(&self.client).attitude(event.vehicle.id(), 1.0).map(|t| t.angles(yaw)).map(|a| [a[0], a[1]]);
        let [yaw, pitch] = told.filter(|_| !served).unwrap_or([yaw, pitch]);
        Some(seat(at, yaw, pitch))
    }

    /// A player's own hit packs an empty jet back into its item; shots and blasts bounce off.
    fn general_entity_hurt(&self, event: &mut GeneralEntityHurtEvent<'_>) {
        let Some(jet) = event.subject.with_view(|v| v.handle()) else {
            return;
        };
        let causing = event.source.causing;
        if event.source.direct != causing {
            return;
        }
        let host = event.subject.host();
        let attacker = EntityRef::new(jet.epoch(), causing as u32);
        let Some(player) = host.living(attacker).and_then(|l| l.player(host)) else {
            return;
        };
        if pilot_of(host, jet).is_some() {
            return;
        }
        event.accepted = true;
        lock(&self.server).jets.remove(&jet);
        pack(host, jet, player);
    }
}

/// Draws the jet about its own ground point.
fn draw_jet(
    draw: &mut dyn BlockEntityDrawContext,
    quads: &[model::Quad],
    now: &Panel,
    [spin, down]: [f32; 2],
    turn: Turn,
    age: f32,
) {
    // All of it about the jet's middle, so that it goes over the top without a jump.
    let [yaw, pitch, roll] = turn.angles(0.0);
    let middle = [0.0, hitbox::AXIS as f32, 0.0];
    draw.rotate_about([0.0, 1.0, 0.0], -yaw, middle);
    draw.rotate_about([1.0, 0.0, 0.0], pitch, middle);
    draw.rotate_about([0.0, 0.0, 1.0], roll, middle);
    let running = now.throttle >= 0.03;
    for q in quads {
        let tint = match q.part {
            model::Part::Glow if !running => 0x26282C,
            model::Part::Glow if now.burner => 0xFFF2D0,
            model::Part::Glow => 0xFFA848,
            _ => q.tint,
        };
        draw.unlit(q.part == model::Part::Glow && running);
        draw.quad(TEXTURE, q.corners, q.uv, tint);
    }
    draw.unlit(false);
    if down > 0.0 {
        for q in model::gear(spin, down) {
            draw.quad(TEXTURE, q.corners, q.uv, q.tint);
        }
    }
    draw.unlit(true);
    for q in model::flames(now.throttle, now.burner, age) {
        draw.quad(TEXTURE, q.corners, q.uv, q.tint);
    }
    draw.unlit(false);
}

struct FireballRenderer;

impl EntityRenderer for FireballRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        draw.unlit(true);
        for q in model::burst(&effects::balls(entity.id, entity.age)) {
            draw.quad(TEXTURE, q.corners, q.uv, q.tint);
        }
        draw.unlit(false);
        Ok(())
    }
}

struct MissileRenderer;

impl EntityRenderer for MissileRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        draw.rotate_about([0.0, 1.0, 0.0], -entity.yaw, [0.0; 3]);
        draw.rotate_about([1.0, 0.0, 0.0], entity.pitch, [0.0; 3]);
        for q in model::missile(entity.age) {
            draw.unlit(q.part == model::Part::Flame);
            draw.quad(TEXTURE, q.corners, q.uv, q.tint);
        }
        draw.unlit(false);
        Ok(())
    }
}

/// Flies after its target, or straight on, and goes off at what it meets.
struct MissilePart {
    server: Arc<Mutex<ServerState>>,
    blast: Arc<OnceLock<ToClient<Blast>>>,
}

impl MissilePart {
    fn burst(&self, host: &mut dyn ServerHost, me: EntityRef, shot: Shot, at: [f64; 3], hit: Option<EntityRef>) {
        let Some(level) = me.level(host) else { return };
        if let Some(hit) = hit {
            if is_jet(host, hit) {
                if let Some(j) = lock(&self.server).jets.get_mut(&hit) {
                    j.struck += 55.0;
                }
            } else {
                // The missile's own damage type, or vanilla's nearest.
                for kind in ["mobile_fighters:missile", "minecraft:mob_projectile"] {
                    if hit.hurt(host, kind, 34.0, Some(me), Some(shot.pilot)) == Some(true) {
                        break;
                    }
                }
            }
        }
        if let Some(channel) = self.blast.get() {
            let blast = Blast { jet: me.id(), at, go: [0.0; 3], size: 0.4 };
            let _ = channel.send_tracking_entity(host, me, false, &blast);
            if let Some(player) = host.living(shot.pilot).and_then(|l| l.player(host)) {
                let _ = channel.send(host, player, &blast);
            }
        }
        lock(&self.server).booms.push((level, at, 5.0));
        let _ = level.play_sound(host, "mobile_fighters:explosion_far", at, SoundSource::Neutral, 8.0, 1.2, None);
        let _ = me.discard(host);
    }
}

#[mod_api::sunrise_part]
impl EntityPart for MissilePart {
    fn general_entity_tick(&self, event: &mut GeneralEntityTickEvent<'_>) {
        let Some((me, at)) = event.subject.with_view(|v| (v.handle(), v.position())) else { return };
        let host = event.subject.host();
        let shot = lock(&self.server).shots.remove(&me);
        // One without orders is left over from before.
        let (Some(mut shot), Some(level)) = (shot, me.level(host)) else {
            let _ = me.discard(host);
            return;
        };
        shot.age += 1;
        let mut aim = None;
        if let Some(t) = shot.target {
            aim = t.position(host).filter(|_| t.level(host) == Some(level));
            let jet = is_jet(host, t);
            if let Some(p) = &mut aim {
                p[1] += if jet { hitbox::AXIS } else { 0.9 };
            }
            if let Some(j) = lock(&self.server).jets.get_mut(&t) {
                j.hunted = j.age + 4;
                if j.age < j.drawing && let Some(p) = aim.take() {
                    // After the flares instead, which fall behind.
                    let ahead = rules::forward(j.flight.yaw, 0.0);
                    shot.lure = Some([p[0] - ahead[0] * 18.0, p[1] - 28.0, p[2] - ahead[2] * 18.0]);
                }
            }
            if aim.is_none() {
                shot.target = None;
            }
        }
        // It drops clear of the bay, then its motor takes it up to speed.
        let speed = shot.go.iter().map(|v| v * v).sum::<f64>().sqrt();
        let faster = if shot.age < 40 { (speed + 0.35).max(4.5) } else { speed };
        shot.go = shot.go.map(|v| v / speed.max(1.0e-6) * faster);
        if let Some(p) = aim.filter(|_| shot.age > 2).or(shot.lure) {
            shot.go = arms::steer(shot.go, std::array::from_fn(|i| p[i] - at[i]), arms::TURNS);
        }
        let mut to: [f64; 3] = std::array::from_fn(|i| at[i] + shot.go[i]);
        let mut wall = false;
        if let Ok(ClipOutcome::Hit(h)) = level.clip(host, at, to, ClipBlock::Collider, ClipFluid::None, CollisionContext::Entity(me)) {
            (to, wall) = (h.location, true);
        }
        let hit = level
            .ray_trace_entities(host, at, to, 0.6, Some(me))
            .and_then(|hits| {
                hits.into_iter().find(|h| {
                    h.entity != shot.jet && h.entity != shot.pilot && (is_jet(host, h.entity) || host.living(h.entity).is_some())
                })
            });
        if let Some(h) = hit {
            self.burst(host, me, shot, h.location, Some(h.entity));
            return;
        }
        if let Some(p) = aim.or(shot.lure) {
            let (near, far) = arms::passes(at, std::array::from_fn(|i| to[i] - at[i]), p);
            if far < arms::NEAR * if aim.is_some() { 1.0 } else { 2.5 } {
                self.burst(host, me, shot, near, shot.target);
                return;
            }
        }
        if wall || shot.age > arms::BURNS {
            // From just this side of the wall, where its blast opens out.
            let long = faster.max(1.0e-6);
            let to = std::array::from_fn(|i| to[i] - shot.go[i] / long * 0.4);
            self.burst(host, me, shot, to, None);
            return;
        }
        let block = to.map(|v| v.floor() as i32);
        if !level.is_loaded(host, [block[0], 64, block[2]]) || me.set_pos(host, to).is_err() {
            let _ = me.discard(host);
            return;
        }
        let [yaw, pitch] = arms::angles(shot.go);
        let _ = me.set_rotation(host, yaw, pitch);
        let _ = me.set_delta_movement(host, shot.go);
        lock(&self.server).shots.insert(me, shot);
    }
}

/// Burns out and is gone.
#[derive(Default)]
struct FireballPart {
    ages: Mutex<HashMap<EntityRef, u32>>,
}

#[mod_api::sunrise_part]
impl EntityPart for FireballPart {
    fn general_entity_tick(&self, event: &mut GeneralEntityTickEvent<'_>) {
        let Some(me) = event.subject.with_view(|v| v.handle()) else { return };
        let mut ages = lock(&self.ages);
        let age = ages.entry(me).or_insert(0);
        *age += 1;
        if *age >= effects::LASTS {
            ages.remove(&me);
            drop(ages);
            let _ = me.discard(event.subject.host());
        }
    }
}

struct JetRenderer {
    quads: Vec<model::Quad>,
    client: Arc<Mutex<ClientState>>,
}

impl EntityRenderer for JetRenderer {
    fn submit(
        &self,
        entity: &EntityRenderState,
        draw: &mut dyn BlockEntityDrawContext,
    ) -> Result<(), String> {
        let (now, turn, wheels) = {
            let c = lock(&self.client);
            // The pilot's own is drawn about the pilot.
            if c.riding == Some(entity.id) && c.drew.is_some_and(|t| c.ticks.wrapping_sub(t) <= 1) {
                return Ok(());
            }
            let parked = Panel { gear: true, ..Panel::default() };
            (
                c.panels.get(&entity.id).map_or(parked, |p| p.1),
                c.attitude(entity.id, entity.partial).unwrap_or(Turn::new(entity.yaw, entity.pitch, 0.0)),
                c.wheels.get(&entity.id).copied().unwrap_or([0.0, 1.0]),
            )
        };
        draw_jet(draw, &self.quads, &now, wheels, turn, entity.age);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprint_steps_the_mode_once_a_press_but_not_from_the_stick() {
        let mut c = ClientState::default();
        let tick = |c: &mut ClientState, sprint, up| {
            c.keys.sprint = sprint;
            c.vector = [0.0, up];
            c.sprint_key(false);
            c.mode
        };
        assert_eq!(tick(&mut c, true, 0.0), 2);
        assert_eq!(tick(&mut c, true, 0.0), 2);
        assert_eq!(tick(&mut c, false, 0.0), 2);
        assert_eq!(tick(&mut c, true, 0.0), 3, "with the radar");
        tick(&mut c, false, 0.0);
        assert_eq!(tick(&mut c, true, 0.0), 0);
        tick(&mut c, false, 0.0);
        c.layout = Some(ui::Layout::read(Some("{\"sprint_with_joystick\":true}")));
        assert_eq!(tick(&mut c, true, 1.0), 0, "the stick pushed past its edge");
        assert_eq!(tick(&mut c, true, 0.0), 0, "and coming back from it");
    }

    #[test]
    fn the_speed_button_works_at_full_stick() {
        let mut c = ClientState { layout: Some(ui::Layout::read(None)), ..Default::default() };
        c.vector = [0.0, 1.0];
        c.keys.sprint = true;
        c.sprint_key(false);
        assert_eq!(c.mode, 2);
    }

    #[test]
    fn a_crash_is_seen_however_many_missiles_went_off_before() {
        let mut c = ClientState::default();
        for id in 0..12 {
            c.boom(Blast { jet: id, size: 0.4, ..Blast::default() });
        }
        c.boom(Blast { jet: 50, size: 1.2, ..Blast::default() });
        c.boom(Blast { jet: 50, size: 1.2, ..Blast::default() });
        for id in 60..80 {
            c.boom(Blast { jet: id, size: 0.4, ..Blast::default() });
        }
        assert_eq!(c.blasts.iter().filter(|b| b.0.jet == 50).count(), 1);
        assert!(c.blasts.len() <= 8);
    }

    #[test]
    fn nothing_pressed_in_the_last_flight_goes_off_in_the_next() {
        let last = Stick { drag: [90.0, -90.0], launch: true, flare: true, ..Default::default() };
        let next = Stick { fresh: true, ..Default::default() }.after(Some(last));
        assert!(next.drag == [0.0; 2] && !next.launch && !next.flare);
        let same = Stick::default().after(Some(last));
        assert!(same.launch && same.drag == last.drag, "but within a flight no press is lost");
    }

    #[test]
    fn a_fireball_in_sight_counts_once_heard_of_or_not() {
        let mut c = ClientState::default();
        c.notice(5, [0.0, 64.0, 0.0]);
        c.notice(5, [0.0, 64.0, 0.0]);
        assert_eq!(c.blasts.len(), 1);
        c.blasts.clear();
        c.notice(5, [0.0, 64.0, 0.0]);
        assert!(c.blasts.is_empty(), "burnt out");
        c.blasts.push((Blast { jet: 7, at: [50.0, 65.0, 0.0], size: 1.2, ..Blast::default() }, 3));
        c.notice(8, [50.0, 64.0, 0.0]);
        assert_eq!(c.blasts.len(), 1, "the one heard of");
    }

    #[test]
    fn a_jet_the_game_hides_stays_flown_until_the_server_says_otherwise() {
        let mut c = ClientState::default();
        let panel = |tick, mine| Panel { entity: 9, tick, mine, ..Panel::default() };
        let tick = |c: &mut ClientState, ridden, seen| {
            c.riding = c.settle(ridden, |_| seen);
            (c.riding, c.bridged)
        };
        c.hear(panel(1, true));
        c.hear(panel(1, false));
        assert_eq!(tick(&mut c, None, false), (None, false), "never boarded here");
        assert_eq!(tick(&mut c, Some(9), true), (Some(9), false));
        c.hear(panel(2, true));
        assert_eq!(tick(&mut c, None, false), (Some(9), true), "hidden: carried on");
        for _ in 0..50 {
            assert_eq!(tick(&mut c, None, false), (Some(9), true), "a slow server");
        }
        c.hear(panel(3, false));
        c.hear(panel(3, true));
        assert_eq!((c.panels[&9].0.tick, c.panels[&9].1.tick), (2, 3));
        assert_eq!(tick(&mut c, Some(9), true), (Some(9), false), "back in sight");
        assert_eq!(tick(&mut c, None, true), (None, false), "got out of a jet in sight");
        c.hear(panel(4, true));
        tick(&mut c, Some(9), true);
        tick(&mut c, None, false);
        c.hear(panel(u32::MAX, false));
        assert_eq!(tick(&mut c, None, false), (None, false), "wrecked");
        c.hear(panel(5, true));
        tick(&mut c, Some(9), true);
        assert_eq!((0..200).filter(|_| tick(&mut c, None, false).1).count(), 99, "silence ends it");
    }

    #[test]
    fn a_loop_and_a_roll_are_drawn_the_short_way() {
        let mut c = ClientState::default();
        let at = |yaw, pitch, roll| Panel { yaw, pitch, roll, ..Panel::default() };
        let draw = |c: &mut ClientState, a: Panel, b: Panel| {
            c.drawn.insert(1, (a.turn(), b.turn()));
        };
        draw(&mut c, at(0.0, 0.0, 175.0), at(0.0, 0.0, -175.0));
        assert!((c.attitude(1, 0.5).unwrap().angles(0.0)[2].abs() - 180.0).abs() < 0.01);
        // Over the top the game's angles jump half way round. The nose does not.
        draw(&mut c, at(0.0, -88.0, 0.0), at(180.0, -88.0, 180.0));
        let nose = c.attitude(1, 0.5).unwrap().apply([0.0, 0.0, 1.0]);
        assert!(nose[1] > 0.9999, "{nose:?}");
    }

    #[test]
    fn a_drag_is_what_moved_the_held_view_and_none_is_lost_on_the_way() {
        let mut c = ClientState::default();
        assert_eq!(c.drag([30.0, 5.0]), [0.0; 2], "climbing in");
        c.held = Some([179.0, 0.0]);
        assert_eq!(c.drag([-176.0, -4.0]), [5.0, -4.0]);
        let one = Stick { drag: [3.0, -2.0], ..Stick::default() };
        let two = Stick { drag: [1.0, -1.0], fire: true, ..Stick::default() }.after(Some(one));
        assert!(two.fire && two.drag == [4.0, -3.0]);
        assert_eq!(Stick { drag: [f32::NAN, 1.0e9], ..one }.after(None).drag, [0.0, 180.0]);
    }

    #[test]
    fn the_camera_comes_round_after_the_jet() {
        let mut c = ClientState::default();
        c.riding = Some(1);
        c.panels.insert(1, (Panel::default(), Panel { roll: 90.0, ..Panel::default() }));
        c.follow();
        assert_eq!(c.camera.unwrap().1.angles(0.0)[2].round(), 90.0, "at once on boarding");
        let roll = |c: &ClientState| c.camera.unwrap().1.angles(0.0)[2];
        c.own = Some(Own::default());
        c.fly([0.0; 2], 0.33, 1.0);
        assert!((40.0..75.0).contains(&roll(&c)), "{}", roll(&c));
        (0..15).for_each(|_| c.fly([0.0; 2], 0.33, 1.0));
        assert!(roll(&c).abs() < 1.0);
    }

    /// A jet in the air under this client's own hands.
    fn aloft(mode: u8, speed: f32) -> ClientState {
        let mut c = ClientState { riding: Some(1), mode, held: Some([0.0; 2]), ..Default::default() };
        c.panels.insert(1, (Panel::default(), Panel { entity: 1, speed, throttle: 1.0, ..Panel::default() }));
        c
    }

    #[test]
    fn the_jet_goes_with_the_finger_in_the_same_frame_and_needs_no_server() {
        for mode in 0..4 {
            let mut c = aloft(mode, rules::tuning(mode).dry as f32);
            // A flick of 5 degrees up and 6 aside, seen at 60 frames a second, with no word from the server.
            let full = [5.0 * feel::PULL, 6.0 * feel::TWIST];
            let mut look = [0.0f32; 2];
            let mut seen = Vec::new();
            for n in 0..12 {
                if n < 2 {
                    look = [look[0] + 3.0, look[1] - 2.5];
                }
                c.frame(look, 1.0 / 3.0, 1.0);
                let nose = c.attitude(1, 1.0).unwrap();
                seen.push(nose.off(Turn::default()));
                if n % 3 == 2 {
                    c.catch_up(look);
                }
            }
            let whole = full[0].hypot(full[1]);
            println!("FRAMES mode {mode}: {:?} of {whole:.0}", seen.iter().map(|v| v.round()).collect::<Vec<_>>());
            assert!(seen[0] > 1.5, "in the first frame: {seen:?}");
            assert!(seen[3] > whole * 0.8, "all but there after four frames, 0.07 s: {seen:?}");
            assert!(seen[11] < whole * 1.25, "and no further: {seen:?}");
            assert!((c.dragged[0] - 6.0).abs() < 0.01 && (c.dragged[1] + 5.0).abs() < 0.01, "the server hears of all of it");
        }
    }

    #[test]
    fn it_flies_the_same_at_any_frame_rate_and_with_no_frames_at_all() {
        let end = |per_tick: u32| {
            let mut c = aloft(1, 2.4);
            c.vector = [-1.0, 0.0];
            let mut look = [0.0f32; 2];
            for t in 0..20 {
                for _ in 0..per_tick {
                    look[1] -= 3.0 / per_tick as f32;
                    c.frame(look, 1.0 / per_tick as f32, 1.0);
                }
                if per_tick == 0 {
                    look[1] -= 3.0;
                }
                c.catch_up(look);
                if t == 9 {
                    c.vector = [0.0; 2];
                }
            }
            (c.own.unwrap().turn, c.ahead)
        };
        let base = end(6).0;
        for rate in [1, 2, 3] {
            assert!(base.off(end(rate).0) < 14.0, "{rate} frames a tick: {}", base.off(end(rate).0));
        }
        assert!(end(0).0.off(Turn::default()) > 20.0, "it turns with no frames too");
        // Paused: frames and no ticks.
        let mut c = aloft(1, 2.4);
        c.vector = [-1.0, 0.0];
        for _ in 0..600 {
            c.frame([0.0; 2], 0.33, 1.0);
        }
        assert!(c.ahead <= 4.0);
    }

    #[test]
    fn leaving_and_meeting_the_ground_the_jet_does_not_jump() {
        let mut c = aloft(1, 1.4);
        let panel = |c: &mut ClientState, tick, grounded, pitch| {
            c.hear(Panel { entity: 1, tick, grounded, pitch, speed: 1.4, ..Panel::default() });
            c.glide();
            c.follow();
        };
        panel(&mut c, 1, true, 0.0);
        c.frame([0.0, -5.0], 0.5, 1.0);
        assert!(c.own.is_none() && c.runway < -7.0);
        panel(&mut c, 2, false, -2.0);
        c.frame([0.0, -5.0], 0.1, 1.0);
        assert!(c.attitude(1, 1.0).unwrap().off(Turn::new(0.0, -2.0, 0.0)) < 3.0);
        for _ in 0..20 {
            c.catch_up([0.0, -5.0]);
        }
        let pitch = c.own.unwrap().turn.angles(0.0)[1];
        assert!((pitch + 8.0).abs() < 1.0, "the rest of the pull goes on: {pitch}");
        let was = c.attitude(1, 1.0).unwrap();
        panel(&mut c, 3, true, 0.0);
        c.frame([0.0, -5.0], 0.1, 0.0);
        assert!(c.own.is_none() && c.attitude(1, 0.0).unwrap().off(was) < 1.0);
    }

    #[test]
    fn the_drawn_jet_never_steps_back_however_unevenly_the_panels_come() {
        let mut c = ClientState::default();
        let (mut sent, mut rolled) = (0u32, Vec::new());
        let mut last = 6.0;
        // Rolling 6 degrees a tick, with ticks that bring two panels, one, or none.
        for come in [1, 1, 0, 2, 1, 0, 2, 1, 1, 0, 2, 0, 2, 1, 1] {
            for _ in 0..come {
                sent += 1;
                c.hear(Panel { entity: 1, tick: sent, roll: sent as f32 * 6.0, ..Panel::default() });
            }
            c.glide();
            for part in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let roll = c.attitude(1, part).unwrap().angles(0.0)[2];
                assert!(roll >= last - 0.01, "back from {last} to {roll}");
                assert!(roll - last < 2.2, "a jump from {last} to {roll}");
                last = roll;
                rolled.push(roll);
            }
        }
        assert!(last > 70.0, "{rolled:?}");
    }

    #[test]
    fn the_views_go_round_and_the_steady_ones_let_the_jet_do_the_moving() {
        let mut c = ClientState::default();
        c.riding = Some(1);
        let set = |c: &mut ClientState, yaw, pitch, roll| {
            c.panels.insert(1, (Panel::default(), Panel { yaw, pitch, roll, ..Panel::default() }));
            c.glide();
            c.follow();
        };
        set(&mut c, 30.0, 0.0, 0.0);
        let names: Vec<_> = (0..4).map(|_| { c.next_view(); VIEWS[c.view].name }).collect();
        assert_eq!(names, ["FAR", "STEADY CHASE", "STEADY FAR", "CHASE"]);
        (0..2).for_each(|_| c.next_view());
        set(&mut c, 30.0, 0.0, 0.0);
        // A barrel roll and a loop: the camera does not turn.
        for i in 0..90 {
            let turn = Turn::new(30.0, 0.0, 0.0).pull(-4.0 * i as f32, 0.0);
            let [y, p, r] = turn.angles(30.0);
            set(&mut c, y, p, r);
            let [yaw, pitch, roll] = c.camera.unwrap().1.angles(0.0);
            assert!((yaw - 30.0).abs() < 0.5 && pitch == 4.0 && roll.abs() < 0.01, "{i}: {yaw} {pitch} {roll}");
        }
        for i in 0..40 {
            set(&mut c, 30.0, 0.0, i as f32 * 9.0);
        }
        assert!(c.camera.unwrap().1.angles(0.0)[2].abs() < 0.01);
        // It comes round after a real turn.
        (0..60).for_each(|_| set(&mut c, 120.0, 0.0, 60.0));
        assert!((c.camera.unwrap().1.angles(0.0)[0] - 120.0).abs() < 2.0);
    }
}
