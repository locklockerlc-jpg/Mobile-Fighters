//! Mobile Fighters: jets to board and fly, made for a phone's touch screen. The flight model, the
//! shape, the paint (tools/paint.py) and the sounds (tools/sounds.py) are all this mod's own.
//!
//! The pilot's own client flies the jet, at every frame, and tells the server each tick where it
//! has it. The server keeps what is everyone's: the hull, the weapons, and a jet nobody flies.
mod aim;
mod arms;
mod brush;
mod camera;
mod colors;
mod craft;
mod desk;
mod effects;
mod f16;
mod feel;
mod hitbox;
mod kit;
mod land;
mod looks;
mod model;
mod pilot;
mod radar;
mod rules;
mod seen;
mod show;
mod sr71;
mod strike;
mod su57;
mod turn;
mod ui;
mod voice;
mod warhead;

use craft::Craft;
use mod_api::*;
use rules::{Controls, Flight};
use std::collections::{HashMap, HashSet};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use turn::Turn;

/// The fireball a lost jet leaves: an entity, so that it is drawn as the jet is.
const FIREBALL: &str = "mobile_fighters:fireball";
const MISSILE: &str = "mobile_fighters:missile";
const MOD: &str = "mobile_fighters";
/// The F-22's sheet, which has the plain colours that missiles, parachutes and fireballs are painted with.
const TEXTURE: &str = "mobile_fighters:entity/fighter";
/// Ticks without word from the pilot's client before the stick is taken as let go.
const STALE: u32 = 20;
/// What stops at the jet's skin.
const SHOTS: [&str; 5] = [
    "minecraft:arrow",
    "minecraft:spectral_arrow",
    "minecraft:snowball",
    "minecraft:small_fireball",
    "minecraft:egg",
];

/// Whether this is a phone, flown by touch. A PC has a mouse, and a key for everything.
fn phone() -> bool {
    cfg!(target_os = "android")
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Pilot's client to server, each tick while flying.
#[derive(Clone, Copy, Debug, Default, PartialEq, Wire)]
struct Stick {
    /// The jet it is for: what the last one was told counts for no other.
    jet: u32,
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
    /// Which word it is, for the server to say how far it has heard.
    n: u32,
    /// The jet as this client has flown it. Without it the server flies by the stick.
    flown: Option<Flown>,
}

/// Where the pilot's client has the jet, and what became of it since its last word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Wire)]
struct Flown {
    at: [f64; 3],
    /// How it goes, in blocks a tick.
    go: [f64; 3],
    /// Yaw, pitch and roll, and how far the nose is off that for a climb it is given.
    facing: [f32; 3],
    lean: f32,
    throttle: f32,
    speed: f64,
    burner: bool,
    armed: bool,
    grounded: bool,
    guided: bool,
    /// The brake parachutes are out.
    chutes: bool,
    /// The hardest blow, a wing that caught on something, and water under it.
    blow: f32,
    scraped: bool,
    splashed: bool,
    /// The last of the server's own moves of the jet that this client has taken in.
    moved: u8,
    /// Missiles and salvos this client has let go, counted on from the server's own count.
    fired: [u8; 2],
}

impl Flown {
    fn sound(&self) -> bool {
        self.at.iter().chain(&self.go).chain([&self.speed]).all(|v| v.is_finite())
            && self.facing.iter().chain([&self.lean, &self.throttle, &self.blow]).all(|v| v.is_finite())
    }
}

impl Stick {
    /// Takes the place of `last`, of which no drag may be lost.
    fn after(mut self, last: Option<Stick>) -> Self {
        let last = last.filter(|l| !self.fresh && l.jet == self.jet);
        let before = last.map_or([0.0; 2], |l| l.drag);
        self.drag = std::array::from_fn(|i| {
            let sum = self.drag[i] + before[i];
            if sum.is_finite() { sum.clamp(-180.0, 180.0) } else { 0.0 }
        });
        self.launch |= last.is_some_and(|l| l.launch);
        self.flare |= last.is_some_and(|l| l.flare);
        if let (Some(now), Some(was)) = (&mut self.flown, last.and_then(|l| l.flown)) {
            now.blow = now.blow.max(was.blow);
            now.scraped |= was.scraped;
            now.splashed |= was.splashed;
        }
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
/// No jet reaches further than this from its middle, with a player's arm.
const LONGEST: f64 = 23.0;
const LEEWAY: f64 = 1.5;

/// Server to those near: a jet, or a missile, went up here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Wire)]
struct Blast {
    jet: u32,
    at: [f64; 3],
    /// How it was moving.
    go: [f64; 3],
    /// 1 and more for a jet. Without one it is only dust, of a building that comes down.
    size: f32,
    /// How much of what stood there goes up as dust, 0 to 1.
    dust: f32,
}
/// How far off that is told.
const TOLD: f64 = 400.0;
/// How far from where the pilot saw it a missile of theirs may have gone off, and the ticks until word
/// of that is taken for another's.
const GUESSED: f64 = 16.0;
const GUESSES: u32 = 200;

/// Server to a pilot, each tick: a missile that is after them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Wire)]
struct Hunter {
    missile: u32,
    /// The kind of jet it came from, and which of its missiles it is.
    craft: Craft,
    n: u8,
    /// Where it is, seen from the pilot's jet. At their speed its own place would be old news by far.
    off: [f64; 3],
    go: [f64; 3],
}
/// Ticks without word of one until it is gone.
const LOST: u32 = 6;

/// The same as the pilot sees it.
#[derive(Clone, Copy, Debug)]
struct Chaser {
    told: Hunter,
    /// Where it was drawn last tick, and is in this one.
    off: [[f64; 3]; 2],
    age: u32,
    quiet: u32,
}

impl Chaser {
    fn from(&self, jet: [f64; 3], partial: f64) -> [f64; 3] {
        brush::add(jet, brush::mix(self.off[0], self.off[1], partial), 1.0)
    }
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
    craft: Craft,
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
    /// Salvos fired in all, so that each is seen once, and missiles, and the last of these.
    flared: u8,
    launched: u8,
    shot: u32,
    smoke: u8,
    /// How far the seeker is to a lock, 0 to 1, and on what.
    lock: f32,
    target: [f64; 3],
    mark: u32,
    /// A missile is after it.
    hunted: bool,
    /// On its wheels.
    grounded: bool,
    /// Degrees the nose is off the pilot's aim, for a climb the radar flies.
    lean: f32,
    firing: bool,
    /// The brake parachutes are out.
    chutes: bool,
    /// How far the laser is on the way to its next shot, 0 to 1, how often it has blinded a missile,
    /// so that each time is seen once, and where that was the last time.
    charge: f32,
    lasers: u8,
    beam: [f64; 3],
    /// How often the server has put the jet somewhere itself: the pilot's client goes there.
    moved: u8,
    /// The last word of its pilot's client that the server has heard.
    heard: u32,
}

/// Server to the pilot: how high the land ahead is, or will be where it has not come yet.
#[derive(Clone, Debug, Default, PartialEq, Wire)]
struct Ahead {
    jet: u32,
    from: [f64; 2],
    way: [f64; 2],
    apart: f64,
    /// `i16::MIN` where nobody can tell.
    heights: Vec<i16>,
}

impl Ahead {
    fn told(self) -> pilot::Told {
        let heights = self.heights.into_iter().map(|h| (h != i16::MIN).then_some(f64::from(h))).collect();
        pilot::Told { from: self.from, way: self.way, apart: self.apart, heights }
    }
}

/// Server to the pilot: pieces of the land far off, for the client to draw. Many in one message: a
/// client takes in about one of a mod's a frame, and word of a hit waits behind them all.
#[derive(Clone, Debug, Default, PartialEq, Wire)]
struct Lands {
    pieces: Vec<Afar>,
}
/// Ticks from one such message to the next, and the most pieces of one.
const SURVEYS: u32 = 4;
const PIECES: usize = 16;

/// A piece of the land far off.
#[derive(Clone, Debug, Default, PartialEq, Wire)]
struct Afar {
    jet: u32,
    size: u8,
    x: i32,
    z: i32,
    /// By spot, [`land::NONE`] where there is none.
    heights: Vec<i16>,
    waters: Vec<i16>,
    covers: Vec<u8>,
    seas: Vec<u8>,
}

impl Afar {
    fn new(jet: u32, tile: land::Tile, spots: &[Option<land::Spot>]) -> Self {
        let of = |f: fn(land::Spot) -> i16| spots.iter().map(|s| s.map_or(land::NONE, f)).collect();
        let look = |f: fn(land::Spot) -> u8| spots.iter().map(|s| s.map_or(0, f)).collect();
        Self {
            jet,
            size: tile.size,
            x: tile.x,
            z: tile.z,
            heights: of(|s| s.height),
            waters: of(|s| s.water),
            covers: look(|s| s.cover),
            seas: look(|s| s.sea),
        }
    }

    fn tile(&self) -> land::Tile {
        land::Tile { size: self.size, x: self.x, z: self.z }
    }

    fn sound(&self) -> bool {
        let n = (land::SIDE * land::SIDE) as usize;
        self.tile().sound() && self.heights.len() == n && self.waters.len() == n && self.covers.len() == n && self.seas.len() == n
    }

    fn spots(&self) -> impl Iterator<Item = Option<land::Spot>> {
        (0..self.heights.len()).map(|i| {
            let height = self.heights[i];
            (height != land::NONE).then(|| land::Spot { height, water: self.waters[i], cover: self.covers[i], sea: self.seas[i] })
        })
    }
}

/// Server to the pilot: one of [`voice::CUES`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Wire)]
struct Cue {
    which: u8,
    volume: f32,
    pitch: f32,
}

impl Cue {
    fn new(name: &str, volume: f32) -> Self {
        let which = voice::CUES.iter().position(|c| *c == name).unwrap_or(0) as u8;
        Self { which, volume, pitch: 1.0 }
    }
}

/// One jet on the server. Kept by entity id, so a reloaded jet starts at rest.
#[derive(Default)]
struct Jet {
    /// The world it is in, the only one whose tick knows of it.
    level: Option<LevelRef>,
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
    /// What the crosshair is on, on the ground, while a missile of its own is led there.
    spot: Option<[f64; 3]>,
    flared: u8,
    launched: u8,
    shot: u32,
    /// The age until which its flares draw missiles off, and until which it is warned of one.
    drawing: u32,
    hunted: u32,
    /// What missiles did to it since its last tick.
    struck: f64,
    /// How often its laser has blinded a missile, and where the last one was.
    lasers: u8,
    beam: [f64; 3],
    /// Its brake parachutes were out last tick.
    braked: bool,
    /// In the water.
    wet: bool,
    /// Where it was left last tick, how often it was found or put elsewhere, and how far the
    /// pilot's client may still take it.
    left: Option<[f64; 3]>,
    moved: u8,
    slack: f64,
    /// Its pilot's client flies it, and has heard for itself what that does.
    led: bool,
    /// The land its pilot has been shown.
    shown: HashSet<land::Tile>,
}

/// How big a blast a jet makes that comes in at `speed`.
fn blows(speed: f64) -> f32 {
    (1.0 + speed * 0.15).min(1.6) as f32
}

/// The first block on the way.
fn ground(host: &dyn Host, level: LevelRef, from: [f64; 3], to: [f64; 3], context: CollisionContext) -> Option<[f64; 3]> {
    match level.clip(host, from, to, ClipBlock::Collider, ClipFluid::None, context) {
        Ok(ClipOutcome::Hit(hit)) => Some(hit.location),
        _ => None,
    }
}

/// How far apart two places are.
fn far(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}
/// Words of the pilot's client on the way at once, and the ticks after which it speaks up all the same.
const WORDS: u32 = 3;
const SPEAKS_UP: u32 = 10;
/// Ticks without word for which a jet goes on as its pilot's client last had it.
const GOES_ON: u32 = 6;

impl Jet {
    fn new(flight: Flight) -> Self {
        Self { rack: arms::Rack::of(flight.craft), flight, ..Self::default() }
    }

    /// Goes by where its pilot's client has flown it, with the stick and the ticks since that came:
    /// how far that is from `at`. None for a jet the server flies.
    fn led(&mut self, stick: Option<(Stick, u32)>, at: [f64; 3]) -> Option<([f64; 3], Flown)> {
        let t = rules::tuning(self.flight.craft, self.flight.mode);
        let top = t.top().max(rules::LOW_SPEED) * 1.15 + 1.0;
        self.slack = (self.slack + top).min(top * 60.0);
        if self.left.take().is_some_and(|l| far(l, at) > 0.05) {
            // Something else moved it: its pilot has to go there too.
            self.moved = self.moved.wrapping_add(1);
        }
        self.led = false;
        let (stick, since) = stick?;
        let mut f = stick.flown.filter(Flown::sound)?;
        self.led = true;
        let new = since <= 1;
        if !new {
            (f.blow, f.scraped, f.splashed) = (0.0, false, false);
        }
        let mut by = [0.0; 3];
        if f.moved == self.moved {
            if new {
                by = std::array::from_fn(|i| f.at[i] - at[i]);
            } else if since < GOES_ON {
                by = f.go;
            }
        }
        let long = far(by, [0.0; 3]);
        if long > self.slack {
            // No jet gets about like that.
            (by, self.moved) = ([0.0; 3], self.moved.wrapping_add(1));
        } else {
            self.slack -= long;
        }
        let [yaw, pitch, roll] = f.facing;
        self.flight = Flight {
            throttle: f64::from(f.throttle).clamp(0.0, 1.0),
            speed: f.speed.clamp(0.0, top),
            yaw: rules::wrap(yaw),
            pitch: pitch.clamp(-90.0, 90.0),
            roll: rules::wrap(roll),
            burner: f.burner,
            armed: f.armed,
            down: f.grounded,
            chutes: f.chutes,
            mode: stick.mode,
            fall: 0.0,
            way: [0.0; 3],
            ..self.flight
        };
        Some((by, f))
    }
}

/// What became of a jet in a tick.
#[derive(Clone, Copy, Debug, Default)]
struct Went {
    now: [f64; 3],
    /// How it went, and how it would have.
    got: [f64; 3],
    want: [f64; 3],
    nose: f32,
    lean: f32,
    guided: bool,
    grounded: bool,
    blow: f64,
    scraped: bool,
    splashed: bool,
    /// Too fast for the game's own collisions, or too high up for any.
    free: bool,
}

/// A missile on its way.
#[derive(Clone, Copy, Debug)]
struct Shot {
    target: Option<EntityRef>,
    /// The flares it was drawn off to.
    lure: Option<[f64; 3]>,
    /// The place on the ground it goes for without a target.
    spot: Option<[f64; 3]>,
    go: [f64; 3],
    /// What the bay's throw still adds to that.
    kick: [f64; 3],
    age: u32,
    craft: Craft,
    /// Which of its jet's missiles it is.
    n: u8,
    jet: EntityRef,
    pilot: EntityRef,
    /// The jet it was last after: its pilot is told where it is.
    after: Option<EntityRef>,
}
/// How far a pilot can be from the jet they just got out of, at its fastest.
const ABOUT: f64 = 120.0;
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
    chutes: HashMap<EntityRef, Hanging>,
    shots: HashMap<EntityRef, Shot>,
    /// Explosions to come at the end of this tick, and how strong. Not at once: the game sweeps out
    /// what is gone when something explodes, and while it goes through its entities that ends it.
    booms: Vec<strike::Boom>,
    /// Buildings on their way down.
    ruins: Vec<strike::Ruin>,
    /// A missile is going off this very moment. Whoever sits in a jet has its hull about them.
    bursting: bool,
    /// The last panel, for a test's phone to read.
    #[cfg(test)]
    told: Option<Panel>,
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
    /// The world the player is in.
    world: Option<LevelRef>,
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
    /// By jet: how far its brake parachutes are open, 0 to 1.
    brakes: HashMap<u32, f32>,
    /// By jet: what its laser is on, and for how many ticks more.
    beams: HashMap<u32, ([f64; 3], u32)>,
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
    /// The jet this client flies.
    own: Option<Own>,
    /// The time up to which it is flown, in ticks.
    clock: f64,
    /// The finger pulls and rolls the jet itself, rather than the look it goes after.
    stunt: bool,
    /// The choices when last looked at: mode, controls, view and smoke, in here and as the game keeps them.
    agreed: Option<([u8; 4], [Option<u8>; 4])>,
    /// Nothing shakes the view.
    calm: bool,
    /// The jet speaks.
    speaks: bool,
    /// The land that has yet to come is drawn.
    lands: bool,
    crew: voice::Crew,
    /// How far the last bang still pushes the loops back.
    hush: f32,
    /// The finger's drag since the server was last told, for as long as that still flies.
    dragged: [f32; 2],
    /// The land ahead as the server foretells it.
    told: Option<pilot::Told>,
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
    /// By jet: how far its tail is swung for a pull, for a roll and for a turn of the nose, in degrees,
    /// last tick and now, and how it was turned.
    tails: HashMap<u32, ([[f32; 3]; 2], Turn)>,
    /// Which of the camera's views the pilot has.
    view: usize,
    /// The view's name still shows large for so many ticks.
    view_named: u32,
    camera: camera::Camera,
    /// The picture this frame is taken as.
    shot: Option<camera::Shot>,
    /// How much of a wider view the player's settings allow.
    widens: f32,
    /// The tick in which the pilot's jet was last drawn about the pilot.
    drew: Option<u32>,
    /// The places the game draws the pilot between, in this tick.
    body: Option<[[f64; 3]; 2]>,
    /// Ticks in the jet, for the icons to come up one by one.
    aboard: u32,
    /// How the player looked out before climbing in.
    looked: Option<CameraType>,
    /// The Sneak now held has done its work: it got the pilot out.
    spent: bool,
    /// Attack and Use, whether they are down and whether they went down since the last tick.
    held_keys: [bool; 2],
    pressed: [bool; 2],
    smoke: u8,
    /// The phone's buttons, read on boarding.
    layout: Option<ui::Layout>,
    /// A PC's mouse and keys, and what they are called there.
    desk: desk::Desk,
    names: Option<desk::Names>,
    /// How far the pilot looks round from where the jet goes, to the right and down, in degrees.
    orbit: [f32; 2],
    /// Up and down are the other way about.
    inverts: bool,
    /// Ticks the key that gets the pilot out has been held in the air.
    leaving: u32,
    /// The smoke to go back to when a key turns it on, what a key has just changed, and the ticks
    /// that still shows.
    colour: u8,
    changed: (&'static str, u32),
    /// This mod has hidden the game's own HUD, and with it the phone's own pictures.
    hidden: bool,
    /// The player asked the flight menu for the bag: let it open.
    bag: bool,
    /// The flight menu's size when last drawn.
    menu: [f32; 2],
    contacts: Vec<([f64; 3], ui::Contact)>,
    /// Flares burning: where, how they fall, and their age.
    flares: Vec<([f64; 3], [f64; 3], u32)>,
    /// Pairs gone of the salvos on their way out, by jet.
    salvos: HashMap<u32, u32>,
    /// What the crosshair is on, on the ground: where a missile goes that has nothing to home on.
    spot: Option<[f64; 3]>,
    /// Everyone's missiles by their entity: which jet's each is, and which of its.
    makes: Vec<(u32, Craft, u8)>,
    /// Dust of buildings that come down, heard of since the last tick.
    dust: Vec<Blast>,
    /// Where the pilot's own missiles went off as they see it, and when: the server tells of it later.
    guessed: Vec<([f64; 3], u32)>,
    /// The pilot's own missiles, and the server's of the same, which are not shown to them.
    darts: Vec<arms::Dart>,
    mirrored: Vec<u32>,
    /// Missiles that are after the pilot.
    chasers: Vec<Chaser>,
    serial: u32,
    /// Words sent to the server, and the ticks since the last.
    said: u32,
    quiet: u32,
    after: Option<Aftermath>,
    /// The cannon, and getting out: held at any time since the last word.
    asks: [bool; 2],
    /// By missile: where it was last tick, and is in this one.
    trails: HashMap<u32, [[f64; 3]; 2]>,
    /// The land beyond the loaded world, and the chunks the game draws.
    far: land::Far,
    there: HashMap<(i32, i32), land::Shown>,
    /// The light on the pilot's own jet, as it was last drawn.
    light: u32,
    /// Its colours, and which load of the game's pictures and which world they were taken from.
    palette: colors::Palette,
    painted: Option<(u64, LevelRef)>,
}

/// The pilot's own jet as this client flies it: nothing it does waits for the server.
#[derive(Clone, Copy, Debug, Default)]
struct Own {
    pilot: pilot::Pilot,
    /// The last of the server's own moves of it that was taken in.
    moved: u8,
    /// What of the server's last panel is the server's to say.
    told: Panel,
    /// About to fly into something.
    pull_up: bool,
    /// Missiles and salvos let go in all, and the ticks until the next missile may go.
    fired: [u8; 2],
    pause: u32,
    /// Its end has been shown, and the word that told the server of it.
    ended: bool,
    told_end: Option<u32>,
}

impl Own {
    /// Takes over the jet as the server's panel has it.
    fn from(p: &Panel) -> Self {
        let flight = Flight {
            craft: p.craft,
            throttle: p.throttle.into(),
            speed: p.speed.into(),
            yaw: p.yaw,
            pitch: p.pitch,
            roll: p.roll,
            burner: p.burner,
            armed: p.armed,
            down: p.grounded,
            ..Flight::default()
        };
        Self { pilot: pilot::Pilot::new(p.at, flight, p.grounded), moved: p.moved, told: *p, pull_up: false, fired: [p.launched, p.flared], pause: 0, ended: false, told_end: None }
    }

    /// Missiles and salvos aboard: what the server says, less those it has yet to hear of.
    fn aboard(&self) -> [u8; 2] {
        let t = &self.told;
        [(t.missiles, 0, t.launched), (t.salvos, 1, t.flared)].map(|(n, i, known)| n.saturating_sub(self.fired[i].wrapping_sub(known)))
    }

    /// Lets go what is asked for, if it is aboard and the jet is not parked. What went.
    fn fire(&mut self, asked: [bool; 2]) -> [bool; 2] {
        let aboard = self.aboard();
        let rest = self.pilot.grounded && self.pilot.speed() < 0.3 || self.pilot.lost.is_some();
        self.pause = self.pause.saturating_sub(1);
        let ready = [self.pause == 0, true];
        let went = std::array::from_fn(|i| asked[i] && aboard[i] > 0 && ready[i] && !rest);
        for i in 0..2 {
            self.fired[i] = self.fired[i].wrapping_add(u8::from(went[i]));
        }
        if went[0] {
            self.pause = arms::PAUSE;
        }
        went
    }

    /// The instruments: this client's own, and the server's for the hull and the weapons.
    fn panel(&self) -> Panel {
        let (p, f) = (&self.pilot, &self.pilot.flight);
        let [yaw, pitch, roll] = p.drawn().angles(f.yaw);
        Panel {
            throttle: f.throttle as f32,
            speed: f.speed as f32,
            roll,
            burner: f.burner,
            armed: f.armed,
            gear: p.gear(),
            stalling: f.stalling() && !p.grounded,
            at: p.shown(),
            yaw,
            pitch,
            guided: p.guided,
            pull_up: self.pull_up,
            grounded: p.grounded,
            chutes: f.chutes,
            lean: p.lean,
            missiles: self.aboard()[0],
            salvos: self.aboard()[1],
            launched: self.fired[0],
            flared: self.fired[1],
            ..self.told
        }
    }

    /// What the server is told of it. What became of it is told once.
    fn word(&mut self) -> Flown {
        let p = &mut self.pilot;
        let flown = Flown {
            at: p.at,
            go: p.go,
            facing: p.turn.angles(p.flight.yaw),
            lean: p.lean,
            throttle: p.flight.throttle as f32,
            speed: p.flight.speed,
            burner: p.flight.burner,
            armed: p.flight.armed,
            grounded: p.grounded,
            guided: p.guided,
            chutes: p.flight.chutes,
            blow: p.blow as f32,
            scraped: p.scraped,
            splashed: p.splashed,
            moved: self.moved,
            fired: self.fired,
        };
        (p.blow, p.scraped, p.splashed) = (0.0, false, false);
        flown
    }
}

/// The loops playing for one jet, and whether they are those of the player's own.
#[derive(Default)]
struct Voice {
    own: bool,
    /// Its sound gets to the listener.
    reached: bool,
    loops: Vec<(voice::Level, Option<SoundRef>)>,
}
/// Client ticks without word of a jet before it falls silent.
const FALLS_SILENT: u32 = 30;
/// Flares in a salvo, by twos.
const PAIRS: u32 = 6;

/// How much of the way to the last panel the drawn jet of another goes in a tick.
const GLIDES: f64 = 0.62;

impl Panel {
    fn turn(&self) -> Turn {
        Turn::new(self.yaw, self.pitch, self.roll)
    }
    fn pose(&self) -> hitbox::Pose {
        hitbox::Pose { craft: self.craft, at: self.at, yaw: self.yaw, pitch: self.pitch, roll: self.roll }
    }
}

/// Ticks a laser is seen on what it blinds.
const BEAMS: u32 = 12;

/// Brake parachutes open in a moment. Let go of they are gone.
fn opens(open: &mut f32, out: bool, ticks: f32) {
    *open = if out { (*open + 0.11 * ticks).min(1.0) } else { 0.0 };
}

impl Default for ClientState {
    fn default() -> Self {
        Self {
            mine: None,
            world: None,
            bridged: false,
            keys: MovementKeys::default(),
            vector: [0.0; 2],
            mode: rules::DEFAULT_MODE,
            sprint: false,
            announce: 0,
            wheels: HashMap::new(),
            brakes: HashMap::new(),
            beams: HashMap::new(),
            moved: Vec::new(),
            blasts: Vec::new(),
            noticed: Vec::new(),
            chutes: HashMap::new(),
            hanging: false,
            shake: 0.0,
            ticks: 0,
            riding: None,
            own: None,
            clock: 0.0,
            stunt: false,
            agreed: None,
            calm: false,
            speaks: true,
            lands: true,
            crew: voice::Crew::default(),
            hush: 0.0,
            dragged: [0.0; 2],
            told: None,
            heard: HashMap::new(),
            voices: HashMap::new(),
            panels: HashMap::new(),
            held: None,
            drawn: HashMap::new(),
            tails: HashMap::new(),
            view: 0,
            view_named: 0,
            camera: camera::Camera::default(),
            shot: None,
            widens: 1.0,
            drew: None,
            body: None,
            aboard: 0,
            looked: None,
            spent: false,
            held_keys: [false; 2],
            pressed: [false; 2],
            smoke: 0,
            layout: None,
            hidden: false,
            bag: false,
            menu: [0.0; 2],
            contacts: Vec::new(),
            flares: Vec::new(),
            salvos: HashMap::new(),
            spot: None,
            makes: Vec::new(),
            dust: Vec::new(),
            guessed: Vec::new(),
            darts: Vec::new(),
            mirrored: Vec::new(),
            chasers: Vec::new(),
            serial: 0,
            said: 0,
            quiet: 0,
            asks: [false; 2],
            after: None,
            trails: HashMap::new(),
            far: land::Far::default(),
            there: HashMap::new(),
            light: SKY,
            palette: colors::Palette::default(),
            painted: None,
            desk: desk::Desk::default(),
            names: None,
            orbit: [0.0; 2],
            inverts: false,
            leaving: 0,
            colour: 1,
            changed: ("", 0),
        }
    }
}

impl ClientState {
    /// Where the pilot's own jet is to the eye.
    fn room(&self, eye: [f64; 3]) -> land::Room {
        let Some(own) = self.own else { return land::Room::default() };
        let at = own.pilot.shown();
        land::Room::new(eye, at, self.far.height(at[0], at[2]).unwrap_or(64.0))
    }

    /// The attitude to draw jet `id` at.
    fn attitude(&self, id: u32, partial: f32) -> Option<Turn> {
        if let Some(own) = self.own.filter(|_| self.riding == Some(id)) {
            return Some(own.pilot.drawn());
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
                let is = own.pilot.drawn();
                self.drawn.insert(*id, (is, is));
                continue;
            }
            let to = now.turn();
            let drawn = self.drawn.entry(*id).or_insert((to, to));
            *drawn = (drawn.1, drawn.1.toward(to, GLIDES));
        }
        self.drawn.retain(|id, _| self.panels.contains_key(id));
        // The tail goes with what the jet does, or shows what makes it do that.
        for (id, (_, now)) in &self.drawn {
            let (tail, was) = self.tails.entry(*id).or_insert(([[0.0; 3]; 2], *now));
            let [down, aside, left_up] = was.to(*now);
            let want = [-down * 3.2, left_up * 0.9, aside * 1.6].map(|v| v.clamp(-20.0, 20.0) as f32);
            *tail = [tail[1], std::array::from_fn(|i| tail[1][i] + (want[i] - tail[1][i]) * 0.45)];
            *was = *now;
        }
        self.tails.retain(|id, _| self.drawn.contains_key(id));
    }

    /// The pilot's choices against those the game keeps, `there`: which of them it has to keep anew.
    fn agree(&mut self, there: [Option<u8>; 4]) -> [Option<u8>; 4] {
        let here = [self.mode, self.stunt.into(), self.view as u8, self.smoke];
        let (was, known) = self.agreed.unwrap_or((here, [None; 4]));
        let new: [_; 4] = std::array::from_fn(|i| (here[i] != was[i]).then_some(here[i]));
        // What was chosen there since the last look, and not in here, goes.
        let now: [u8; 4] = std::array::from_fn(|i| there[i].filter(|_| new[i].is_none() && there[i] != known[i]).unwrap_or(here[i]));
        (self.mode, self.stunt, self.smoke) = (now[0], now[1] != 0, now[3]);
        if now[2] != here[2] {
            self.view = usize::from(now[2]).min(camera::VIEWS.len() - 1);
            self.camera.view(self.view);
        }
        self.agreed = Some((now, there));
        new
    }

    /// How far the tail of jet `id` is swung.
    fn swung(&self, id: u32, partial: f32) -> [f32; 3] {
        self.tails.get(&id).map_or([0.0; 3], |([a, b], _)| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * partial))
    }

    /// Where the pilot's jet will be when the tick to come ends: the game draws its pilot on the way
    /// there, and so about where the jet is.
    fn soon(&self, own: &Own) -> [f64; 3] {
        let ahead = (f64::from(self.ticks) + 2.0 - self.clock).clamp(0.0, 2.0);
        let ahead = if own.pilot.lost.is_some() { 0.0 } else { ahead };
        let at = own.pilot.shown();
        std::array::from_fn(|i| at[i] + own.pilot.go[i] * ahead)
    }

    /// The camera button: the next view.
    fn next_view(&mut self) {
        self.set_view((self.view + 1) % camera::VIEWS.len());
    }

    fn set_view(&mut self, view: usize) {
        self.view = view;
        self.view_named = 50;
        self.camera.view(view);
    }

    /// Whether they sneak, with the button for it held or not. Some phones hold it from one tap to
    /// the next: after the tap that got its pilot out they would sneak on, and pack up the next jet
    /// instead of climbing in. Under a screen the game lets go of it, and takes it up again after.
    fn sneaks(&mut self, held: bool, screen: bool) -> bool {
        self.spent &= held || screen;
        held && !self.spent
    }

    /// Whether someone at a PC gets out by the key they hold: on the ground at once, and in the air
    /// only when they hold it on. Many are used to have more speed from it.
    fn leaves(&mut self, held: bool) -> bool {
        let flies = self.riding.is_some() && self.own.is_some_and(|o| !o.pilot.grounded);
        self.leaving = if held && flies { self.leaving + 1 } else { 0 };
        held && (!flies || self.leaving > desk::LEAVES)
    }

    /// The kind of jet this player flies.
    fn flies(&self) -> Craft {
        self.riding.and_then(|id| self.panels.get(&id)).map(|p| p.1.craft).unwrap_or_default()
    }

    /// Whether the cannon is held.
    fn fires(&self) -> bool {
        self.armed() && if phone() { self.keys.jump } else { self.desk.holds }
    }

    /// Whether the jet has any weapon.
    fn armed(&self) -> bool {
        self.own.is_none_or(|o| o.pilot.flight.craft.armed())
    }

    /// Turns the smoke off, or on again as it was.
    fn puff(&mut self) {
        const SAID: [&str; ui::SMOKES.len()] = ["SMOKE OFF", "WHITE SMOKE", "RED SMOKE", "BLUE SMOKE", "YELLOW SMOKE"];
        if self.smoke > 0 {
            self.colour = self.smoke;
        }
        self.smoke = if self.smoke > 0 { 0 } else { self.colour.max(1) };
        self.changed = (SAID.get(usize::from(self.smoke)).copied().unwrap_or(""), 40);
    }

    /// Changes between the two ways to steer.
    fn swap_hands(&mut self) {
        self.stunt = !self.stunt;
        self.changed = (if self.stunt { "STUNT: ROLL AND LOOP BY HAND" } else { "EASY: IT FLIES WHERE YOU POINT" }, 50);
    }

    /// One tick of what shows for a while only.
    fn fade(&mut self) {
        self.beams.retain(|_, b| {
            b.1 = b.1.saturating_sub(1);
            b.1 > 0
        });
        self.changed.1 = self.changed.1.saturating_sub(1);
        self.announce = self.announce.saturating_sub(1);
        self.view_named = self.view_named.saturating_sub(1);
    }

    /// What the server is told in this tick, if anything: what is not said now is said with the next
    /// word. A game's server takes in one word a tick at most and now and then none: a client that
    /// went on regardless would be heard later and later.
    fn word(&mut self, fresh: bool, asks: [bool; 2]) -> Option<Stick> {
        if self.riding.is_none() || fresh {
            (self.quiet, self.asks) = (0, [false; 2]);
        }
        let jet = self.riding?;
        self.quiet += 1;
        self.asks = std::array::from_fn(|i| self.asks[i] || asks[i]);
        let waiting = self.own.map(|o| o.told.heard).filter(|h| *h != 0).map_or(0, |h| self.said.wrapping_sub(h));
        if !fresh && waiting >= WORDS && self.quiet < SPEAKS_UP {
            return None;
        }
        (self.said, self.quiet) = (self.said.wrapping_add(1).max(1), 0);
        let [fire, leave] = std::mem::take(&mut self.asks);
        let flown = self.own.as_mut().map(Own::word);
        if let Some(own) = &mut self.own {
            own.told_end = own.pilot.lost.and(own.told_end.or(Some(self.said)));
        }
        Some(Stick { jet, fire, leave, drag: std::mem::take(&mut self.dragged), fresh, n: self.said, flown, ..Stick::default() })
    }

    /// The finger's drag since the last tick, from where the pilot's view is now.
    fn drag(&self, [yaw, pitch]: [f32; 2]) -> [f32; 2] {
        // A view thrown round by the game itself, on arriving somewhere, is no drag of 90 degrees.
        self.held.map_or([0.0; 2], |[y, p]| [rules::wrap(yaw - y), pitch - p].map(|d| d.clamp(-60.0, 60.0)))
    }

    /// Takes the finger's drag up to now.
    fn finger(&mut self, look: [f32; 2]) -> [f32; 2] {
        let [right, down] = self.drag(look);
        self.held = self.held.map(|_| look);
        if self.desk.looks {
            let steep = desk::STEEP;
            self.orbit = [rules::wrap(self.orbit[0] + right), (self.orbit[1] + down).clamp(-steep, steep)];
            return [0.0; 2];
        }
        let by = [right, if self.inverts { -down } else { down }];
        self.dragged = std::array::from_fn(|i| self.dragged[i] + by[i]);
        by
    }

    /// Flies the pilot's jet up to `time`, in ticks, with the finger where it is now, and takes the
    /// picture. At every frame, and at every tick for the server.
    fn fly(&mut self, land: &dyn pilot::Land, sight: &dyn Fn(pilot::P, pilot::P) -> f64, look: [f32; 2], time: f64) {
        let ticks = (time - self.clock).clamp(0.0, 4.0) as f32;
        self.clock = time;
        let drag = self.finger(look);
        let Some(jet) = self.riding else {
            (self.own, self.shot) = (None, None);
            return;
        };
        if self.own.is_none()
            && self.mine.is_some_and(|m| m.jet == jet)
            && let Some((_, now)) = self.panels.get(&jet)
        {
            self.own = Some(Own::from(now));
            self.camera.view(self.view);
        }
        let Some(own) = &mut self.own else { return };
        let [side, push] = rules::shape(self.vector);
        let drag = if phone() || self.stunt { drag } else { drag.map(|d| d * desk::MOUSE) };
        let hands = pilot::Hands { drag, side, push, mode: self.mode, stunt: self.stunt };
        if !self.desk.looks {
            // Let go of, the view comes back behind the jet.
            let back = feel::part(ticks, 1.6);
            self.orbit = self.orbit.map(|v| if v.abs() < 0.05 { 0.0 } else { v - v * back });
        }
        // Until a busy server has heard of its end, it says nothing that it still flies there.
        if own.pilot.lost.is_some() && !own.told_end.is_some_and(|n| own.told.heard.wrapping_sub(n) as i32 >= 0) {
            own.pilot.lost = Some(0.0);
        }
        own.pilot.fly(land, self.told.as_ref(), hands, ticks);
        let [spin, down] = self.wheels.entry(jet).or_insert([0.0, 1.0]);
        let out = f32::from(u8::from(own.pilot.gear()));
        *down += (out - *down).clamp(-0.05 * ticks, 0.05 * ticks);
        if own.pilot.grounded {
            *spin = (*spin - own.pilot.speed() as f32 / own.pilot.flight.craft.frame().tyre * ticks) % std::f32::consts::TAU;
        }
        opens(self.brakes.entry(jet).or_default(), own.pilot.flight.chutes, ticks);
        self.camera.orbit = self.orbit;
        self.shot = Some(self.camera.follow(&own.pilot, self.stunt, ticks, sight));
    }

    /// The instruments of the pilot's own jet, once a tick, as if the server had told them, and
    /// what the pilot hears of it: at once, not when the server has got round to it.
    fn note(&mut self, asked: [bool; 2]) -> Vec<Cue> {
        self.chase();
        let Some((jet, own)) = self.riding.zip(self.own.as_mut()) else { return Vec::new() };
        let armed = own.pilot.flight.craft.armed();
        // What is not there does not even click.
        let asked = [asked[0] && armed, asked[1]];
        let went = own.fire(asked);
        // Hurt before, a lesser blow is the end of it.
        if own.pilot.lost.is_none() && f64::from(own.told.damage) + rules::harm(own.pilot.blow) >= 100.0 {
            own.pilot.lost = Some(0.0);
        }
        let over = own.pilot.lost.is_some();
        let ends = over && !own.ended;
        if over && own.ended {
            // It is gone. Only the server has yet to say so.
            let spot = self.spot;
            self.darts.retain_mut(|d| d.fly(None, spot));
            return Vec::new();
        }
        own.ended = over;
        let own = *own;
        let mut now = own.panel();
        now.smoke = self.smoke;
        now.firing = self.fires() && !(now.grounded && now.speed < 0.05);
        let last = self.panels.get(&jet).map_or(now, |p| p.1);
        self.panels.insert(jet, (last, now));
        self.heard.insert(jet, self.ticks);
        self.moved.push(jet);

        let mut cues = Vec::new();
        let mut cue = |name: &str, volume: f32| cues.push(Cue::new(name, volume));
        if now.throttle > 0.0 && last.throttle <= 0.0 {
            cue("engine_start", 0.8);
        }
        if now.burner && !last.burner {
            cue("afterburner_ignite", 1.0);
        }
        if now.gear != last.gear {
            cue("landing_gear", 0.7);
        }
        if now.chutes && !last.chutes {
            cue("parachute_open", 0.9);
        }
        if now.lasers != last.lasers {
            cue("weapon_select", 1.0);
        }
        if passes_sound(last.speed, now.speed) {
            cue("sonic_boom", 1.0);
        }
        if went[0] {
            cue("weapon_bay_open", 0.7);
            cue("missile_launch", 1.0);
        }
        if went[1] {
            cue("flare_dispense", 0.9);
        }
        if (0..2).any(|i| asked[i] && !went[i] && own.aboard()[i] == 0) {
            cue("cannon_empty", 0.8);
        }
        if now.lock >= 1.0 && last.lock < 1.0 {
            cue("weapon_select", 0.7);
        }
        if ends {
            cue("catastrophic_explosion", 1.0);
        }
        if !ends && (own.pilot.scraped || rules::harm(own.pilot.blow) > 0.0) {
            cue("impact", 1.0);
            self.shake = self.shake.max(0.55);
        } else if now.grounded && !last.grounded && now.speed > 0.4 {
            cue("touchdown", (0.35 + 0.35 * now.speed).min(1.0));
        }
        let speaks = self.crew.tick(voice::Seen {
            pull_up: own.pull_up,
            hunted: now.hunted,
            stalling: now.stalling,
            damage: now.damage,
            mach: now.speed / SOUND as f32,
            launched: went[0] && now.lock >= 1.0,
            strikes: went[0] && now.lock < 1.0 && self.spot.is_some(),
        });
        self.launch(jet, &own, went[0]);
        if ends {
            // Seen at once, not when the server has got round to it: the same blast is told again.
            let speed = own.pilot.speed();
            let at = own.pilot.shown();
            self.boom(Blast { jet, at: [at[0], at[1] + 1.0, at[2]], go: own.pilot.go, size: blows(speed), dust: 0.0 });
            return cues;
        }
        if let Some(name) = speaks.filter(|_| self.speaks) {
            cue(name, 0.95);
        } else if now.stalling && !own.pull_up && self.ticks % 30 == 0 {
            cue("stall_warning", 0.6);
        }
        if own.pull_up && !self.speaks && self.ticks % 10 == 0 {
            cue("missile_warning", 0.6);
        }
        cues
    }

    /// The pilot's own missiles, a tick on, and one more when one `went`.
    fn launch(&mut self, jet: u32, own: &Own, went: bool) {
        let mark = (own.told.lock > 0.0).then_some(own.told.target);
        let spot = self.spot;
        self.darts.retain_mut(|d| d.fly(mark, spot));
        if went {
            let turn = own.pilot.drawn();
            let (craft, left) = (own.pilot.flight.craft, own.aboard()[0]);
            let (bay, kick) = arms::thrown(craft, own.fired[0], left, own.pilot.above);
            let place = turn.apply([bay[0], bay[1] - hitbox::AXIS, bay[2]]);
            let at = own.pilot.shown();
            let go = turn.ahead().map(|v| v * arms::leaves(own.pilot.speed()));
            self.serial = self.serial.wrapping_add(1);
            // Told from the entities of the game, whose ids count up from nothing.
            let id = (jet ^ self.serial.rotate_left(16)) | 1 << 31;
            let at = std::array::from_fn(|i| at[i] + place[i] + if i == 1 { hitbox::AXIS } else { 0.0 });
            let kick = turn.apply(kick);
            let aim = match mark.filter(|_| own.told.lock >= 1.0) {
                Some(mark) => arms::Aim::Locked(mark),
                None => spot.map_or(arms::Aim::Ahead, arms::Aim::Ground),
            };
            self.darts.push(arms::Dart::new(craft, left, id, at, go, kick, aim));
        }
        // The server's own of them.
        if own.told.shot != 0 && !self.mirrored.contains(&own.told.shot) {
            self.mirrored.push(own.told.shot);
            if self.mirrored.len() > 16 {
                self.mirrored.remove(0);
            }
        }
    }

    /// Takes in word of a missile that is after the pilot.
    fn hunted(&mut self, told: Hunter) {
        if let Some(c) = self.chasers.iter_mut().find(|c| c.told.missile == told.missile) {
            (c.told, c.quiet) = (told, 0);
        } else if self.chasers.len() < 16 {
            self.chasers.push(Chaser { told, off: [told.off; 2], age: 0, quiet: 0 });
        }
    }

    /// Those, a tick on.
    fn chase(&mut self) {
        self.chasers.retain_mut(|c| {
            // Without news it goes on as it did: some come late.
            let next = if c.quiet == 0 { c.told.off } else { std::array::from_fn(|i| 2.0 * c.off[1][i] - c.off[0][i]) };
            (c.off, c.age, c.quiet) = ([c.off[1], next], c.age + 1, c.quiet + 1);
            c.quiet < LOST
        });
    }

    /// Whether the pilot is shown a missile by other means than its entity.
    fn shown(&self, missile: u32) -> bool {
        self.mirrored.contains(&missile) || self.chasers.iter().any(|c| c.told.missile == missile)
    }

    /// Takes in a panel.
    fn hear(&mut self, panel: Panel) {
        if panel.shot != 0 && self.makes.last().is_none_or(|m| m.0 != panel.shot) && !self.makes.iter().any(|m| m.0 == panel.shot) {
            self.makes.push((panel.shot, panel.craft, panel.missiles));
            if self.makes.len() > 64 {
                self.makes.remove(0);
            }
        }
        let known = match self.own.filter(|_| self.riding == Some(panel.entity)) {
            Some(own) => Some(own.told),
            None => self.panels.get(&panel.entity).map(|p| p.1),
        };
        if panel.tick != u32::MAX && known.is_some_and(|k| k.lasers != panel.lasers) {
            self.beams.insert(panel.entity, (panel.beam, BEAMS));
            if self.riding == Some(panel.entity) {
                self.changed = ("LASER: MISSILE BLINDED", 50);
            }
        }
        if panel.mine {
            self.mine = Some(Bridge { jet: panel.entity, quiet: 0 });
        } else if panel.tick == u32::MAX && self.mine.is_some_and(|m| m.jet == panel.entity) {
            self.mine = None;
            return;
        }
        if let Some(own) = self.own.as_mut().filter(|_| self.riding == Some(panel.entity)) {
            if panel.moved != own.moved {
                // Put somewhere by the server: from there on, then.
                (own.moved, own.pilot.at, own.pilot.settle) = (panel.moved, panel.at, 0.0);
            }
            own.told = panel;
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
                *spin = (*spin - panel.speed / panel.craft.frame().tyre) % std::f32::consts::TAU;
            }
            opens(self.brakes.entry(panel.entity).or_default(), panel.chutes, 1.0);
            if self.moved.len() < 64 {
                self.moved.push(panel.entity);
            }
        }
    }

    /// Takes in a blast. When too many burn, a small one makes room, or else the oldest: a crash
    /// is never the one left out.
    fn boom(&mut self, blast: Blast) {
        let known = self.guessed.iter().position(|(at, _)| blast.size < 1.0 && far(*at, blast.at) < GUESSED);
        if blast.size <= 0.0 || known.is_some() {
            if blast.size > 0.0 {
                known.map(|n| self.guessed.remove(n));
            }
            if self.dust.len() < 32 {
                self.dust.push(blast);
            }
            return;
        }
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

    /// The pilot's own missile goes into a wall or the ground at `at`. They see it at once: word of it
    /// may come late, behind all the land that is sent to a fast jet.
    fn strikes(&mut self, dart: &arms::Dart, at: [f64; 3]) {
        self.boom(Blast { jet: dart.id, at, go: [0.0; 3], size: 0.6, dust: 0.45 });
        self.guessed.push((at, self.ticks));
        if self.guessed.len() > 8 {
            self.guessed.remove(0);
        }
    }

    /// Takes in a fireball that is in sight: a crash not heard of, unless it is one that was.
    fn notice(&mut self, id: u32, at: [f64; 3]) {
        let known = self.blasts.iter().any(|(b, _)| b.size >= 1.0 && (0..3).all(|i| (b.at[i] - at[i]).abs() < 4.0));
        if !known && !self.noticed.contains(&id) {
            let blast = Blast { jet: id, at: [at[0], at[1] + 1.0, at[2]], go: [0.0; 3], size: 1.3, dust: 0.0 };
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
            self.next_mode();
        }
    }

    fn next_mode(&mut self) {
        self.mode = (self.mode + 1) % rules::MODES.len() as u8;
        (self.announce, self.changed.1) = (40, 0);
    }
}

/// Someone under a parachute: for how many ticks, from where, how low they are by now, and how long
/// they have not come any lower.
#[derive(Clone, Debug)]
struct Hanging {
    /// The world they hang in.
    level: Option<LevelRef>,
    age: u32,
    from: f64,
    low: f64,
    still: u32,
    /// A slow fall they had of their own, from a potion: they get back what is left of it.
    own: Option<ActiveEffect>,
}

impl Hanging {
    fn new(level: Option<LevelRef>, from: f64, own: Option<ActiveEffect>) -> Self {
        Self { level, age: 0, from, low: from, still: 0, own }
    }

    /// A tick on, at a height. True once it is of no more use. Nobody hangs in the air for long but
    /// those who can fly (`flies`), or whose game says that they `stand`. For anyone else a height
    /// that stays the same is only a game that has not been heard of for a while.
    fn over(&mut self, high: f64, flies: bool, stand: bool) -> bool {
        self.age += 1;
        self.still = if high < self.low - 0.01 { 0 } else { self.still + 1 };
        self.low = self.low.min(high);
        // Before they fall, their game still says that they stand: in the cockpit, on the runway.
        let sure = flies || stand && self.low < self.from - 0.5;
        self.still > if sure { 40 } else { 200 } || self.age > PARACHUTE
    }

    /// What is left of their own slow fall.
    fn rest(&self) -> Option<ActiveEffect> {
        let mut own = self.own.clone()?;
        if own.duration >= 0 {
            own.duration = own.duration.saturating_sub_unsigned(self.age);
        }
        (own.duration == -1 || own.duration > 0).then_some(own)
    }
}
/// Ticks a parachute holds at most.
const PARACHUTE: u32 = 6000;

/// The view of a crash, held when the jet is gone: until its pilot is back on their feet.
#[derive(Clone, Copy, Debug, Default)]
struct Aftermath {
    shot: camera::Shot,
    left: u32,
    died: bool,
}
/// Ticks it is held for one who lives through it.
const LINGERS: u32 = 45;

impl Aftermath {
    /// A tick on. False when that was all.
    fn holds(&mut self, dead: bool, near: bool) -> bool {
        let back = self.died && !dead;
        self.died |= dead;
        self.left = self.left.saturating_sub(u32::from(!dead));
        near && !back && (dead || self.left > 0)
    }
}

/// The pilot's choices, which the game keeps from one day to the next. They stand on the mod's page
/// in Options > Mods, too.
struct Kept {
    /// The speed mode, the controls, the camera and the smoke.
    choices: [SettingKey; 4],
    shakes: SettingKey,
    speaks: SettingKey,
    lands: SettingKey,
    /// Only on a PC: a mouse that is pulled lifts the nose.
    inverts: Option<SettingKey>,
}

impl Kept {
    fn new(r: &mut dyn Registrar) -> Result<Self, SettingError> {
        const CHOICES: [(&str, &[&str], u8); 4] = [
            ("speed", &["slow", "fast", "realistic", "radar"], rules::DEFAULT_MODE),
            ("controls", &["easy", "stunt"], 0),
            ("camera", &["chase", "far", "steady", "wing", "front", "fly_by"], 0),
            ("smoke", &["off", "white", "red", "blue", "yellow"], 0),
        ];
        let text = |key: &str, what: &str| format!("mobile_fighters.{key}.{what}");
        let mut choices = Vec::new();
        for (key, options, first) in CHOICES {
            let options = options.iter().map(|o| text(key, o));
            let spec = SettingSpec::choice(key, text(key, "name"), options, first.into()).tooltip(text(key, "about"));
            choices.push(r.register_setting(spec)?);
        }
        let mut toggle = |key: &str, first| r.register_setting(SettingSpec::toggle(key, text(key, "name"), first).tooltip(text(key, "about")));
        Ok(Self {
            choices: std::array::from_fn(|i| choices[i]),
            shakes: toggle("shakes", true)?,
            speaks: toggle("speaks", true)?,
            lands: toggle("lands", true)?,
            inverts: if phone() { None } else { Some(toggle("inverts", false)?) },
        })
    }
}

#[derive(Default)]
struct Mod {
    kept: OnceLock<Kept>,
    server: Arc<Mutex<ServerState>>,
    client: Arc<Mutex<ClientState>>,
    stick: OnceLock<ToServer<Stick>>,
    touch: OnceLock<ToServer<Touch>>,
    panel: Arc<OnceLock<ToClient<Panel>>>,
    blast: Arc<OnceLock<ToClient<Blast>>>,
    hunter: Arc<OnceLock<ToClient<Hunter>>>,
    chute: Arc<OnceLock<ToClient<Chute>>>,
    cue: Arc<OnceLock<ToClient<Cue>>>,
    ahead: Arc<OnceLock<ToClient<Ahead>>>,
    afar: Arc<OnceLock<ToClient<Lands>>>,
    cues: Arc<Mutex<Vec<Cue>>>,
    puffs: OnceLock<Puffs>,
    looks: Mutex<looks::Looks>,
    /// The biomes' tints, while the game is asked for them.
    tints: Mutex<colors::Tints>,
    /// The land as this frame draws it.
    ground: Mutex<Option<PreparedWorldDraw>>,
    scene: Mutex<show::Show>,
}

/// Whether this mod's own shader draws the flames and the smoke, and the game's plainer means need
/// not. One for all, for the renderers of the game's entities know no mod.
static SHADED: AtomicBool = AtomicBool::new(false);
fn soft() -> bool {
    SHADED.load(Ordering::Relaxed)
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
    Some(hitbox::Pose { craft: craft(host, jet)?, at: jet.position(host)?, yaw, pitch, roll })
}

/// The effect that holds a parachute's rider up.
const SOFT: &str = "minecraft:slow_falling";

/// Whether someone whose feet are `at` has solid ground right under them.
fn stands(host: &dyn Host, level: LevelRef, [x, y, z]: [f64; 3]) -> bool {
    let under = [x - 0.3, y - 0.15, z - 0.3, x + 0.3, y + 0.01, z + 0.3];
    matches!(level.visit_block_collisions(host, under, &mut |_| ControlFlow::Break(())), Some(ControlFlow::Break(())))
}

/// Tells the last pilot that they are out.
fn released(host: &mut dyn ServerHost, channel: &OnceLock<ToClient<Panel>>, jet: EntityRef, pilot: Option<EntityRef>) {
    if let Some(player) = pilot.and_then(|p| host.living(p)).and_then(|l| l.player(host))
        && let Some(channel) = channel.get()
    {
        let off = Panel { entity: jet.id(), tick: u32::MAX, ..Panel::default() };
        let _ = channel.send(host, player, &off);
    }
}

/// Sends `chute` to its rider and those who see them.
fn tell(host: &mut dyn ServerHost, channel: &OnceLock<ToClient<Chute>>, who: EntityRef, chute: Chute) {
    let Some(channel) = channel.get() else { return };
    let _ = channel.send_tracking_entity(host, who, false, &chute);
    if let Some(player) = host.living(who).and_then(|l| l.player(host)) {
        let _ = channel.send(host, player, &chute);
    }
}

impl Mod {
    /// Flies the pilot's jet on to `partial` of a tick after the last one. True when it is about to
    /// hit something.
    fn fly(&self, host: &dyn ClientHost, partial: f64) -> bool {
        if lock(&self.client).riding.is_none() {
            return false;
        }
        let Some(me) = host.local_player().map(|p| p.entity()) else { return false };
        let (Some(level), Some(look)) = (me.level(host), me.rotation(host)) else { return false };
        let mut c = lock(&self.client);
        let far = std::mem::take(&mut c.far);
        let land = seen::Seen::new(host, level).over(&far);
        let time = f64::from(c.ticks) + partial;
        let still = c.own.is_none_or(|o| o.pilot.speed() < 0.5);
        c.fly(&land, &|a, b| land.sight(a, b, still), look, time);
        let land = seen::Seen::new(host, level);
        c.far = far;
        c.own.is_some_and(|o| {
            let p = o.pilot;
            partial == 0.0 && !p.gear() && p.lost.is_none() && !(p.guided && p.speed() > rules::LOW_SPEED) && land.closing(p.at, p.go)
        })
    }

    /// How a PC's mouse and keys are in this frame.
    fn see(&self, host: &dyn ClientHost) {
        let down = |does: desk::Does| match does.key() {
            desk::Key::Game(k) => host.vanilla_key_mapping(k).ok().and_then(|m| m.is_down(host).ok()).unwrap_or(false),
            desk::Key::Own(k) => host.mod_key_mapping(MOD, k).ok().and_then(|m| m.is_down(host).ok()).unwrap_or(false),
        };
        let now = desk::Press::ALL.map(|p| down(p.does()));
        let (cannon, looks) = (down(desk::Does::Cannon), down(desk::Does::Look));
        let mut c = lock(&self.client);
        let looks = looks && c.riding.is_some();
        c.desk.see(now, cannon, looks);
    }

    /// What they are called.
    fn names(host: &dyn ClientHost) -> desk::Names {
        desk::Names::new(|key| match key {
            desk::Key::Game(k) => {
                let m = host.vanilla_key_mapping(k).ok()?;
                Some((m.binding(host).ok()?.to_owned(), host.text_string(&m.translated_key_message(host).ok()?)))
            }
            desk::Key::Own(k) => {
                let m = host.mod_key_mapping(MOD, k).ok()?;
                Some((m.binding(host).ok()?.0.to_owned(), host.text_string(&m.translated_key_message(host).ok()?)))
            }
        })
    }

    /// Has the game keep what the pilot chose in here, and takes in what was chosen elsewhere.
    fn keep(&self, host: &mut dyn ClientHost) {
        let Some(kept) = self.kept.get() else { return };
        let there = kept.choices.map(|k| host.setting_choice(k).ok().map(|v| v as u8));
        let calm = host.setting_bool(kept.shakes) == Ok(false);
        let speaks = host.setting_bool(kept.speaks) != Ok(false);
        let lands = host.setting_bool(kept.lands) != Ok(false);
        let inverts = kept.inverts.is_some_and(|k| host.setting_bool(k) == Ok(true));
        let new = {
            let mut c = lock(&self.client);
            (c.calm, c.camera.calm, c.speaks, c.lands, c.inverts) = (calm, calm, speaks, lands, inverts);
            c.agree(there)
        };
        // The game tells its other listeners of it, so not while the state is held.
        for (key, value) in kept.choices.into_iter().zip(new) {
            if let Some(value) = value {
                let _ = host.set_setting(key, SettingValue::Choice(value.into()));
            }
        }
    }

    fn look_up(&self, assets: &dyn RenderAssets) {
        let looks = looks::Looks::find(assets);
        SHADED.store(looks.fx.is_some(), Ordering::Relaxed);
        *lock(&self.looks) = looks;
    }

    /// The flames, the vapour, the smoke and the rushing air of this frame.
    fn paint(&self, host: &dyn ClientHost, event: &mut SubmitCustomGeometryEvent<'_>) {
        let Some(pipeline) = lock(&self.looks).fx else { return };
        let level = host.local_player().and_then(|p| p.entity().level(host));
        let view = event.view;
        let partial = f64::from(view.partial_tick);
        let eye = view.camera_position();
        let mut jets = Vec::new();
        let mut spots = Vec::new();
        let (time, pace, room) = {
            let c = lock(&self.client);
            for (id, (last, now)) in &c.panels {
                let heard = c.heard.get(id).is_some_and(|at| c.ticks.wrapping_sub(*at) < FALLS_SILENT);
                if !heard || far(now.at, eye) > 1500.0 {
                    continue;
                }
                let mut j = show::Seen {
                    craft: now.craft,
                    id: *id,
                    at: brush::mix(last.at, now.at, partial),
                    turn: c.attitude(*id, partial as f32).unwrap_or_else(|| now.turn()),
                    go: brush::sub(now.at, last.at),
                    throttle: now.throttle,
                    burner: now.burner,
                    gear: now.gear,
                    grounded: now.grounded,
                    pull: rules::wrap(now.yaw - last.yaw).abs().max((now.pitch - last.pitch).abs()),
                    firing: now.firing,
                    smoke: (now.smoke > 0).then(|| ui::SMOKES[usize::from(now.smoke).min(ui::SMOKES.len() - 1)].1),
                    damage: now.damage,
                    thrust: now.craft.thrust(c.swung(*id, partial as f32)),
                    beam: c.beams.get(id).map(|(at, left)| (*at, *left as f32 / BEAMS as f32)),
                    under: None,
                };
                if let Some(own) = c.own.filter(|_| c.riding == Some(*id)) {
                    (j.at, j.go, j.pull) = (own.pilot.shown(), own.pilot.go, own.pilot.flight.turn);
                } else if let Some(at) = host.entity(*id).and_then(|e| e.position_at(host, partial as f32)) {
                    j.at = at;
                }
                jets.push(j);
            }
            for (id, [last, now]) in &c.trails {
                spots.push(show::Spot { id: *id, at: brush::mix(*last, *now, partial), go: brush::sub(*now, *last), flare: false });
            }
            for d in &c.darts {
                spots.push(show::Spot { id: d.id, at: d.after(partial), go: d.go, flare: false });
            }
            for (m, own) in c.chasers.iter().filter_map(|m| Some((m, c.own?))) {
                spots.push(show::Spot { id: m.told.missile, at: m.from(own.pilot.shown(), partial), go: m.told.go, flare: false });
            }
            for (n, (at, go, _)) in c.flares.iter().enumerate() {
                spots.push(show::Spot { id: n as u32, at: brush::add(*at, *go, partial), go: *go, flare: true });
            }
            let time = if c.own.is_some() { c.clock } else { f64::from(c.ticks) + partial };
            let still = camera::still(c.view);
            let go = c.own.map_or([0.0; 3], |o| o.pilot.go);
            (time, if still { [0.0; 3] } else { go }, land::fast(go).then(|| c.room(eye)))
        };
        if let Some(level) = level {
            let land = seen::Seen::new(host, level);
            use pilot::Land;
            for j in &mut jets {
                j.under = match land.height(j.at[0], j.at[2]) {
                    Some(h) => Some((h, land.water([j.at[0], h - 0.5, j.at[2]]))),
                    None => lock(&self.client).far.surface(j.at[0], j.at[2]),
                };
            }
        }
        let axis = |v: [f32; 3]| v.map(f64::from);
        let mut brush = brush::Brush::new(eye, axis(view.camera_left()).map(|v| -v), axis(view.camera_up()), axis(view.camera_forward()));
        {
            let mut scene = lock(&self.scene);
            scene.step(time, &jets, &spots);
            scene.paint(&mut brush, &jets, &spots, pace, room);
        }
        let n = brush.corners();
        if n > 0 {
            let _ = event.draw.draw_vertices(pipeline, &[&brush.bytes], None, MeshDraw::vertices(0..n), &DrawBindings::EMPTY);
        }
    }

    /// Asks the game what the land is coloured like: once in each world, and again when it has
    /// loaded its pictures anew.
    fn dye(&self, host: &mut dyn ClientHost) {
        let made = {
            let c = lock(&self.client);
            let made = c.world.filter(|_| c.riding.is_some()).map(|w| (host.block_sprites_version(), w));
            if made.is_none() || made == c.painted {
                return;
            }
            made
        };
        // The game tells of each biome through `biome_colors`. It draws nothing anew for that.
        host.refresh_biome_colors();
        let tints = std::mem::take(&mut *lock(&self.tints));
        let palette = colors::Palette::of(host, &tints);
        let mut c = lock(&self.client);
        (c.palette, c.painted) = (palette, made);
    }

    /// Lays out the land beyond the loaded world, once a tick.
    fn lay(&self, host: &dyn ClientHost) {
        let mut c = lock(&self.client);
        let c = &mut *c;
        let Some(own) = c.own.filter(|_| c.riding.is_some()) else { return };
        // A chunk out of the picture may still be there, one that has gone is not.
        let ticks = c.ticks;
        c.there.retain(|_, at| ticks.wrapping_sub(at.last) < 200);
        if ticks % 5 == 0 && let Some(level) = host.local_player().and_then(|p| p.entity().level(host)) {
            let columns: Vec<_> = c.there.keys().map(|(x, z)| (x * 16, z * 16)).collect();
            let mut gone = Vec::new();
            let _ = level.visit_surface_heights(host, &columns, Heightmap::MotionBlocking, &mut |(x, z), h| {
                if h.is_none() {
                    gone.push((x >> 4, z >> 4));
                }
                ControlFlow::Continue(())
            });
            for g in gone {
                c.there.remove(&g);
            }
        }
        let fast = land::fast(own.pilot.go);
        let there = c.there.iter().map(|(at, shown)| (*at, shown.look(ticks, fast))).collect();
        let at = own.pilot.shown();
        let above = at[1] - c.far.height(at[0], at[2]).unwrap_or(64.0);
        // By the next tick the jet is further on, and as far as the player sees new chunks may have come.
        let soon = if fast { f64::from(host.graphics_options().render_distance + 2) * 16.0 + brush::long(own.pilot.go) } else { 0.0 };
        c.far.build(at, land::finest(above), &there, soon, &c.palette);
    }

    /// Brings everyone under a parachute down softly, and packs it when they land, or fly off.
    fn hang(&self, host: &mut dyn ServerHost, here: LevelRef) {
        let hanging: Vec<_> = lock(&self.server).chutes.iter().map(|(who, h)| (*who, h.level == Some(here))).collect();
        for (who, began) in hanging {
            // A world knows only those who are in it. One who has come from another has landed.
            let about = who.level(host) == Some(here);
            if !about && !began {
                continue;
            }
            let place = who.position(host);
            let high = place.map_or(f64::MAX, |at| at[1]);
            let flies = host.living(who).and_then(|l| l.player(host)).and_then(|p| p.abilities(host)).is_some_and(|a| a.flying);
            let stand = who.on_ground(host) == Some(true);
            let (over, fresh) = lock(&self.server).chutes.get_mut(&who).map_or((true, false), |h| (h.over(high, flies, stand), h.age <= 5));
            // The ground is looked for here. What the pilot's game says of it is at times still from
            // when they climbed in, and would take the parachute away high up.
            let landed = about && !fresh && (place.is_none_or(|at| stands(host, here, at)) || who.is_in_water(host) == Some(true));
            if !(over || landed || !began || who.vehicle(host).is_some()) {
                continue;
            }
            let own = lock(&self.server).chutes.remove(&who).and_then(|h| h.rest());
            if let (Some(living), Some(key)) = (host.living(who), host.effect_key(SOFT))
                && living.remove_effect(host, key)
                && let Some(own) = own
            {
                let _ = living.add_effect(host, &own);
            }
            tell(host, &self.chute, who, Chute { who: who.id(), open: false });
        }
    }

    /// Buildings come down a little further, in clouds of dust.
    fn crumble(&self, host: &mut dyn ServerHost, here: LevelRef) {
        let ruins: Vec<_> = lock(&self.server).ruins.extract_if(.., |r| r.level == here).collect();
        for mut ruin in ruins {
            let (dust, over) = ruin.tick(host);
            if let (Some((at, dust)), Some(channel)) = (dust, self.blast.get()) {
                let _ = channel.send_near(host, here, at, TOLD, None, &Blast { at, dust, ..Blast::default() });
            }
            if !over {
                lock(&self.server).ruins.push(ruin);
            }
        }
    }

    /// The place on the ground, or the building, that the pilot's crosshair is on.
    fn spot(&self, host: &dyn ClientHost) -> Option<[f64; 3]> {
        let level = host.local_player()?.entity().level(host)?;
        let (from, to) = {
            let c = lock(&self.client);
            let own = c.own.filter(|o| c.riding.is_some() && o.pilot.lost.is_none())?;
            let (turn, at) = (own.pilot.drawn(), own.pilot.shown());
            let [eye, ahead] = [turn.apply([0.0, 1.5 - hitbox::AXIS, 7.0]), turn.ahead()];
            let from: [f64; 3] = std::array::from_fn(|i| at[i] + eye[i] + if i == 1 { hitbox::AXIS } else { 0.0 });
            (from, std::array::from_fn(|i| from[i] + ahead[i] * arms::REACHES))
        };
        ground(host, level, from, to, CollisionContext::Empty)
    }

    /// The glare of a crash over the whole view.
    fn dazzle(&self, host: &dyn ClientHost, draw: &mut dyn DrawContext) {
        let Some(eye) = host.local_player().and_then(|p| p.entity().position(host)) else { return };
        let c = lock(&self.client);
        let glare = c.blasts.iter().map(|(b, age)| {
            let far = (0..3).map(|i| (eye[i] - b.at[i]).powi(2)).sum::<f64>().sqrt();
            effects::glare(*age as f32, far / f64::from(b.size.clamp(0.1, 1.0)))
        });
        let glare = glare.fold(0.0, f32::max);
        if glare > 0.01 {
            let [w, h] = draw.size();
            draw.fill([0.0, 0.0, w, h], ((glare * 255.0) as u32) << 24 | 0xFF_F1D2);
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
                    _ => {}
                }
                ControlFlow::Continue(())
            });
            // By their numbers, as their jets' panels tell them: the game's search does not find what
            // mods add.
            let others: Vec<u32> = {
                let c = lock(&self.client);
                c.makes.iter().map(|m| m.0).filter(|id| !c.shown(*id)).collect()
            };
            shots.extend(others.into_iter().filter_map(|id| {
                let e = host.entity(id).filter(|e| e.kind(host).and_then(|k| k.id(host)).as_deref() == Some(MISSILE))?;
                Some((id, e.position(host)?))
            }));
            let land = seen::Seen::new(host, level);
            let mut c = lock(&self.client);
            let mut struck = Vec::new();
            c.darts.retain(|d| {
                let to = d.after(1.0);
                let clear = land.sight(d.at, to, false);
                if clear < 1.0 {
                    struck.push((*d, brush::mix(d.at, to, clear)));
                }
                clear >= 1.0
            });
            struck.iter().for_each(|(d, at)| c.strikes(d, *at));
            let now = c.ticks;
            c.guessed.retain(|g| now.wrapping_sub(g.1) < GUESSES);
        }
        let (blasts, dust, jets, switched) = {
            let mut c = lock(&self.client);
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
            (blasts, std::mem::take(&mut c.dust), jets, switched)
        };
        // The parachute in view on the way down.
        if let Some(hanging) = switched {
            let looked = lock(&self.client).looked.unwrap_or(CameraType::FirstPerson);
            host.set_camera_type(if hanging { CameraType::ThirdPersonBack } else { looked });
        }
        for (b, age) in blasts {
            if age == 0 && b.size < 1.0 {
                // The bang takes its time to get here.
                let away = eye.map_or(0.0, |e| far(e, b.at));
                let bang = SoundPlay::at(&format!("{MOD}:missile_hit"), SoundSource::Neutral, b.at).with_volume(18.0);
                let _ = host.play_local_sound(&bang, (away / SOUND).min(30.0) as u32);
            }
            if soft() {
                if age == 0 {
                    lock(&self.scene).blast(b.at, b.go, f64::from(b.size));
                    lock(&self.scene).dust(b.at, b.dust);
                }
                continue;
            }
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
        for b in dust {
            if soft() {
                lock(&self.scene).dust(b.at, b.dust);
                continue;
            }
            for spark in effects::dust(b.at, b.dust) {
                let at = std::array::from_fn(|i| b.at[i] + spark.at[i]);
                let _ = host.add_particle(&ParticleOptions::simple(puffs.smoke), at, spark.go);
            }
        }
        self.trail(host, puffs, shots, &jets);
        if soft() {
            return;
        }
        // A badly hurt jet trails smoke.
        let smoke = ParticleOptions::simple(puffs.column);
        for (_, now) in jets.iter().filter(|(_, now)| now.damage > 50.0) {
            let pose = now.pose();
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
            let [x, y, z] = now.craft.frame().look.tip;
            for tip in [[x, y, z], [-x, y, z]] {
                let (a, b) = (last.pose().world(tip), now.pose().world(tip));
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
                let was = c.trails.get(&id).map_or(at, |t| t[1]);
                for i in 0..6 {
                    let t = f64::from(i) / 6.0;
                    puff.push((white.clone(), std::array::from_fn(|k| was[k] + (at[k] - was[k]) * t), [0.0, 0.01, 0.0]));
                }
                trails.insert(id, [was, at]);
            }
            c.trails = trails;
            for (last, now) in jets {
                if now.flared != last.flared {
                    c.salvos.insert(now.entity, 0);
                }
                if let Some(n) = c.salvos.get_mut(&now.entity) {
                    *n += 1;
                    let n = *n;
                    if n >= PAIRS {
                        c.salvos.remove(&now.entity);
                    }
                    // A pair a tick, out to both sides and down, each less far aside than the last.
                    for side in [1.0, -1.0] {
                        let (pose, out) = (now.pose(), 1.15 - f64::from(n) * 0.13);
                        let (from, to) = (pose.world([side, 1.0, -3.0]), pose.world([side * (1.0 + out), 0.8, -3.0]));
                        let go = std::array::from_fn(|k| to[k] - from[k] + (now.at[k] - last.at[k]) * 0.985);
                        if c.flares.len() < 80 {
                            c.flares.push((from, go, 0));
                        }
                    }
                }
                if now.smoke > 0 && !now.gear {
                    let tint = ui::SMOKES[usize::from(now.smoke).min(ui::SMOKES.len() - 1)].1;
                    let rgb = [16, 8, 0].map(|s| (tint >> s & 255) as f32 / 255.0);
                    let dust = ParticleOptions::dust(puffs.dust, rgb, 4.0);
                    let tail = [0.0, 1.7, now.craft.frame().look.nozzles[0][2] - 0.52];
                    let (a, b) = (last.pose().world(tail), now.pose().world(tail));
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
                // The air takes more of it the longer it burns.
                let keeps = (0.992 - f64::from(*age) * 0.004).max(0.9);
                *go = [go[0] * keeps, go[1] * keeps - 0.03, go[2] * keeps];
                *age += 1;
                puff.push((glow.clone(), *at, [0.0; 3]));
                puff.push((flame.clone(), *at, [0.0; 3]));
                if *age % 2 == 0 {
                    puff.push((white.clone(), *at, [0.0, 0.02, 0.0]));
                }
            }
            c.flares.retain(|f| f.2 < 60);
        }
        for (what, at, go) in puff.into_iter().filter(|_| !soft()) {
            let _ = host.add_particle(&what, at, go);
        }
    }

    /// The phone's own pictures give way to the jet's while it is flown, and come back at once
    /// for any screen. A HUD the player hid is left alone.
    fn dress(&self, host: &mut dyn ClientHost) {
        let playing = host.playing();
        let (want, read) = {
            let c = lock(&self.client);
            (phone() && c.riding.is_some() && playing, phone() && c.riding.is_some() && c.layout.is_none())
        };
        if read {
            // The game's own file, beside its options: only read, and only here.
            let text = std::fs::read_to_string("sunrise-touch.json").ok();
            lock(&self.client).layout = Some(ui::Layout::read(text.as_deref()));
        }
        if !phone() && playing && { let c = lock(&self.client); c.riding.is_some() && c.names.is_none() } {
            let names = Self::names(host);
            lock(&self.client).names = Some(names);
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
            // The layout and the keys may be changed meanwhile.
            let mut c = lock(&self.client);
            (c.layout, c.names) = (None, None);
        }
    }

    /// Keeps every jet's loops going with it, and plays what the server says the pilot hears.
    fn sing(&self, host: &dyn ClientHost) {
        let ear = host.local_player().and_then(|p| p.entity().position(host));
        let mut hush = 0.0_f32;
        for cue in std::mem::take(&mut *lock(&self.cues)) {
            if let Some(name) = voice::CUES.get(usize::from(cue.which)) {
                if *name == "voice_splash" {
                    let mut c = lock(&self.client);
                    if !c.speaks || !c.crew.takes() {
                        continue;
                    }
                }
                hush = voice::push(name).max(hush);
                let mut sound = SoundPlay::ui(&format!("{MOD}:{name}")).with_volume(cue.volume.clamp(0.0, 1.0)).with_pitch(cue.pitch);
                sound.source = SoundSource::Neutral;
                let _ = host.play_local_sound(&sound, 0);
            }
        }
        let mut guard = lock(&self.client);
        let c = &mut *guard;
        let ticks = c.ticks;
        c.hush = (c.hush * voice::FADES).max(hush);
        let hush = c.hush;
        c.heard.retain(|_, at| ticks.wrapping_sub(*at) < 200);
        let mut voices = std::mem::take(&mut c.voices);
        for (id, _) in &c.heard {
            voices.entry(*id).or_default();
        }
        voices.retain(|id, v| {
            // From a camera that stands by its way the pilot hears it as others do.
            let flown = c.riding == Some(*id);
            let own = flown && !camera::still(c.view);
            let ear = if flown && !own { c.shot.map(|s| s.at) } else { ear };
            if v.own != own || v.loops.is_empty() {
                v.loops.iter().filter_map(|l| l.1).for_each(|s| { let _ = s.fade(host, 0.0, 4); });
                let n = if own { voice::OWN.len() } else { voice::FAR.len() };
                *v = Voice { own, reached: true, loops: vec![Default::default(); n] };
            }
            let here = c.heard.get(id).is_some_and(|at| ticks.wrapping_sub(*at) < FALLS_SILENT);
            let (last, now) = c.panels.get(id).copied().unwrap_or_default();
            let go: [f64; 3] = std::array::from_fn(|i| now.at[i] - last.at[i]);
            let away = ear.map_or(1.0, |e| far(e, now.at).max(1.0));
            let closing = ear.map_or(0.0, |e| (0..3).map(|i| (e[i] - now.at[i]) * go[i]).sum::<f64>() / away);
            let mach = now.speed / SOUND as f32;
            let reached = own || !here || voice::reaches(mach, closing / f64::from(now.speed).max(0.1));
            let was = std::mem::replace(&mut v.reached, reached);
            if reached && !was && away < 400.0 {
                let mut boom = SoundPlay::ui(&format!("{MOD}:sonic_boom")).with_volume((1.15 - away / 400.0).clamp(0.1, 1.0) as f32);
                boom.source = SoundSource::Neutral;
                let _ = host.play_local_sound(&boom, 0);
            }
            let pull = match c.own {
                Some(o) if own => o.pilot.flight.turn.abs(),
                _ => 0.0,
            };
            let heard = if here && reached {
                voice::Heard {
                    throttle: now.throttle,
                    burner: now.burner,
                    speed: now.speed,
                    mach,
                    pull,
                    firing: now.firing,
                    grounded: now.grounded,
                    seek: now.lock,
                    hush,
                    shift: voice::doppler(closing),
                }
            } else {
                voice::Heard { shift: 1.0, ..Default::default() }
            };
            let deep = now.craft.frame().deep;
            let want: Vec<[f32; 2]> = if own { voice::own(heard, deep).to_vec() } else { voice::far(heard, deep).to_vec() };
            let names: &[&str] = if own { &voice::OWN } else { &voice::FAR };
            let mut any = here;
            for (((level, sound), want), name) in v.loops.iter_mut().zip(want).zip(names) {
                level.follow(want, name.ends_with("gun") || !own && reached != was);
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
        let (jet, scope) = {
            let c = lock(&self.client);
            if c.riding.is_none() || c.ticks % 4 != 0 {
                return;
            }
            (c.riding, reach(c.flies()))
        };
        let Some(me) = host.local_player().map(|p| p.entity()) else { return };
        let (Some(level), Some(at)) = (me.level(host), me.position(host)) else { return };
        let mut found = Vec::new();
        let _ = level.visit_entities_in(host, at.map(|v| v - scope), at.map(|v| v + scope), &mut |e| {
            if e != me && Some(e.id()) != jet && let Some(p) = e.position(host) {
                let what = match e.kind(host).and_then(|k| k.id(host)).as_deref() {
                    // What this mod adds is looked up below.
                    Some(k) if k == MISSILE || Craft::of(k).is_some() => None,
                    Some("minecraft:player") => Some(ui::Contact::Person),
                    _ => hostile(host, e).then_some(ui::Contact::Hostile),
                };
                found.extend(what.map(|w| (p, w)));
            }
            if found.len() < 40 { ControlFlow::Continue(()) } else { ControlFlow::Break(()) }
        });
        let mut c = lock(&self.client);
        let near = |p: [f64; 3]| (0..3).all(|i| (p[i] - at[i]).abs() < scope);
        let jets = c.panels.keys().filter(|id| Some(**id) != jet).map(|id| (*id, ui::Contact::Jet));
        let shots = c.makes.iter().map(|m| m.0).filter(|id| !c.shown(*id)).map(|id| (id, ui::Contact::Missile));
        found.extend(jets.chain(shots).filter_map(|(id, what)| {
            let e = host.entity(id)?;
            let kind = e.kind(host).and_then(|k| k.id(host))?;
            let same = if what == ui::Contact::Jet { Craft::of(&kind).is_some() } else { kind == MISSILE };
            Some((e.position(host).filter(|p| same && near(*p))?, what))
        }));
        if let Some(own) = c.own {
            found.extend(c.chasers.iter().map(|m| (m.from(own.pilot.at, 1.0), ui::Contact::Missile)));
        }
        c.contacts = found;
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
                ui::Pick::Stunt(s) => c.stunt = s,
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
        let (mut out, mut words) = (Vec::new(), Vec::<ui::Word>::new());
        let time = c.ticks as f32;
        let mode = rules::tuning(now.craft, c.mode);
        let scope = reach(now.craft);
        let frame = now.craft.frame();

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
            let at = c.own.map_or(now.at, |o| o.pilot.shown());
            let out_there = |way: [f64; 3]| std::array::from_fn(|i| at[i] + way[i] * 400.0 + if i == 1 { hitbox::AXIS } else { 0.0 });
            if let Some(p) = on(out_there(ahead)) {
                ui::nose(&mut out, p, 7.0);
            }
            if !c.stunt && let Some(p) = c.own.and_then(|o| on(out_there(o.pilot.aim.look.ahead()))) {
                ui::aim(&mut out, p, 5.0);
            }
        }
        let mark = host.entity(now.mark).filter(|_| now.lock > 0.0).and_then(|e| {
            let [x, y, z] = e.position_at(host, c.clock.fract() as f32)?;
            Some([x, y + if is_jet(host, e) { hitbox::AXIS } else { 0.9 }, z])
        });
        let mark = mark.unwrap_or(now.target);
        if now.lock > 0.0 && let Some(p) = on(mark) {
            ui::target(&mut out, p, 8.0, now.lock, time);
            let far = far(mark, now.at);
            let text = if now.lock >= 1.0 { format!("LOCK {far:.0}") } else { format!("{far:.0}") };
            words.push(ui::Word::new(text, [p[0], p[1] + 14.0], 0.7, if now.lock >= 1.0 { 0xFFFF5A4A } else { 0xFF66FF88 }, 0.5));
        }

        // Where a missile goes that has nothing to home on: as far along the nose as the ground is, or
        // the building there.
        let place = c.spot.filter(|_| now.lock < 1.0 && now.missiles > 0 && !now.gear).zip(c.own);
        let led = c.darts.iter().any(arms::Dart::led);
        if let Some((spot, own)) = place {
            let at = own.pilot.shown();
            let far = far(spot, at);
            let ahead = own.pilot.drawn().apply([0.0, 0.0, far]);
            if let Some(p) = on(std::array::from_fn(|i| at[i] + ahead[i] + if i == 1 { hitbox::AXIS } else { 0.0 })) {
                ui::ground(&mut out, p, 9.0, led);
                if now.lock <= 0.0 {
                    words.push(ui::Word::new(format!("{far:.0}"), [p[0], p[1] + 12.0], 0.6, if led { 0xFFFFB84A } else { 0xFF66FF88 }, 0.5));
                }
            }
        }

        // The scope: up is where the jet goes.
        let (s, k) = f64::from(now.yaw).to_radians().sin_cos();
        let spots: Vec<_> = c
            .contacts
            .iter()
            .map(|(p, what)| {
                let (x, z) = ((p[0] - now.at[0]) / scope, (p[2] - now.at[2]) / scope);
                ([(-x * k - z * s) as f32, (-x * s + z * k) as f32], *what)
            })
            .collect();
        ui::scope(&mut out, [36.0, 36.0], 28.0, time / 60.0, &spots);
        if let Some(all) = frame.load.laser {
            let left = ((1.0 - now.charge) * all as f32 / 20.0).ceil();
            let (text, color) = if left <= 0.0 { ("LASER READY".to_owned(), 0xFF66FF88) } else { (format!("LASER {left:.0} S"), 0xFF9FB6A8) };
            words.push(ui::Word::new(text, [36.0, 68.0], 0.6, color, 0.5));
        }

        if frame.load.pod {
            let (text, color) = if led { ("POD GUIDING", 0xFFFFB84A) } else if place.is_some() { ("POD ON GROUND", 0xFF66FF88) } else { ("POD", 0xFF9FB6A8) };
            words.push(ui::Word::new(text.to_owned(), [36.0, 68.0], 0.6, color, 0.5));
        }

        // A PC's keys, where the hotbar was.
        let mut foot = h;
        if let Some(names) = &c.names {
            use desk::{Does, Press};
            let shows = desk::Shows { mode: c.mode, view: c.view as u8, smoke: c.smoke, stunt: c.stunt };
            let bar = desk::bar(now.craft.armed());
            let cells = ui::bar([w, h], &bar.map(<[_]>::len));
            for (cell, does) in cells.iter().zip(bar.into_iter().flatten().copied()) {
                let left = match does {
                    Does::Missile => Some(now.missiles),
                    Does::Flares => Some(now.salvos),
                    _ => None,
                };
                let held = match does {
                    Does::Cannon => c.desk.holds,
                    Does::Missile => c.desk.is_down(Press::Missile),
                    Does::Flares => c.desk.is_down(Press::Flares),
                    Does::Smoke => c.desk.is_down(Press::Smoke),
                    Does::Hands => c.desk.is_down(Press::Hands),
                    Does::Speed => c.desk.is_down(Press::Speed),
                    Does::Look => c.desk.looks,
                    Does::Eject => c.leaving > 0,
                    _ => false,
                };
                ui::cell(&mut out, cell, does.icon(shows), held, left != Some(0));
                let ([x, y, wide, tall], cap) = (cell.cap, names.of(does));
                if let Some(button) = cap.button {
                    ui::mouse(&mut out, cell.cap, button);
                } else {
                    let size = (0.62 * cell.k).min((wide - 1.5) / draw.text_width(&cap.text).max(1.0));
                    words.push(ui::Word::new(cap.text.as_str(), [x + wide / 2.0, y + (tall - 7.6 * size) / 2.0], size, 0xFFE9FFF0, 0.5));
                }
                if let Some(n) = left {
                    let [x, y, wide, _] = cell.rect;
                    words.push(ui::Word::new(format!("{n}"), [x + wide - 1.5 * cell.k, y + 1.5 * cell.k], 0.8 * cell.k, 0xFFFFE9B0, 1.0));
                }
                foot = cell.rect[1] - 1.0;
            }
        }

        let mut shown = Vec::new();
        if c.hidden && let Some(layout) = &c.layout {
            let shift = |b: &mut ui::Button| (0..2).for_each(|i| b.at[i] -= margin[i]);
            let grown = |n: usize| ((c.aboard as f32 - 4.0 - n as f32 * 1.5) / 6.0).clamp(0.0, 1.0);
            let (stick, buttons) = layout.buttons(full);
            if let Some(mut b) = stick {
                shift(&mut b);
                ui::throttle(&mut out, &b, c.vector, now.throttle, now.burner, grown(0));
                shown.push(b);
            }
            // A jet without a weapon has no buttons for any.
            let buttons = buttons.into_iter().filter(|b| now.craft.armed() || !matches!(b.icon, ui::Icon::Cannon | ui::Icon::Missile));
            for (n, mut b) in buttons.enumerate() {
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
                shown.push(b.clone());
                if grown < 1.0 {
                    continue;
                }
                let half = b.half[0].min(b.half[1]);
                let name = if b.icon == ui::Icon::Key { b.text.as_str() } else { b.icon.label() };
                if half > 13.0 && !name.is_empty() {
                    let y = if b.icon == ui::Icon::Key { b.at[1] - 3.0 } else { b.at[1] + half * 0.60 };
                    words.push(ui::Word::new(name, [b.at[0], y], (half / 46.0).clamp(0.4, 0.75), 0xFFE9FFF0, 0.5));
                }
                if let Some(n) = count {
                    words.push(ui::Word::new(format!("{n}"), ui::badge(&mut out, &b), 0.85, 0xFFFFE9B0, 0.5));
                }
            }
        }

        // The views, while they change.
        if c.view_named > 0 {
            for (i, r) in ui::strip(w, h, camera::VIEWS.len()).into_iter().enumerate() {
                let on = i == c.view;
                ui::plate(&mut out, r, if on { 0xD01F_4030 } else { 0xA010_1A16 }, if on { 0xFF66_FF88 } else { 0xFF4A_5A52 });
                ui::icon(&mut out, ui::Icon::View(i as u8), [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0], r[3] * 0.42, 1.0);
                if on {
                    words.push(ui::Word::new(format!("{} VIEW", camera::VIEWS[i].name), [w / 2.0, r[1] + r[3] + 4.0], 1.0, 0xFFFFE060, 0.5));
                }
            }
        }
        // The instruments.
        let best = mode.top() as f32;
        let reading = ui::Reading {
            speed: now.speed * mode.shown,
            part: now.speed / best.max(0.1),
            mach: now.speed / SOUND as f32,
            height: now.at[1] as f32,
            thrust: now.throttle,
            burner: now.burner,
            hull: 1.0 - now.damage / 100.0,
        };
        ui::dials(&mut out, &mut words, [w, h], foot, &reading);
        let blinks = c.ticks / 4 % 2 == 0;
        // On a PC it says which key.
        let key = |does| c.names.as_ref().map(|n| n.text(does));
        let told = |to: &str, or: &'static str, does| key(does).map_or(or.to_owned(), |k| to.replace("{}", k));
        use desk::Does;
        let flares = told("MISSILE!   FLARES: {}", "MISSILE - FLARES!", Does::Flares);
        let stall = told("STALL - HOLD {}", "STALL - THROTTLE UP", Does::Faster);
        let burner = told("PRESS {} AGAIN: AFTERBURNER", "STICK UP: AFTERBURNER", Does::Faster);
        let eject = told("HOLD {} TO EJECT", "", Does::Eject);
        let loose = c.own.is_some_and(|o| o.pilot.flight.loose > 0.6 && o.pilot.flight.astray() > 25.0);
        let start = told("HOLD {} TO TAKE OFF    MOUSE: STEER", "HOLD THE STICK UP TO TAKE OFF    DRAG TO STEER", Does::Faster);
        let (text, size, color) = match () {
            () if now.pull_up => (if blinks { "PULL UP" } else { "" }, 1.8, 0xFFFF3030),
            () if now.hunted => (if blinks { flares.as_str() } else { "" }, 1.5, 0xFFFF3030),
            () if c.leaving > 0 => (eject.as_str(), 1.3, 0xFFFF5050),
            () if loose => ("", 1.0, 0),
            () if !now.gear && now.stalling => (stall.as_str(), 1.3, 0xFFFF5050),
            () if c.changed.1 > 0 => (c.changed.0, 1.2, 0xFFFFE060),
            () if c.announce > 0 => (mode.name, 1.5, 0xFFFFE060),
            () if now.chutes && now.craft == Craft::Blackbird => ("BRAKE PARACHUTE", 1.1, 0xFF66FF88),
            () if now.chutes => ("BRAKE PARACHUTES", 1.1, 0xFF66FF88),
            () if now.gear && now.speed < 0.05 => (start.as_str(), 1.0, 0xFFE9FFF0),
            () if now.gear && f64::from(now.speed) >= mode.takeoff => ("PULL UP TO TAKE OFF", 1.2, 0xFFFFE060),
            () if now.guided => (if mode.radar { "TERRAIN RADAR" } else { "AUTO PULL-UP" }, 1.0, 0xFF66FF88),
            () if now.armed && !now.burner => (burner.as_str(), 1.2, 0xFFFF8A30),
            () => ("", 1.0, 0),
        };
        if !text.is_empty() {
            let room = [draw.text_width(text) * size, 9.0 * size];
            let y = ui::free_row(&shown, w / 2.0, room, [0.78, 0.86, 0.70, 0.62].map(|part| foot * part));
            words.push(ui::Word::new(text, [w / 2.0, y], size, color, 0.5));
        }
        // Aboard: which jet, and what a phone without the buttons for it does instead.
        if (6..70).contains(&c.aboard) {
            words.push(ui::Word::new(frame.name, [w / 2.0, h * 0.25], 2.0, 0xFF66FF88, 0.5));
        }
        // Above the jet as it rears up, and not across it.
        if loose {
            words.push(ui::Word::new("COBRA", [w / 2.0, h * 0.25], 1.6, 0xFFFFE060, 0.5));
        }
        // And the trick it knows.
        if c.aboard < 160 && mode.loose.is_some() {
            let trick = told("COBRA: HOLD {} AND PULL UP HARD", "COBRA: STICK DOWN AND DRAG UP HARD", Does::Slower);
            words.push(ui::Word::new(trick, [w / 2.0, h * 0.25 + 36.0], 1.0, 0xFFFFE060, 0.5));
        }
        if c.aboard < 160 && !now.craft.armed() {
            words.push(ui::Word::new("NO WEAPONS: OUTRUN THEM", [w / 2.0, h * 0.25 + 36.0], 1.0, 0xFFFFE060, 0.5));
        }
        if c.hidden && c.aboard < 160 && c.layout.as_ref().is_some_and(ui::Layout::gestures) {
            let taps = if now.craft.armed() { "TAP THE SKY: FLARES   HOLD: MISSILE" } else { "TAP THE SKY: FLARES" };
            words.push(ui::Word::new(taps, [w / 2.0, h * 0.25 + 24.0], 1.0, 0xFFE9FFF0, 0.5));
        }
        drop(c);
        for (q, color) in out {
            draw.quad(q, color);
        }
        for word in words {
            let x = word.at[0] - draw.text_width(&word.text) * word.size * word.left;
            draw.text_scaled(&word.text, [x, word.at[1]], word.size, word.color, true);
        }
    }
}

/// How far the scope of a jet reaches.
fn reach(craft: Craft) -> f64 {
    craft.frame().load.sees * 0.8
}

/// Whether the seeker and the scope take it for an enemy.
fn hostile(host: &dyn Host, e: EntityRef) -> bool {
    e.kind(host).is_some_and(|k| {
        k.category(host) == Some(MobCategory::Monster) || k.id(host).as_deref() == Some("minecraft:ender_dragon")
    })
}

/// Whether it lives no more.
fn gone(host: &dyn Host, e: EntityRef) -> bool {
    host.living(e).and_then(|l| l.health(host)).is_some_and(|h| h <= 0.0)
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
    let kind = craft(host, jet);
    if jet.discard(host)
        && player.is_creative(host) != Some(true)
        && let Some(craft) = kind
        && let Ok(id) = Identifier::parse(craft.frame().id)
        && let Some(item) = host.item_key(&id)
        && let Some(stack) = ItemStack::new(item, 1)
    {
        let _ = player.give_stack(host, stack);
    }
}

/// Where the pilot sits in a jet that is `at` and points so.
fn seat(craft: Craft, at: [f64; 3], yaw: f32, pitch: f32) -> [f64; 3] {
    let ahead = rules::forward(yaw, pitch);
    let [up, along] = craft.frame().seat;
    std::array::from_fn(|i| at[i] + ahead[i] * along + if i == 1 { up } else { 0.0 })
}

/// Which kind of jet it is, if it is one.
fn craft(host: &dyn Host, entity: EntityRef) -> Option<Craft> {
    entity.kind(host).and_then(|k| k.id(host)).and_then(|k| Craft::of(&k))
}

fn is_jet(host: &dyn Host, entity: EntityRef) -> bool {
    craft(host, entity).is_some()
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
        for craft in Craft::ALL {
            let mut jet = Item::new(craft.frame().id, "minecraft:stick");
            jet.max_stack_size = Some(1);
            event.register(jet).expect("the jet's item");
        }
    }

    /// The jets are with the tools in the creative inventory.
    fn build_creative_mode_tab_contents(&self, host: HostSide<'_>, event: &mut BuildCreativeModeTabContentsEvent<'_>) {
        if event.tab != "minecraft:tools_and_utilities" {
            return;
        }
        let host: &dyn Host = match &host {
            HostSide::Server(h) => &**h,
            HostSide::Client(h) => &**h,
        };
        for craft in Craft::ALL {
            if let Some(item) = Identifier::parse(craft.frame().id).ok().and_then(|id| host.item_key(&id)) {
                let _ = event.output.insert(
                    CreativeTabPlacement::Last,
                    ItemStack::of(item),
                    CreativeTabVisibility::Both,
                );
            }
        }
    }

    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        if let Ok(kept) = Kept::new(r) {
            let _ = self.kept.set(kept);
        }
        if !phone() {
            for (id, key) in desk::OWN {
                let label = format!("key.mobile_fighters.{id}");
                r.register_key_mapping(KeyRegistration::new(id, key).label(&label).context(KeyConflictContext::InGame));
            }
        }
        for craft in Craft::ALL {
            let [up, along] = craft.frame().seat;
            r.declare_general_entity(
                craft.frame().key,
                GeneralEntityCategory::Misc,
                2.6,
                2.4,
                Some([0.0, up, along]),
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
        }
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
            // As long as it looks: smaller ones the game draws only close by.
            3.2,
            3.2,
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
        r.entity_part(MISSILE, MissilePart { server: self.server.clone(), blast: self.blast.clone(), hunter: self.hunter.clone(), cue: self.cue.clone() });
        let tracer = r.particle_key("minecraft:crit");
        let hit = r.particle_key("minecraft:poof");
        let part = JetPart {
            craft: Craft::default(),
            server: self.server.clone(),
            client: self.client.clone(),
            panel: self.panel.clone(),
            blast: self.blast.clone(),
            cue: self.cue.clone(),
            chute: self.chute.clone(),
            ahead: self.ahead.clone(),
            afar: self.afar.clone(),
            tracer,
            hit,
            radar: Arc::default(),
            survey: Arc::default(),
            blocks: Arc::default(),
        };
        for craft in Craft::ALL {
            r.entity_part(craft.frame().id, JetPart { craft, ..part.clone() });
        }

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
        let hunter = v1.play_to_client_typed::<Hunter>(
            PayloadId("mobile_fighters:hunter".into()),
            move |told, _| {
                lock(&client).hunted(told);
                Ok(())
            },
        );
        let _ = self.hunter.set(hunter);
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
        let client = self.client.clone();
        let ahead = v1.play_to_client_typed::<Ahead>(
            PayloadId("mobile_fighters:ahead".into()),
            move |ahead, _| {
                let mut c = lock(&client);
                if c.riding == Some(ahead.jet) {
                    c.told = Some(ahead.told());
                }
                Ok(())
            },
        );
        let _ = self.ahead.set(ahead);
        let client = self.client.clone();
        let afar = v1.play_to_client_typed::<Lands>(
            PayloadId("mobile_fighters:afar".into()),
            move |lands, _| {
                let mut c = lock(&client);
                for piece in lands.pieces.iter().filter(|p| p.sound()) {
                    if c.mine.is_none_or(|m| m.jet == piece.jet) {
                        c.far.take(piece.tile(), piece.spots());
                    }
                }
                Ok(())
            },
        );
        let _ = self.afar.set(afar);
        let _ = self.stick.set(up);
        let _ = self.panel.set(down);
    }

    fn register_entity_renderers(
        &self,
        _: &RegistrationContext,
        event: &mut RegisterEntityRenderersEvent<'_>,
    ) {
        for craft in Craft::ALL {
            event.renderers.register(craft.frame().id.into(), Arc::new(JetRenderer { craft, client: self.client.clone() }));
        }
        event.renderers.register(FIREBALL.into(), Arc::new(FireballRenderer));
        event.renderers.register(MISSILE.into(), Arc::new(MissileRenderer(self.client.clone())));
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
        let Some(craft) = craft_in(known, stack).filter(|_| click.hit.face == [0, 1, 0]) else {
            return Flow::Continue;
        };
        *event.cancellation_result = match host {
            HostSide::Server(host) => {
                let parked = host
                    .player(click.player)
                    .and_then(|p| park(host, p, craft, click.pos, click.hand, stack));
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

    /// A key of a PC went down. It may be up again before anyone looks.
    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        use desk::{Key, Press};
        if phone() || event.action != KeyAction::Press || host.observed_screen_id().is_some() || lock(&self.client).riding.is_none() {
            return;
        }
        for press in Press::ALL {
            let hit = match press.does().key() {
                Key::Game(k) => host.vanilla_key_mapping(k).ok().and_then(|m| m.binding(host).ok()).is_some_and(|b| b == event.key),
                Key::Own(k) => host.mod_key_mapping(MOD, k).ok().and_then(|m| m.binding(host).ok()).is_some_and(|b| b.0 == event.key && b.1 == ClientModifiers::default()),
            };
            if hit {
                lock(&self.client).desk.press(press);
            }
        }
    }

    /// Climbing in: right-click, or a tap on a phone.
    fn entity_interact(
        &self,
        host: HostSide,
        event: &mut EntityInteractEvent<'_>,
    ) -> Option<InteractionResult> {
        if Craft::of(event.kind).is_none() || event.hand != Hand::Main {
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
        let _ = level.visit_entities_in(host, from.map(|v| v - LONGEST), from.map(|v| v + LONGEST), &mut |e| {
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
            // Nothing is dug or used from the cockpit. On a phone Attack is a missile and Use is
            // flares; on a PC they are the cannon and a missile, and Jump is flares.
            let mut c = lock(&self.client);
            if c.riding.is_some() {
                let which = match event.key {
                    InteractionKey::Attack => 0,
                    InteractionKey::Use => 1,
                    _ => return Flow::Continue,
                };
                if !phone() {
                    if event.attempt == InteractionAttempt::Press {
                        c.desk.click(!strike);
                    }
                    return Flow::Cancel;
                }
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
        host: &dyn ClientHost,
        event: &mut MovementInputUpdateEvent<'_>,
    ) {
        let screen = host.observed_screen_id().is_some();
        let mut c = lock(&self.client);
        let keys = &mut event.input.key_presses;
        keys.sneak = c.sneaks(keys.sneak, screen);
        if !phone() {
            keys.sneak = c.leaves(keys.sneak);
        }
        (c.keys, c.vector) = (*keys, event.input.move_vector);
    }

    /// The game has just settled where it draws its player in the frames to come. It may yet move
    /// them before the tick is over, but not in the picture.
    fn player_tick_post(&self, side: HostSide, event: &mut PlayerTickPostEvent) {
        let HostSide::Client(host) = side else { return };
        if host.local_player() != Some(event.player) {
            return;
        }
        let at = |partial| event.player.entity().position_at(host, partial);
        lock(&self.client).body = at(0.0).zip(at(1.0)).map(|(a, b)| [a, b]);
    }

    fn level_tick_post(&self, side: HostSide, event: &mut LevelTickPostEvent) {
        if let HostSide::Server(host) = side {
            self.hang(host, event.level);
            // One taken away other than by a crash: its pilot is told, or their client would fly on.
            let lost: Vec<_> = lock(&self.server).jets.extract_if(|jet, j| j.level == Some(event.level) && jet.level(host).is_none()).collect();
            for (jet, state) in lost {
                released(host, &self.panel, jet, state.pilot);
            }
            let booms: Vec<_> = lock(&self.server).booms.extract_if(.., |b| b.level == event.level).collect();
            for boom in booms {
                lock(&self.server).bursting = boom.hit.is_some();
                let ruin = boom.go_off(host);
                let mut s = lock(&self.server);
                s.bursting = false;
                s.ruins.extend(ruin);
            }
            self.crumble(host, event.level);
        }
    }

    /// A missile that goes off near a jet is its hull's to bear, not its pilot's.
    fn living_incoming_damage(&self, _: &mut dyn HitHost, event: &mut LivingIncomingDamageEvent<'_>) -> Flow {
        let s = lock(&self.server);
        if s.bursting && s.jets.values().any(|j| j.pilot.is_some_and(|p| p.id() as i32 == event.entity)) {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn register_render_pipelines(&self, _: &RegistrationContext, event: &mut RegisterRenderPipelinesEvent<'_>) {
        looks::register(event);
    }

    fn client_setup(&self, host: &mut dyn ClientSetupContext, _: &mut ClientSetupEvent) {
        self.look_up(host.render_assets());
    }

    fn client_resources_reloaded(&self, host: &dyn ClientReloadHost, _: &mut ClientResourcesReloadedEvent) {
        self.look_up(host.render_assets());
    }

    /// Every biome's tints as the game has them. They are only read.
    fn biome_colors(&self, _: &dyn ClientHost, event: &mut BiomeColorsEvent<'_>) {
        let name = event.biome.strip_prefix("minecraft:").unwrap_or(event.biome);
        lock(&self.tints).insert(name.to_owned(), *event.colors);
    }

    /// The far land goes in with the game's own.
    fn prepare_render_buffers(&self, _: &dyn ClientHost, event: &mut PrepareRenderBuffersEvent<'_>) {
        *lock(&self.ground) = None;
        let Some(pipeline) = lock(&self.looks).land else { return };
        let mut c = lock(&self.client);
        if c.riding.is_none() {
            return;
        }
        let ticks = c.ticks;
        // Made anew, all of them, as when the player looks further: none is there until it is back.
        if event.view.sections.iter().all(|s| s.empty) {
            c.there.clear();
        }
        for s in event.view.sections.iter().filter(|s| !s.empty) {
            c.there.entry((s.origin[0] >> 4, s.origin[2] >> 4)).or_insert(land::Shown::now(ticks)).last = ticks;
        }
        if c.far.is_empty() || !c.lands {
            return;
        }
        let eye = event.view.camera_position();
        let (bytes, under) = (c.far.vertices(eye, c.room(eye)), c.palette.under());
        drop(c);
        let n = (bytes.len() / land::CORNER) as u32;
        let stage = RenderLevelStage::AfterOpaqueBlocks;
        let colors = DrawBindings::new().inline_uniform(looks::COLORS, &under);
        *lock(&self.ground) = event.context.draw_vertices(stage, pipeline, &[&bytes], None, MeshDraw::vertices(0..n), &colors).ok();
    }

    fn render_level_stage(&self, _: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
        if event.stage == RenderLevelStage::AfterOpaqueBlocks
            && let Some(batch) = lock(&self.ground).take()
            && let Some(pass) = event.context.world_pass()
        {
            let _ = pass.draw(batch);
        }
    }

    /// With the far land in view the game's own fog stands back to where that ends.
    fn render_fog(&self, _: &dyn ClientHost, event: &mut RenderFogEvent<'_>) {
        let c = lock(&self.client);
        if c.riding.is_some() && c.lands && !c.far.is_empty() && matches!(event.fog_type, FogType::Atmospheric) {
            let fog = &mut *event.fog;
            (fog.render_distance_start, fog.render_distance_end) = (land::RANGE * 0.10, land::RANGE * 0.96);
            fog.environmental_start = fog.environmental_start.max(fog.render_distance_start);
            fog.environmental_end = fog.environmental_end.max(fog.render_distance_end);
        }
    }

    /// The pilot's jet is flown up to this very frame, just before it is drawn.
    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        if !phone() {
            self.see(host);
        }
        self.fly(host, event.world_partial_tick.into());
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let player = host.local_player().map(|p| p.entity());
        let jet = player
            .and_then(|p| p.vehicle(host))
            .filter(|v| is_jet(host, *v));
        let world = player.and_then(|p| p.level(host));
        let toggles = host.input_options().toggle_sprint;
        let down = ["key.attack", "key.use"]
            .map(|k| host.vanilla_key_mapping(k).ok().and_then(|m| m.is_down(host).ok()).unwrap_or(false));
        let was = {
            let mut c = lock(&self.client);
            c.ticks = c.ticks.wrapping_add(1);
            let was = c.riding;
            if std::mem::replace(&mut c.world, world) != world {
                // Sent to another world: a jet out of sight is not there.
                c.mine = None;
            }
            c.riding = c.settle(jet.map(|j| j.id()), |id| host.entity(id).is_some());
            c.fade();
            if was.is_none() && c.riding.is_some() {
                // Sprint held while climbing in is not a press.
                c.sprint = c.keys.sprint;
                c.announce = 60;
            } else if c.riding.is_some() && phone() {
                c.sprint_key(toggles);
            }
            if player.is_none() {
                c.panels.clear();
                c.drawn.clear();
                c.wheels.clear();
                c.blasts.clear();
                c.chutes.clear();
                c.flares.clear();
                c.salvos.clear();
                c.darts.clear();
                c.chasers.clear();
                c.trails.clear();
                (c.mine, c.riding, c.bridged) = (None, None, false);
                c.heard.clear();
            }
            if was != c.riding {
                c.spent |= c.riding.is_none() && c.keys.sneak;
                let over = c.riding.is_none() && c.own.is_some_and(|o| o.ended);
                c.after = c.shot.filter(|_| over).map(|shot| Aftermath { shot, left: LINGERS, died: false });
                if c.riding.is_none() && !over {
                    c.far.clear();
                }
                // What they let go is the server's to show from here on.
                c.darts.clear();
                c.chasers.clear();
                c.mirrored.clear();
                (c.own, c.shot, c.told, c.held, c.dragged) = (None, None, None, None, [0.0; 2]);
                c.clock = f64::from(c.ticks);
            }
            was
        };
        let watched = {
            let dead = player.is_some_and(|p| gone(host, p));
            let at = player.and_then(|p| p.position(host));
            let mut c = lock(&self.client);
            let (had, mut after) = (c.after.is_some(), c.after);
            let holds = after.as_mut().is_some_and(|a| a.holds(dead, at.is_some_and(|p| far(p, a.shot.at) < 96.0)));
            c.after = after.filter(|_| holds);
            if had {
                c.shot = c.after.map(|a| a.shot);
                if !holds && c.riding.is_none() {
                    c.far.clear();
                }
            }
            had && !holds
        };
        // The pilot's jet, up to this very tick: so the server hears of it evenly.
        let pull_up = self.fly(host, 0.0);
        let spot = self.spot(host);
        lock(&self.client).spot = spot;
        let (boarded, left, keys, vector, mode, hidden, fires, [launch, flare], smoke, cues) = {
            let mut c = lock(&self.client);
            if let Some(own) = &mut c.own {
                own.pull_up = pull_up;
            }
            c.aboard = if c.riding.is_some() { c.aboard.saturating_add(1) } else { 0 };
            // What was held on climbing in is let go first.
            let (went, fired) = c.desk.take();
            let pressed = match c.aboard > 1 {
                false => {
                    c.held_keys = down;
                    [false; 2]
                }
                true if phone() => c.press(down),
                true => {
                    use desk::Press;
                    if went[Press::Speed as usize] {
                        c.next_mode();
                    }
                    if went[Press::Smoke as usize] {
                        c.puff();
                    }
                    if went[Press::Hands as usize] {
                        c.swap_hands();
                    }
                    [went[Press::Missile as usize], went[Press::Flares as usize]]
                }
            };
            c.pressed = [false; 2];
            let fires = if phone() { c.keys.jump } else { fired && c.aboard > 1 };
            let cues = c.note(pressed);
            c.glide();
            if c.riding.is_none() {
                c.contacts.clear();
            }
            let hidden = c.riding.filter(|_| c.bridged).and_then(|j| c.panels.get(&j)).map(|p| p.1);
            (
                was.is_none() && c.riding.is_some(),
                was.is_some() && c.riding.is_none(),
                c.keys,
                c.vector,
                c.mode,
                hidden,
                fires,
                pressed,
                c.smoke,
                cues,
            )
        };
        lock(&self.cues).extend(cues);
        self.keep(host);
        self.dye(host);
        self.lay(host);
        self.show(host);
        self.dress(host);
        self.listen(host);
        self.sing(host);
        // The whole jet in view on boarding; the camera key still changes it.
        if boarded {
            lock(&self.client).looked = Some(host.camera_type());
            host.set_camera_type(CameraType::ThirdPersonBack);
        } else if left || watched {
            // As it was before, but not over the view of a parachute that is already open, or of the
            // jet's own end.
            let (holds, looked) = {
                let c = lock(&self.client);
                (c.hanging || c.after.is_some(), c.looked.unwrap_or(CameraType::FirstPerson))
            };
            if !holds {
                host.set_camera_type(looked);
            }
            host.mod_screen_close(MOD);
        }
        let (Some(player), Some(channel)) = (player, self.stick.get()) else {
            return;
        };
        // The pilot's view is held to the jet's heading. What moved it since is a drag, and flies.
        let look = player.rotation(host).unwrap_or_default();
        if left {
            let _ = host.set_local_rotation(look[0], 0.0);
        }
        let word = {
            let mut c = lock(&self.client);
            c.finger(look);
            c.held = None;
            let asks = [fires, hidden.is_some() && keys.sneak];
            c.word(boarded, asks).filter(|_| jet.is_some() || hidden.is_some())
        };
        if jet.is_none() && hidden.is_none() {
            return;
        }
        if let Some(p) = hidden {
            let seat = seat(p.craft, p.at, p.yaw, p.pitch);
            let _ = player.set_pos(host, [seat[0], seat[1] - FEET, seat[2]]);
            let _ = player.set_delta_movement(host, [0.0; 3]);
        }
        {
            let mut c = lock(&self.client);
            let heading = c.riding.and_then(|j| c.panels.get(&j)).map_or(look[0], |p| p.1.yaw);
            let held = if host.set_local_rotation(heading, 0.0).is_ok() { [heading, 0.0] } else { look };
            c.held = Some(held);
        }
        let Some(word) = word else { return };
        let [side, throttle] = rules::shape(vector);
        let _ = channel.send(host, &Stick { throttle, side, mode, launch, flare, smoke, ..word });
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

    /// What this mod's own shader draws. And crouching near a jet shows its hitboxes.
    fn submit_custom_geometry(&self, host: &dyn ClientHost, event: &mut SubmitCustomGeometryEvent<'_>) {
        self.paint(host, event);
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

    /// The pilot looks from where the jet's camera is, and a blow shakes the picture.
    fn compute_camera_angles(&self, _: &dyn ClientHost, event: &mut ComputeCameraAnglesEvent) {
        let c = lock(&self.client);
        if let Some(shot) = c.shot {
            [event.yaw, event.pitch, event.roll] = shot.turn.angles(event.yaw);
        }
        if c.shake > 0.01 && !c.calm {
            let t = (c.ticks % 10_000) as f32 + event.partial;
            event.roll += (t * 2.3).sin() * c.shake * 3.0;
            event.pitch += (t * 2.9).sin() * c.shake * 1.8;
        }
    }

    fn camera_position(&self, _: &dyn ClientHost, event: &mut CameraPositionEvent<'_>) {
        if let Some(shot) = lock(&self.client).shot {
            let _ = event.position.set(shot.at.map(Some));
        }
    }

    /// Wider at speed, as far as the player's own setting for such effects goes.
    fn compute_fov(&self, _: &dyn ClientHost, event: &mut ComputeFovEvent) {
        let c = lock(&self.client);
        if let Some(shot) = c.shot {
            let wide = if shot.wide > 0.0 { shot.wide * c.widens } else { shot.wide };
            event.degrees = (event.degrees * (1.0 + wide)).clamp(10.0, 140.0);
        }
    }

    fn compute_fov_modifier(&self, _: &dyn ClientHost, event: &mut ComputeFovModifierEvent) {
        let mut c = lock(&self.client);
        c.widens = event.effect_scale.clamp(0.0, 1.0);
        if c.shot.is_some() {
            event.modifier = 1.0;
        }
    }

    /// The view is from outside: what the pilot's own head is in does not cover it.
    fn extract_block_screen_effect(&self, _: &dyn ClientHost, _: &mut ExtractBlockScreenEffectEvent<'_>) -> Flow {
        let c = lock(&self.client);
        if c.shot.is_some() || c.after.is_some() { Flow::Cancel } else { Flow::Continue }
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
                // The frame is at the pilot's feet and turned with them. The jet is where it was
                // just flown to, whatever the game makes of its pilot's place.
                let feet = c.body.map(|[a, b]| {
                    let t = f64::from(event.player.partial);
                    std::array::from_fn::<f64, 3, _>(|i| a[i] + (b[i] - a[i]) * t)
                });
                let [yaw, pitch, _] = turn.angles(now.yaw);
                let by: [f64; 3] = match (c.own, feet) {
                    (Some(own), Some(feet)) => {
                        let at = own.pilot.shown();
                        std::array::from_fn(|i| at[i] - feet[i])
                    }
                    _ => {
                        let up = seat(now.craft, [0.0; 3], yaw, pitch);
                        [-up[0], FEET - up[1], -up[2]]
                    }
                };
                let draw = &mut *event.draw;
                let level = host.local_player().and_then(|p| p.entity().level(host));
                // Asked for where the game takes the light from: at the pilot.
                if let Some((level, at)) = level.zip(feet) {
                    c.light = daylight(draw.light(), c.light, seen::sky(host, level, at));
                    draw.set_light(c.light);
                }
                // Nothing of it is left in its own fireball.
                if !c.own.is_some_and(|o| o.ended) {
                    draw.push();
                    draw.rotate_about([0.0, 1.0, 0.0], event.player.body_yaw, [0.0; 3]);
                    draw.translate(by.map(|v| v as f32));
                    draw_jet(draw, now, c.stance(jet, event.player.partial), turn, event.player.age);
                    draw.pop();
                }
                for (d, feet) in c.darts.iter().filter_map(|d| Some((d, feet?))) {
                    let at = d.after(event.player.partial.into());
                    let [yaw, pitch] = arms::angles(d.go);
                    draw.push();
                    draw.rotate_about([0.0, 1.0, 0.0], event.player.body_yaw, [0.0; 3]);
                    draw.translate(std::array::from_fn(|i| (at[i] - feet[i]) as f32));
                    draw_missile(draw, d.craft, d.n, d.age as f32 + event.player.partial, yaw, pitch);
                    draw.pop();
                }
                for (m, own, feet) in c.chasers.iter().filter_map(|m| Some((m, c.own?, feet?))) {
                    let at = m.from(own.pilot.shown(), event.player.partial.into());
                    let [yaw, pitch] = arms::angles(m.told.go);
                    draw.push();
                    draw.rotate_about([0.0, 1.0, 0.0], event.player.body_yaw, [0.0; 3]);
                    draw.translate(std::array::from_fn(|i| (at[i] - feet[i]) as f32));
                    draw_missile(draw, m.told.craft, m.told.n, m.age as f32 + event.player.partial, yaw, pitch);
                    draw.pop();
                }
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
        let (view, mode, stunt, smoke) = {
            let mut c = lock(&self.client);
            c.menu = size;
            (c.view, c.mode, c.stunt, c.smoke)
        };
        let menu = flight_menu(size);
        let mut out = Vec::new();
        ui::plate(&mut out, menu.frame, 0xE00C_1512, 0xFF66_FF88);
        for t in &menu.tiles {
            let [x, y, w, h] = t.rect;
            let on = match t.pick {
                ui::Pick::View(v) => v == view,
                ui::Pick::Mode(m) => m == mode,
                ui::Pick::Stunt(s) => s == stunt,
                ui::Pick::Smoke(s) => s == smoke,
                _ => false,
            };
            let under = !phone() && t.holds(event.screen.mouse);
            let fill = if on { 0xD01F_4030 } else if under { 0xE028_3C33 } else { 0xC016_211C };
            ui::plate(&mut out, t.rect, fill, if on { 0xFF66_FF88 } else if under { 0xFFE9_FFF0 } else { 0xFF4A_5A52 });
            ui::icon(&mut out, t.icon, [x + w / 2.0, y + h * 0.38], h * 0.30, 1.0);
        }
        for (q, color) in out {
            event.draw.quad(q, color);
        }
        let title = lock(&self.client).flies().frame().name;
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

    /// The bag's key closes the flight menu, as it opened it.
    fn screen_key_pressed_pre(&self, host: &mut dyn ClientHost, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
        let bag = host.vanilla_key_mapping("key.inventory");
        let its = bag.is_ok_and(|bag| bag.binding(host).is_ok_and(|key| key == event.key));
        if event.screen.mod_screen != Some(MOD) || event.repeat || !its {
            return Flow::Continue;
        }
        host.mod_screen_close(MOD);
        Flow::Cancel
    }

    /// Over everything else of the HUD.
    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        self.dazzle(host, &mut *event.draw);
        // A HUD the player hid stays hidden.
        if host.playing() && (lock(&self.client).hidden || host.hud_mode() == HudMode::AllVisible) {
            self.glass(host, &mut *event.draw);
        }
    }

    /// In the jet its own instruments are in the place of what the game shows of someone on foot.
    fn gui_layer_pre(&self, _: &dyn ClientHost, event: &mut GuiLayerPreEvent<'_>) -> Flow {
        const ON_FOOT: [&str; 10] = [
            "hotbar", "overlay_message", "contextual_info_bar", "player_health", "food_level", "armor_level", "air_level",
            "vehicle_health", "selected_item_name", "crosshair",
        ];
        let theirs = event.layer.strip_prefix("minecraft:").is_some_and(|l| ON_FOOT.contains(&l));
        if theirs && lock(&self.client).riding.is_some() { Flow::Cancel } else { Flow::Continue }
    }
}

/// The flight menu for a screen of `size`.
fn flight_menu(size: [f32; 2]) -> ui::Menu {
    let views: Vec<_> = camera::VIEWS.iter().map(|v| v.name).collect();
    let modes: Vec<_> = rules::MODES.iter().map(|m| m.name).collect();
    ui::menu(size, &views, &modes)
}

/// The kind of jet that `stack` holds the item of.
fn craft_in(host: &dyn Host, stack: &ItemStack) -> Option<Craft> {
    stack.item().id(host).and_then(|id| Craft::of(&id))
}

/// Parks a jet on top of block `pos`, facing where the player looks, and takes the item used.
fn park(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    craft: Craft,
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
    let jet = level.spawn_entity(host, craft.frame().id, [x + 0.5, y + 1.0, z + 0.5], &spawn)?;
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

/// What the server does with each jet: one of these for every kind, and what they share for all.
#[derive(Clone)]
struct JetPart {
    craft: Craft,
    server: Arc<Mutex<ServerState>>,
    client: Arc<Mutex<ClientState>>,
    panel: Arc<OnceLock<ToClient<Panel>>>,
    blast: Arc<OnceLock<ToClient<Blast>>>,
    cue: Arc<OnceLock<ToClient<Cue>>>,
    chute: Arc<OnceLock<ToClient<Chute>>>,
    ahead: Arc<OnceLock<ToClient<Ahead>>>,
    afar: Arc<OnceLock<ToClient<Lands>>>,
    tracer: ParticleKey,
    hit: ParticleKey,
    /// Started by the first jet that flies fast enough to need it.
    radar: Arc<OnceLock<Option<radar::Radar<LevelRef>>>>,
    /// Started by the first jet that is boarded.
    survey: Arc<OnceLock<Option<land::Survey<LevelRef>>>>,
    blocks: Arc<OnceLock<Arc<land::Blocks>>>,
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

    /// Plays a sound of the jet's to others only: its pilot's client has played it already.
    fn others(&self, host: &mut dyn ServerHost, level: LevelRef, pilot: Option<EntityRef>, sound: &str, at: [f64; 3], volume: f32, pitch: f32) {
        let player = pilot.and_then(|p| host.living(p)).and_then(|l| l.player(host));
        let _ = level.play_sound(host, sound, at, SoundSource::Neutral, volume, pitch, player);
    }

    fn gun(&self, host: &mut dyn ServerHost, jet: EntityRef, pilot: EntityRef, from: [f64; 3], aim: [f64; 3]) {
        let Some(level) = jet.level(host) else { return };
        let Some(gun) = &self.craft.frame().gun else { return };
        let far: [f64; 3] = std::array::from_fn(|i| from[i] + aim[i] * gun.range);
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
            let was = gone(host, hit.entity);
            for kind in ["mobile_fighters:cannon", "minecraft:mob_projectile"] {
                if hit.entity.hurt(host, kind, gun.harm, Some(jet), Some(pilot)) == Some(true) {
                    break;
                }
            }
            if !was
                && gone(host, hit.entity)
                && let Some(player) = host.living(pilot).and_then(|l| l.player(host))
                && let Some(channel) = self.cue.get()
            {
                let _ = channel.send(host, player, &Cue::new("voice_splash", 0.95));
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
    /// pilot is shown of it. The jet is so far `above` the land.
    #[allow(clippy::too_many_arguments)]
    fn fight(&self, host: &mut dyn ServerHost, jet: EntityRef, pilot: Option<EntityRef>, stick: Stick, pose: hitbox::Pose, go: [f64; 3], rest: bool, above: f64) -> (f32, [f64; 3]) {
        let load = &self.craft.frame().load;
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
        // Without a weapon there is nothing to aim.
        let hunts = armed && self.craft.armed();
        let mut target = held.filter(|_| hunts);
        if hunts && (age % 3 == 0 || target.is_some()) {
            // Everything ahead, now and then; the one in hand, every tick.
            let mut best: Option<(f64, EntityRef)> = None;
            let mut seen = Vec::new();
            if age % 3 == 0 {
                let c: [f64; 3] = std::array::from_fn(|i| from[i] + aim[i] * load.sees / 2.0);
                let r = load.sees * load.wide();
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
                if let Some(worth) = arms::worth(load, from, aim, at, Some(e) == now)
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
        // What is on the ground ahead, for a missile without a target, and for one that is led there.
        let spot = {
            let s = lock(&self.server);
            let asked = stick.launch || s.jets.get(&jet).zip(stick.flown).is_some_and(|(j, f)| f.fired[0] != j.launched);
            asked || load.pod && s.shots.values().any(|m| m.jet == jet && m.spot.is_some())
        };
        let to = std::array::from_fn(|i| from[i] + aim[i] * arms::REACHES);
        let spot = if spot && hunts { ground(host, level, from, to, CollisionContext::Entity(jet)) } else { None };
        let locks = load.locks(target.and_then(|t| craft(host, t.0)));
        let locked = target.filter(|t| t.1 >= locks);
        let (launched, flared, count, left) = {
            let mut s = lock(&self.server);
            let Some(j) = s.jets.get_mut(&jet) else { return (0.0, [0.0; 3]) };
            (j.target, j.spot) = (target, spot);
            // A client that flies its jet has counted what it let go, and none of it is lost on
            // the way, however many words of it come at once.
            let due = stick.flown.map(|f| [f.fired[0].wrapping_sub(j.launched), f.fired[1].wrapping_sub(j.flared)]);
            let [launch, flare] = due.map_or([stick.launch, stick.flare], |d| d.map(|n| n > 0));
            let launched = armed && launch && j.rack.launch();
            let flared = armed && flare && j.rack.flare();
            if flared {
                j.drawing = j.age + arms::DRAWS;
            }
            // What cannot go is struck off, but for a missile that only waits for the last.
            let waits = armed && j.rack.missiles > 0 && due.is_some_and(|d| d[0] <= load.missiles);
            j.launched = match due {
                Some([n, _]) if n > 0 && !launched && !waits => j.launched.wrapping_add(n),
                _ => j.launched.wrapping_add(u8::from(launched)),
            };
            j.flared = match due {
                Some([_, n]) if !flared => j.flared.wrapping_add(n),
                _ => j.flared.wrapping_add(u8::from(flared)),
            };
            (launched, flared, j.launched, j.rack.missiles)
        };
        let told = stick.flown.is_some();
        let mut play = |sound: &str, volume: f32, pitch: f32| match told {
            // The pilot's client has played it already.
            true => self.others(host, level, pilot, sound, pose.at, volume, pitch),
            false => self.sound(host, level, pilot, sound, pose.at, volume, pitch),
        };
        if flared {
            play("mobile_fighters:flare_dispense", 3.0, 1.0);
        } else if armed && stick.flare || hunts && stick.launch && !launched {
            play("mobile_fighters:cannon_empty", 1.0, 1.0);
        }
        if let Some((_, ticks)) = target {
            if ticks == locks {
                play("mobile_fighters:weapon_select", 1.2, 1.6);
            } else if ticks < locks && ticks % 5 == 0 {
                play("mobile_fighters:weapon_select", 0.5, 1.2);
            }
        }
        if launched && let Some(pilot) = pilot {
            play("mobile_fighters:weapon_bay_open", 2.0, 1.0);
            play("mobile_fighters:missile_launch", 4.0, 1.0);
            let (bay, kick) = arms::thrown(self.craft, count, left, above);
            let at = pose.world(bay);
            let speed = arms::leaves(go.iter().map(|v| v * v).sum::<f64>().sqrt());
            let go = aim.map(|v| v * speed);
            let kick = pose.turn().apply(kick);
            let [yaw, pitch] = arms::angles(go);
            let mut spawn = EntitySpawn::new(SpawnBody::General);
            spawn.rotation = Some([yaw, pitch]);
            if let Some(shot) = level.spawn_entity(host, MISSILE, at, &spawn) {
                let target = locked.map(|t| t.0);
                let mut s = lock(&self.server);
                let spot = spot.filter(|_| target.is_none());
                s.shots.insert(shot, Shot { target, lure: None, spot, go, kick, age: 0, craft: self.craft, n: left, jet, pilot, after: None });
                if let Some(j) = s.jets.get_mut(&jet) {
                    j.shot = shot.id();
                }
            }
        }
        match target.and_then(|t| Some((middle(host, t.0)?, t.1))) {
            Some((at, ticks)) => ((ticks as f32 / locks as f32).clamp(0.02, 1.0), at),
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
    fn needs(&self, host: &dyn ServerHost, level: LevelRef, at: [f64; 3], yaw: f32, speed: f64, all: bool) -> Vec<(f64, f64)> {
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
            let told = radar.sweep(level, at, aim, radar::look(speed), || level.detached_generator(host));
            needs.extend(told.into_iter().filter(|(d, _)| *d > seen).map(|(d, h)| (d, if all { h + radar::CLEAR_TOLD } else { h })));
        }
        needs
    }

    /// Whether a wing, the nose or the tail ran into a block on the way from `was` to `is`.
    /// Leaves give way, and ground under it is the wheels' matter, as is a block they would climb
    /// while the tail hangs low in a take-off.
    fn clipped(host: &dyn ServerHost, jet: EntityRef, was: hitbox::Pose, is: hitbox::Pose) -> bool {
        let Some(level) = jet.level(host) else { return false };
        is.craft.frame().probes.iter().any(|p| {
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
        pose.craft
            .frame()
            .feels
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
        let (lost, known) = {
            let mut s = lock(&self.server);
            let Some(j) = s.jets.get_mut(&jet) else { return false };
            if scrape {
                if harm < 100.0 && j.age < j.spared {
                    return false;
                }
                j.spared = j.age + 15;
            }
            j.damage += harm;
            (j.damage >= 100.0, j.led && scrape)
        };
        if !lost && let Some(level) = jet.level(host) {
            let pilot = pilot_of(host, jet);
            if known {
                self.others(host, level, pilot, "mobile_fighters:impact", at, 2.0, 1.0);
            } else {
                self.sound(host, level, pilot, "mobile_fighters:impact", at, 2.0, 1.0);
            }
        }
        lost
    }

    /// What the jet's shape meets: the living are struck as it goes by, and shots stop at it.
    fn meet(&self, host: &mut dyn ServerHost, jet: EntityRef, pilot: Option<EntityRef>, pose: hitbox::Pose, speed: f64) {
        let Some(level) = jet.level(host) else { return };
        let (mut struck, mut shots) = (Vec::new(), Vec::new());
        let long = pose.craft.frame().long;
        let _ = level.visit_entities_in(host, pose.at.map(|v| v - long), pose.at.map(|v| v + long), &mut |e| {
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

    /// Out of the cockpit and down beside it, not left standing inside the solid body.
    fn step_down(host: &mut dyn ServerHost, jet: EntityRef, pilot: EntityRef, pose: hitbox::Pose) {
        let Some(level) = jet.level(host) else { return };
        let near = pilot.position(host).is_some_and(|p| (0..3).all(|i| (p[i] - pose.at[i]).abs() < pose.craft.frame().long + 1.0));
        if !near {
            return;
        }
        let along = pose.craft.frame().seat[1];
        let from = pose.world([0.0, 1.75, along]);
        let context = CollisionContext::Entity(jet);
        // The left, the right, or else on top.
        let side = [2.3, -2.3].into_iter().find_map(|x| {
            let to = pose.world([x, 1.0, along]);
            let clear = |a, b| matches!(
                level.clip(host, a, b, ClipBlock::Collider, ClipFluid::None, context),
                Ok(outcome) if !matches!(outcome, ClipOutcome::Hit(_))
            );
            let far = pose.world([x * 1.2, 1.0, along]);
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
                let boxes = pose.craft.frame().boxes.iter().map(|[mid, half]| {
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
        // One they have of their own waits until they are down: the game keeps only one of a kind.
        let mut own = None;
        let _ = living.visit_effects(host, &mut |e| {
            if e.id == key {
                own = Some(e);
                return ControlFlow::Break(());
            }
            ControlFlow::Continue(())
        });
        if own.is_some() {
            let _ = living.remove_effect(host, key);
        }
        if !living.add_effect(host, &ActiveEffect::new(key, PARACHUTE as i32, 0, false, false, false)) {
            own.map(|own| living.add_effect(host, &own));
            return;
        }
        // Clear of the fins.
        let _ = pilot.teleport_to(host, [at[0], at[1] + 6.0, at[2]], None);
        lock(&self.server).chutes.insert(pilot, Hanging::new(Some(level), at[1] + 6.0, own));
        for (sound, volume) in [("mobile_fighters:ejection_seat_fire", 3.0), ("mobile_fighters:parachute_open", 2.0)] {
            let _ = level.play_sound(host, sound, at, SoundSource::Neutral, volume, 1.0, None);
        }
        tell(host, &self.chute, pilot, Chute { who: pilot.id(), open: true });
    }

    /// The jet is lost, with whoever is in it: a blast that tears a crater, more the faster it
    /// came in, and a fireball over it.
    fn wreck(&self, host: &mut dyn ServerHost, jet: EntityRef, at: [f64; 3], go: [f64; 3]) {
        let gone = lock(&self.server).jets.remove(&jet);
        let (pilot, led) = gone.map_or((None, false), |j| (j.pilot, j.led));
        let speed = go.iter().map(|v| v * v).sum::<f64>().sqrt();
        let middle = [at[0], at[1] + 1.0, at[2]];
        let blast = Blast { jet: jet.id(), at: middle, go, size: blows(speed), dust: 0.0 };
        if let Some(channel) = self.blast.get() {
            let _ = channel.send_tracking_entity(host, jet, false, &blast);
            if let Some(player) = pilot.and_then(|p| host.living(p)).and_then(|l| l.player(host)) {
                let _ = channel.send(host, player, &blast);
            }
        }
        released(host, &self.panel, jet, pilot);
        let _ = jet.eject_passengers(host);
        if let Some(level) = jet.level(host) {
            lock(&self.server).booms.push(strike::Boom { level, at: middle, power: (4.5 + speed).min(8.0) as f32, hit: None });
            let _ = level.spawn_entity(host, FIREBALL, at, &EntitySpawn::new(SpawnBody::General));
            for (sound, volume) in [("mobile_fighters:catastrophic_explosion", 8.0), ("mobile_fighters:explosion_far", 14.0)] {
                if led {
                    self.others(host, level, pilot, sound, middle, volume, 1.0);
                } else {
                    let _ = level.play_sound(host, sound, middle, SoundSource::Neutral, volume, 1.0, None);
                }
            }
        }
        let _ = jet.discard(host);
    }

    /// Puts the jet where its pilot's client has flown it, `by` further on.
    fn carried(host: &mut dyn ServerHost, jet: EntityRef, at: [f64; 3], by: [f64; 3], flown: &Flown) -> Option<Went> {
        let now = std::array::from_fn(|i| at[i] + by[i]);
        jet.set_pos(host, now).ok()?;
        let [yaw, pitch, _] = flown.facing;
        let nose = (pitch + flown.lean).clamp(-90.0, 90.0);
        let _ = jet.set_rotation(host, yaw, nose);
        let _ = jet.set_delta_movement(host, by);
        Some(Went {
            now,
            got: by,
            want: flown.go,
            nose,
            lean: flown.lean,
            guided: flown.guided,
            grounded: flown.grounded,
            blow: flown.blow.into(),
            scraped: flown.scraped,
            splashed: flown.splashed,
            free: true,
        })
    }

    /// A jet that no client flies goes its way for a tick, which is to go `want` on. None when that
    /// is the end of it, or it was put elsewhere.
    #[allow(clippy::too_many_arguments)]
    fn flies(&self, host: &mut dyn ServerHost, jet: EntityRef, at: [f64; 3], want: [f64; 3], surface: Option<f64>, was_grounded: bool, flight: Flight) -> Option<Went> {
        let level = jet.level(host);
        let high = at[1] >= rules::CEILING;
        // Faster than the world loads, the radar flies the height if it is on: over the land,
        // loaded or still to come, and back down to the pilot's height behind it.
        let radar = rules::tuning(flight.craft, flight.mode).radar;
        let fast = flight.speed > rules::LOW_SPEED;
        let mut want = want;
        let mut guided = false;
        let mut lean = 0.0;
        if fast && !radar && let Some(level) = level {
            // Off, the pilot does: only land that nobody can see yet makes way for the jet.
            let along = want[0].hypot(want[2]);
            let unseen = self.needs(host, level, at, flight.yaw, flight.speed, false);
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
            let needs = self.needs(host, level, at, flight.yaw, flight.speed, true);
            let mut s = lock(&self.server);
            if let Some(state) = s.jets.get_mut(&jet) {
                let climb = state.guide.climb(at[1], along, want[1], needs.into_iter(), 1.0);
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
            return None;
        }

        // Too fast for the game's own collisions, it still hits what it flies into.
        if fast && !radar {
            let going = hitbox::Pose { craft: self.craft, at, yaw: flight.yaw, pitch: nose, roll: flight.roll };
            match Self::struck(host, jet, going, want) {
                Some((_, BlockFace::Up)) if want[1] > -1.0 => want[1] = want[1].max(0.3),
                Some((part, _)) => {
                    let end = std::array::from_fn(|i| at[i] + want[i] * part);
                    self.wreck(host, jet, end, want);
                    return None;
                }
                None => {}
            }
        }

        let mut got = if fast || high {
            if jet.set_pos(host, std::array::from_fn(|i| at[i] + want[i])).is_err() {
                return None;
            }
            want
        } else {
            let Ok(got) = jet.move_by(host, want, MoveCause::SelfMovement) else {
                return None;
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
        // Held up by something under the wheels.
        let grounded = want[1] <= 0.0 && fell - want[1] > 1.0e-4;
        Some(Went { now, got, want, nose, lean, guided, grounded, blow, scraped: false, splashed, free: fast || high })
    }

    /// How high the land is ahead of a jet that goes so, for its pilot's client, which has little
    /// of it yet.
    fn foretell(&self, host: &dyn ServerHost, level: LevelRef, jet: EntityRef, at: [f64; 3], go: [f64; 3], yaw: f32) -> Ahead {
        let along = go[0].hypot(go[2]);
        let nose = rules::forward(yaw, 0.0);
        let way = if along > 0.2 { [go[0] / along, go[2] / along] } else { [nose[0], nose[2]] };
        let (apart, n) = if along > rules::LOW_SPEED { (16.0, (radar::look(along) / 16.0) as usize) } else { (8.0, 28) };
        let mut heights = vec![i16::MIN; n];
        let mut columns = Vec::with_capacity(n * 3);
        for i in 0..n {
            let d = i as f64 * apart;
            for side in [-6.0, 0.0, 6.0] {
                columns.push((
                    (at[0] + way[0] * d - way[1] * side).floor() as i32,
                    (at[2] + way[1] * d + way[0] * side).floor() as i32,
                ));
            }
        }
        let mut c = 0;
        let _ = level.visit_surface_heights(host, &columns, Heightmap::MotionBlocking, &mut |_, h| {
            if let Some(h) = h {
                heights[c / 3] = heights[c / 3].max(h as i16);
            }
            c += 1;
            ControlFlow::Continue(())
        });
        // Further on than the world is made, the radar's own answers.
        if let Some(radar) = self.radar.get_or_init(radar::Radar::start) {
            let loaded: Vec<_> = heights.iter().map(|h| *h != i16::MIN).collect();
            for (d, h) in radar.sweep(level, at, way, radar::look(along), || level.detached_generator(host)) {
                let i = (d / apart).round() as usize;
                if loaded.get(i) == Some(&false) {
                    heights[i] = heights[i].max(h as i16);
                }
            }
        }
        Ahead { jet: jet.id(), from: [at[0], at[2]], way, apart, heights }
    }

    /// Shows the pilot the land far off, a few pieces at a time, and asks for more of it.
    fn survey(&self, host: &mut dyn ServerHost, level: LevelRef, jet: EntityRef, player: PlayerRef, at: [f64; 3], go: [f64; 3], above: f64) {
        let (Some(channel), Some(survey)) = (self.afar.get(), self.survey.get_or_init(land::Survey::start)) else { return };
        let wanted = land::wanted([at[0], at[2]], [go[0], go[2]], land::finest(above));
        let (mut ready, mut missing) = (Vec::new(), Vec::new());
        {
            let mut s = lock(&self.server);
            let Some(j) = s.jets.get_mut(&jet) else { return };
            if j.shown.len() > 2_000 {
                j.shown.clear();
            }
            for tile in wanted.into_iter().filter(|t| !j.shown.contains(t)) {
                if ready.len() >= PIECES || missing.len() >= PIECES {
                    break;
                }
                match survey.told(level, tile) {
                    Some(spots) => ready.push((tile, spots)),
                    None => missing.push(tile),
                }
            }
            j.shown.extend(ready.iter().map(|r| r.0));
        }
        if !ready.is_empty() {
            let pieces = ready.into_iter().map(|(tile, spots)| Afar::new(jet.id(), tile, &spots)).collect();
            let _ = channel.send(host, player, &Lands { pieces });
        }
        if !missing.is_empty() && let Some(generator) = level.detached_generator(host) {
            let blocks = self.blocks.get_or_init(|| {
                Arc::new(land::Blocks::new(|name| host.block_key(&format!("minecraft:{name}"))))
            });
            survey.ask(generator, level, blocks.clone(), missing);
        }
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
        let leaves = |p: EntityRef| lock(&self.server).sticks.get(&p.id()).is_some_and(|(k, age)| k.jet == jet.id() && k.leave && *age == 0);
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
        // Under a roof, or in the Nether, which is all under one, there is no room for top speed.
        let nether = level.is_some_and(|l| l.dimension() == DimensionKey::NETHER);
        let sky = (!nether || at[1] > seen::NETHER_ROOF) && surface.is_none_or(|h| at[1] + 0.5 >= h);
        let (want, flight, stick, was_grounded, starting, age, before, was_pose, led) = {
            let mut s = lock(&self.server);
            let stick = pilot
                .and_then(|p| s.sticks.get_mut(&p.id()))
                .filter(|(stick, _)| stick.jet == jet.id())
                .and_then(|(stick, age)| {
                    *age += 1;
                    let now = *stick;
                    // A drag is flown once, and a press is one shot.
                    stick.drag = [0.0; 2];
                    (stick.launch, stick.flare) = (false, false);
                    (*age <= STALE).then_some((now, *age))
                });
            let state = s.jets.entry(jet).or_insert_with(|| {
                let mut flight = Flight { craft: self.craft, yaw, pitch, ..Flight::default() };
                if pilot.is_some() && surface.is_none_or(|h| at[1] - h > EJECT_HEIGHT) {
                    // Its pilot closed the game up here, and is back: it flies on.
                    let mode = rules::DEFAULT_MODE;
                    flight = Flight { mode, speed: rules::tuning(self.craft, mode).dry, throttle: 1.0, pitch: pitch.min(0.0), ..flight };
                }
                Jet::new(flight)
            });
            state.age = state.age.wrapping_add(1);
            state.level = level;
            // Whoever climbs in has seen none of the land yet.
            if state.pilot != pilot || stick.is_some_and(|k| k.0.fresh) {
                state.shown.clear();
            }
            let before = std::mem::replace(&mut state.pilot, pilot).filter(|p| Some(*p) != pilot);
            let open = sky || state.flight.speed > rules::LOW_SPEED;
            let was_pose = hitbox::Pose { craft: self.craft, at, yaw, pitch, roll: state.flight.roll };
            let was = state.grounded;
            let led = state.led(stick, at);
            let stick = stick.map(|k| k.0);
            let want = if let Some((by, _)) = led {
                by
            } else {
                let controls = match (stick, pilot) {
                    (Some(k), _) => {
                        Controls { throttle: k.throttle, side: k.side, mode: k.mode, drag: k.drag, high, open, ..Controls::default() }
                    }
                    // Nobody flying: hold the course while the engine winds down.
                    _ => Controls {
                        throttle: if pilot.is_none() { -1.0 } else { 0.0 },
                        mode: state.flight.mode,
                        high,
                        open,
                        ..Controls::default()
                    },
                };
                state.flight.step(controls, was)
            };
            let starting = !state.started && state.flight.throttle > 0.0;
            state.started = state.flight.throttle > 0.0;
            (want, state.flight, stick, was, starting, state.age, before, was_pose, led)
        };
        released(host, &self.panel, jet, before);
        // Not for one who was sent elsewhere: they are to stay there.
        let about = |p: EntityRef| p.level(host) == level && p.position(host).is_some_and(|p| far(p, at) < ABOUT);
        if let Some(out) = before.filter(|p| about(*p))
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
        let went = match led {
            Some((by, flown)) => Self::carried(host, jet, at, by, &flown),
            None => self.flies(host, jet, at, want, surface, was_grounded, flight),
        };
        let Some(went) = went else { return };
        let Went { now, got, want, nose, lean, guided, grounded, blow, .. } = went;
        let fast = flight.speed > rules::LOW_SPEED;
        if went.splashed && let Some(level) = level {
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
        let is_pose = hitbox::Pose { craft: self.craft, at: now, yaw: flight.yaw, pitch: nose, roll: flight.roll };
        let caught = went.scraped
            || led.is_none() && !went.free && flight.speed > rules::CRASH_SPEED && Self::clipped(host, jet, was_pose, is_pose);
        if caught {
            let fresh = lock(&self.server).jets.get(&jet).is_some_and(|j| j.age >= j.spared);
            if self.dent(host, jet, now, rules::scrape(flight.speed), true) {
                self.wreck(host, jet, now, want);
                return;
            }
            if fresh && led.is_none() && let Some(state) = lock(&self.server).jets.get_mut(&jet) {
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
                state.left = led.map(|_| now);
                // The ground crew: a jet at rest is whole again in some twenty seconds.
                if grounded && flight.speed < 0.02 {
                    state.damage = (state.damage - 0.25).max(0.0);
                }
                // Stopped by a wall too gentle to wreck it.
                let kept = got[0].hypot(got[2]);
                if led.is_none() && kept + 0.05 < want[0].hypot(want[2]) {
                    state.flight.speed = kept;
                }
            }
        }

        let burner = flight.burner;
        let gear = grounded || flight.speed < rules::tuning(flight.craft, flight.mode).takeoff;
        let (lit, geared, boomed, braked, damage) = {
            let mut s = lock(&self.server);
            let Some(j) = s.jets.get_mut(&jet) else { return };
            let lit = burner && !std::mem::replace(&mut j.lit, burner);
            let geared = j.geared.replace(gear).is_some_and(|was| was != gear);
            // Once each time, not back and forth about the line.
            let boomed = flight.speed >= SOUND && !j.boomed;
            j.boomed = flight.speed >= SOUND || j.boomed && flight.speed > SOUND - 2.0;
            let braked = flight.chutes && !std::mem::replace(&mut j.braked, flight.chutes);
            (lit, geared, boomed, braked, j.damage)
        };
        let flying = !grounded && !guided && !gear && pilot.is_some();
        // A pilot's client that flies its jet sees for itself.
        let pull_up = led.is_none() && flying && Self::closing(host, jet, now, want);
        if let Some(level) = level {
            let mut play = |sound: &str, volume: f32| {
                if led.is_some() {
                    self.others(host, level, pilot, sound, now, volume, 1.0);
                } else {
                    self.sound(host, level, pilot, sound, now, volume, 1.0);
                }
            };
            if starting {
                play("mobile_fighters:engine_start", 2.0);
            }
            if lit {
                play("mobile_fighters:afterburner_ignite", 4.0);
            }
            if geared {
                play("mobile_fighters:landing_gear", 1.5);
            }
            if boomed {
                play("mobile_fighters:sonic_boom", 10.0);
            }
            if braked {
                play("mobile_fighters:parachute_open", 3.0);
            }
            if pull_up && age % 10 == 0 {
                play("mobile_fighters:missile_warning", 0.6);
            }
            if led.is_none() && pilot.is_some() && !grounded && !was_grounded && flight.stalling() && age % 30 == 0 {
                play("mobile_fighters:stall_warning", 0.6);
            }
        }
        let mut firing = false;
        if let (Some(pilot), Some(stick)) = (pilot, stick)
            && let Some(gun) = &self.craft.frame().gun
            && stick.fire
            && !(grounded && was_grounded && flight.speed < 0.05)
        {
            firing = true;
            let aim = rules::forward(flight.yaw, flight.pitch);
            let [ahead, up] = gun.muzzle;
            let from: [f64; 3] = std::array::from_fn(|i| now[i] + aim[i] * ahead + if i == 1 { up } else { 0.0 });
            if age % gun.every == 0 {
                self.gun(host, jet, pilot, from, aim);
            }
        }

        let rest = grounded && flight.speed < 0.3;
        let above = surface.map_or(f64::INFINITY, |h| now[1] - h);
        let (seeker, target) = self.fight(host, jet, pilot, stick.unwrap_or_default(), is_pose, got, rest, above);
        let (rack, [launched, flared], shot, mark, hunted, moved, lasers, beam) = {
            let s = lock(&self.server);
            let Some(j) = s.jets.get(&jet) else { return };
            (j.rack, [j.launched, j.flared], j.shot, j.target.map_or(0, |t| t.0.id()), j.age < j.hunted, j.moved, j.lasers, j.beam)
        };
        if hunted && age % 8 == 0 && let Some(level) = level {
            self.sound(host, level, pilot, "mobile_fighters:missile_warning", now, 1.0, 1.3);
        }

        let player = pilot.and_then(|p| host.living(p)).and_then(|l| l.player(host));
        if led.is_some()
            && flight.speed > 0.3
            && age % if fast { 2 } else { 4 } == 0
            && let (Some(player), Some(level), Some(channel)) = (player, level, self.ahead.get())
        {
            let ahead = self.foretell(host, level, jet, now, got, flight.yaw);
            let _ = channel.send(host, player, &ahead);
        }
        // Where there is a sky there is a far-off land under it.
        if led.is_some()
            && sky
            && !nether
            && age % SURVEYS == 0
            && let (Some(player), Some(level)) = (player, level)
        {
            self.survey(host, level, jet, player, now, got, now[1] - surface.unwrap_or(64.0));
        }
        let moving = flight.speed > 0.0 || flight.throttle > 0.0;
        if moving || pilot.is_some() || age % 40 == 0 {
            let panel = Panel {
                entity: jet.id(),
                craft: self.craft,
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
                launched,
                shot,
                smoke: stick.map_or(0, |k| k.smoke),
                lock: seeker,
                target,
                mark,
                hunted,
                grounded,
                lean,
                firing,
                chutes: flight.chutes,
                charge: rack.charged().unwrap_or(0.0),
                lasers,
                beam,
                moved,
                heard: stick.map_or(0, |k| k.n),
            };
            #[cfg(test)]
            {
                lock(&self.server).told = Some(panel);
            }
            let Some(channel) = self.panel.get() else { return };
            // Its pilot has one of their own. Twice as many would come late on a slow phone.
            let mut near = Vec::new();
            let _ = jet.visit_trackers(host, &mut |p| {
                if Some(p) != player {
                    near.push(p);
                }
                ControlFlow::Continue(())
            });
            for p in near {
                let _ = channel.send(host, p, &panel);
            }
            if let Some(player) = player {
                let _ = channel.send(host, player, &Panel { mine: true, ..panel });
            }
        }
    }

    /// The seat turns and pitches with the jet. The pilot's client goes by where it has flown it, and
    /// others' by the jet's last panel: the game's own angles for it go the long way round at the
    /// top of a loop.
    fn rider_position(&self, host: &dyn Host, event: &mut RiderPositionEvent) -> Option<[f64; 3]> {
        let at = event.vehicle.position(host)?;
        let [yaw, pitch] = event.vehicle.rotation(host)?;
        if lock(&self.server).jets.contains_key(&event.vehicle) {
            return Some(seat(self.craft, at, yaw, pitch));
        }
        let c = lock(&self.client);
        let id = event.vehicle.id();
        let at = c.own.filter(|_| c.riding == Some(id)).map_or(at, |o| c.soon(&o));
        let [yaw, pitch] = c.attitude(id, 1.0).map_or([yaw, pitch], |t| { let a = t.angles(yaw); [a[0], a[1]] });
        Some(seat(self.craft, at, yaw, pitch))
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

/// How what moves on a jet stands.
#[derive(Clone, Copy, Debug)]
struct Stance {
    /// How far its wheels have turned, and how far out they are.
    wheels: [f32; 2],
    /// By a pull, a roll and a turn of the nose.
    swung: [f32; 3],
    /// How far its brake parachutes are open.
    brakes: f32,
}

impl ClientState {
    fn stance(&self, jet: u32, partial: f32) -> Stance {
        Stance {
            wheels: self.wheels.get(&jet).copied().unwrap_or([0.0, 1.0]),
            swung: self.swung(jet, partial),
            brakes: self.brakes.get(&jet).copied().unwrap_or(0.0),
        }
    }
}

/// The light of the sky at its brightest, as [`BlockEntityDrawContext::light`] has it.
const SKY: u32 = 0xF0;

/// The light on the pilot's own jet. `game` is what the game makes of the place, `last` that of the
/// last picture, and `open` whether nothing is over it but the sky, where that is known. A chunk that
/// has only just come has no light yet, and one still on its way never had any: a fast jet that went
/// by the game alone would turn black in every one of them.
fn daylight(game: u32, last: u32, open: Option<bool>) -> u32 {
    match open {
        Some(true) => game & !0xFF | SKY,
        Some(false) => game,
        None => last,
    }
}

/// Draws the jet about its own ground point.
fn draw_jet(draw: &mut dyn BlockEntityDrawContext, now: &Panel, stance: Stance, turn: Turn, age: f32) {
    let paint = |draw: &mut dyn BlockEntityDrawContext, q: &model::Quad, tint: u32| {
        let (texture, uv) = now.craft.painted(q.uv);
        draw.quad(texture, q.corners, uv, tint);
    };
    let [spin, down] = stance.wheels;
    // All of it about the jet's middle, so that it goes over the top without a jump.
    let [yaw, pitch, roll] = turn.angles(0.0);
    let middle = [0.0, hitbox::AXIS as f32, 0.0];
    draw.rotate_about([0.0, 1.0, 0.0], -yaw, middle);
    draw.rotate_about([1.0, 0.0, 0.0], pitch, middle);
    draw.rotate_about([0.0, 0.0, 1.0], roll, middle);
    let running = now.throttle >= 0.03;
    let mut part = model::Part::Body;
    let mut limb = model::Limb::Still;
    let mut turned = false;
    for q in now.craft.shape() {
        // What hung there is on its way.
        if matches!(q.limb, model::Limb::Store(n) if n >= now.missiles) {
            continue;
        }
        if q.limb != limb {
            limb = q.limb;
            if std::mem::take(&mut turned) {
                draw.pop();
            }
            if let Some(s) = now.craft.swung(limb, stance.swung) {
                draw.push();
                draw.rotate_about(s.axis, s.angle, s.about);
                turned = true;
            }
        }
        if q.part != part {
            part = q.part;
            draw.unlit(running && matches!(part, model::Part::Glow | model::Part::Throat));
        }
        let tint = match part {
            model::Part::Glow if !running => 0x26282C,
            model::Part::Glow if now.burner => 0xFFF6DC,
            model::Part::Glow => 0xFFB458,
            model::Part::Throat if !running => 0x1C1E22,
            model::Part::Throat if now.burner => 0xFFB25A,
            model::Part::Throat => 0x8A4A20,
            _ => q.tint,
        };
        paint(draw, q, tint);
    }
    if turned {
        draw.pop();
    }
    draw.unlit(false);
    if down > 0.0 {
        for q in now.craft.gear(spin, down) {
            paint(draw, &q, q.tint);
        }
    }
    if stance.brakes > 0.0 {
        for q in now.craft.brakes(stance.brakes, age) {
            paint(draw, &q, q.tint);
        }
    }
    if soft() {
        return;
    }
    draw.unlit(true);
    let look = &now.craft.frame().look;
    for q in model::flames(look, now.craft.thrust(stance.swung), now.throttle, now.burner, age) {
        paint(draw, &q, q.tint);
    }
    draw.unlit(false);
}

struct FireballRenderer;

impl EntityRenderer for FireballRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        if soft() {
            return Ok(());
        }
        draw.unlit(true);
        for q in model::burst(&effects::balls(entity.id, entity.age)) {
            draw.quad(TEXTURE, q.corners, q.uv, q.tint);
        }
        draw.unlit(false);
        Ok(())
    }
}

/// Draws the `n`th missile of such a jet.
fn draw_missile(draw: &mut dyn BlockEntityDrawContext, craft: Craft, n: u8, age: f32, yaw: f32, pitch: f32) {
    draw.rotate_about([0.0, 1.0, 0.0], -yaw, [0.0; 3]);
    draw.rotate_about([1.0, 0.0, 0.0], pitch, [0.0; 3]);
    let texture = craft.frame().texture;
    for q in craft.missile(n, age) {
        draw.unlit(q.part == model::Part::Flame);
        draw.quad(texture, q.corners, q.uv, q.tint);
    }
    draw.unlit(false);
}

struct MissileRenderer(Arc<Mutex<ClientState>>);

impl EntityRenderer for MissileRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let id = entity.id as u32;
        let (craft, n) = {
            let c = lock(&self.0);
            if c.shown(id) {
                return Ok(());
            }
            c.makes.iter().find(|m| m.0 == id).map_or_else(Default::default, |m| (m.1, m.2))
        };
        draw_missile(draw, craft, n, entity.age, entity.yaw, entity.pitch);
        Ok(())
    }
}

/// Flies after its target, or straight on, and goes off at what it meets.
struct MissilePart {
    server: Arc<Mutex<ServerState>>,
    blast: Arc<OnceLock<ToClient<Blast>>>,
    hunter: Arc<OnceLock<ToClient<Hunter>>>,
    cue: Arc<OnceLock<ToClient<Cue>>>,
}

impl MissilePart {
    /// It goes off at `at`, on someone or on a block that it was on its way `into`.
    fn burst(&self, host: &mut dyn ServerHost, me: EntityRef, shot: Shot, at: [f64; 3], hit: Option<EntityRef>, into: Option<[f64; 3]>) {
        let Some(level) = me.level(host) else { return };
        let player = host.living(shot.pilot).and_then(|l| l.player(host));
        let power = shot.craft.frame().load.power;
        let struck = strike::hits(host, level, Some(shot.pilot), at, into, power);
        let at = struck.at;
        // Jets first: what is left of each is for its own tick to see.
        let jets: Vec<_> = lock(&self.server).jets.iter().filter(|(jet, j)| **jet != shot.jet && j.level == Some(level)).map(|(jet, _)| *jet).collect();
        let mut down = false;
        for jet in jets {
            let Some(far) = pose(host, jet, 0.0).map(|p| if hit == Some(jet) { 0.0 } else { p.distance(at) }) else { continue };
            let harm = arms::harm(far);
            if harm > 0.0 && let Some(j) = lock(&self.server).jets.get_mut(&jet) {
                let was = j.damage + j.struck;
                j.struck += harm;
                down |= was < 100.0 && was + harm >= 100.0 && j.pilot.is_some();
            }
        }
        if let Some(hit) = hit.filter(|h| !is_jet(host, *h)) {
            let was = gone(host, hit);
            // The missile's own damage type, or vanilla's nearest.
            for kind in ["mobile_fighters:missile", "minecraft:mob_projectile"] {
                if hit.hurt(host, kind, arms::STRIKES, Some(me), Some(shot.pilot)) == Some(true) {
                    break;
                }
            }
            down |= !was && gone(host, hit);
        }
        if down && let (Some(player), Some(channel)) = (player, self.cue.get()) {
            let _ = channel.send(host, player, &Cue::new("voice_splash", 0.95));
        }
        if let Some(channel) = self.blast.get() {
            // Bigger where it takes something along.
            let much = (struck.breaks.len() as f32 / 160.0).min(1.0);
            let blast = Blast { jet: me.id(), at, go: [0.0; 3], size: (0.42 + 0.28 * much) * (power / 8.0), dust: much };
            let _ = channel.send_near(host, level, at, TOLD, player, &blast);
            if let Some(player) = player {
                let _ = channel.send(host, player, &blast);
            }
        }
        if struck.falls.len() >= 16 {
            let _ = level.play_sound(host, "mobile_fighters:collapse", at, SoundSource::Neutral, 14.0, 1.0, None);
        }
        lock(&self.server).booms.push(strike::Boom { level, at, power, hit: Some(struck) });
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
            shot.after = Some(t).filter(|_| jet);
            if let Some(p) = &mut aim {
                p[1] += if jet { hitbox::AXIS } else { 0.9 };
            }
            if let Some(j) = lock(&self.server).jets.get_mut(&t) {
                j.hunted = j.age + 4;
                let near = aim.is_some_and(|p| far(p, at) < arms::DAZZLES) && j.pilot.is_some();
                let blinded = near && shot.age > 2 && j.rack.dazzle();
                if blinded {
                    (j.lasers, j.beam) = (j.lasers.wrapping_add(1), at);
                }
                if (blinded || j.age < j.drawing) && let Some(p) = aim.take() {
                    // After the flares instead, which fall behind.
                    let ahead = rules::forward(j.flight.yaw, 0.0);
                    shot.lure = Some([p[0] - ahead[0] * 18.0, p[1] - 28.0, p[2] - ahead[2] * 18.0]);
                }
            }
            if aim.is_none() {
                shot.target = None;
            }
        }
        shot.go = arms::thrust(shot.go, shot.age);
        let load = &shot.craft.frame().load;
        if aim.is_some() || shot.lure.is_some() {
            shot.spot = None;
        } else if let Some(p) = shot.spot {
            let shown = lock(&self.server).jets.get(&shot.jet).and_then(|j| j.spot).filter(|_| load.pod);
            let by = std::array::from_fn(|i| shot.go[i] + shot.kick[i]);
            shot.spot = match arms::Aim::ground(p, shown, at, by) {
                arms::Aim::Ground(p) => Some(p),
                _ => None,
            };
        }
        if let Some(p) = aim.or(shot.spot).filter(|_| shot.age > 2).or(shot.lure) {
            shot.go = arms::steer(shot.go, std::array::from_fn(|i| p[i] - at[i]), load.turns);
        }
        let mut to: [f64; 3] = std::array::from_fn(|i| at[i] + shot.go[i] + shot.kick[i]);
        shot.kick = arms::eases(shot.kick);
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
            self.burst(host, me, shot, h.location, Some(h.entity), None);
            return;
        }
        if let Some(p) = aim.or(shot.lure) {
            let (near, far) = arms::passes(at, std::array::from_fn(|i| to[i] - at[i]), p);
            if far < arms::NEAR * if aim.is_some() { 1.0 } else { 2.5 } {
                self.burst(host, me, shot, near, shot.target, None);
                return;
            }
        }
        if wall || shot.age > load.burns {
            self.burst(host, me, shot, to, None, wall.then_some(shot.go));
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
        if let (Some(jet), Some(channel)) = (shot.after, self.hunter.get())
            && let Some(from) = jet.position(host).filter(|p| jet.level(host) == Some(level) && far(*p, to) < TOLD)
            && let Some(player) = pilot_of(host, jet).and_then(|p| host.living(p)).and_then(|l| l.player(host))
        {
            let told = Hunter { missile: me.id(), craft: shot.craft, n: shot.n, off: brush::sub(to, from), go: shot.go };
            let _ = channel.send(host, player, &told);
        }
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
    craft: Craft,
    client: Arc<Mutex<ClientState>>,
}

impl EntityRenderer for JetRenderer {
    fn submit(
        &self,
        entity: &EntityRenderState,
        draw: &mut dyn BlockEntityDrawContext,
    ) -> Result<(), String> {
        let (now, turn, stance) = {
            let c = lock(&self.client);
            // The pilot's own is drawn about the pilot.
            if c.riding == Some(entity.id) && c.drew.is_some_and(|t| c.ticks.wrapping_sub(t) <= 1) {
                return Ok(());
            }
            let parked = Panel { craft: self.craft, gear: true, missiles: self.craft.frame().load.missiles, ..Panel::default() };
            (
                c.panels.get(&entity.id).map_or(parked, |p| p.1),
                c.attitude(entity.id, entity.partial).unwrap_or(Turn::new(entity.yaw, entity.pitch, 0.0)),
                c.stance(entity.id, entity.partial),
            )
        };
        draw_jet(draw, &now, stance, turn, entity.age);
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
        c.mode = 1;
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
    fn a_jet_under_the_open_sky_is_never_black() {
        // By day as the game has it, whatever a chunk without its light says.
        assert_eq!(daylight(0x00F0, 0x00F0, Some(true)), 0x00F0);
        assert_eq!(daylight(0x0000, 0x00F0, Some(true)), 0x00F0);
        assert_eq!(daylight(0x5000, 0x00F0, Some(true)), 0x50F0, "over a lamp");
        // Under a roof as dark as it is there.
        assert_eq!(daylight(0x7010, 0x00F0, Some(false)), 0x7010);
        // Over land still on its way as it was.
        assert_eq!(daylight(0x0000, 0x00F0, None), 0x00F0);
        assert_eq!(daylight(0x0000, 0x7010, None), 0x7010);
        assert_eq!(ClientState::default().light, SKY);
    }

    #[test]
    fn the_speed_button_works_at_full_stick() {
        let mut c = ClientState { layout: Some(ui::Layout::read(None)), ..Default::default() };
        assert!(rules::tuning(Craft::Raptor, c.mode).high.is_some_and(|h| h[1] > 33.0), "a flight starts in the fast one");
        c.mode = 1;
        c.vector = [0.0, 1.0];
        c.keys.sprint = true;
        c.sprint_key(false);
        assert_eq!(c.mode, 2);
    }

    #[test]
    fn the_server_is_never_far_behind_however_slowly_it_listens() {
        // One word a tick is taken in, and in every eighth none; the answer takes a tick.
        let mut c = aloft(2, false);
        c.fly(&Sky, &|_, _| 1.0, [0.0; 2], 0.0);
        let (mut on_the_way, mut answers, mut most, mut said) = (std::collections::VecDeque::new(), std::collections::VecDeque::new(), 0, 0);
        for tick in 0..4000u32 {
            if let Some(word) = c.word(tick == 0, [false; 2]) {
                on_the_way.push_back((word.n, tick));
                said += 1;
            }
            if tick % 8 != 0 && let Some((n, sent)) = on_the_way.pop_front() {
                most = most.max(tick - sent);
                answers.push_back(n);
            }
            if answers.len() > 1 {
                c.own.as_mut().unwrap().told.heard = answers.pop_front().unwrap();
            }
        }
        assert!(most <= 4 && said > 2600, "{most} ticks late, {said} words");
        // A server that says nothing is still told, now and then.
        c.own.as_mut().unwrap().told.heard = 1;
        assert!((0..100).filter(|_| c.word(false, [false; 2]).is_some()).count() >= 9);
        // A short burst while it has to wait goes with the next word, and only with that.
        assert!(c.word(false, [true, false]).is_none());
        assert!((0..20).find_map(|_| c.word(false, [false; 2])).unwrap().fire);
        assert!(!(0..20).find_map(|_| c.word(false, [false; 2])).unwrap().fire);
        // On foot there is nothing to say.
        let said = c.said;
        c.riding = None;
        assert!(c.word(false, [true; 2]).is_none() && c.said == said);
    }

    #[test]
    fn a_parachute_is_no_use_to_those_who_can_fly() {
        let mut falls = Hanging::new(None, 200.0, None);
        assert!((0..1500).all(|t| !falls.over(200.0 - f64::from(t) * 0.12, false, false)));
        let mut hovers = Hanging::new(None, 200.0, None);
        assert_eq!((0..200).take_while(|_| !hovers.over(200.0, true, false)).count(), 40);
    }

    #[test]
    fn a_parachute_holds_while_the_pilots_game_still_says_they_stand_on_the_runway() {
        // Not heard of for five seconds after the ejection: the last word of it was from the runway.
        let mut late = Hanging::new(None, 200.0, None);
        assert!((0..100).all(|_| !late.over(200.0, false, true)));
        assert!((0..1000).all(|t| !late.over(200.0 - f64::from(t) * 0.12, false, true)));
        // Come down on something that is no block, like another jet, they stand.
        assert_eq!((0..200).take_while(|_| !late.over(late.low, false, true)).count(), 40);
    }

    #[test]
    fn the_view_stays_on_a_crash_until_its_pilot_is_back() {
        let new = || Aftermath { left: LINGERS, ..Default::default() };
        let mut a = new();
        assert_eq!((0..200).take_while(|_| a.holds(false, true)).count(), LINGERS as usize - 1, "lived through it");
        let mut a = new();
        assert!(a.holds(false, true) && (0..500).all(|_| a.holds(true, true)), "as long as the death screen is up");
        assert!(!a.holds(false, true), "back on their feet");
        assert!(!new().holds(true, false), "somewhere else");
    }

    #[test]
    fn the_tap_that_got_a_pilot_out_does_not_leave_them_sneaking() {
        let mut c = ClientState { riding: Some(1), ..Default::default() };
        assert!(!c.sneaks(false, false) && c.sneaks(true, false), "out");
        (c.riding, c.spent) = (None, true);
        assert!(!(0..99).any(|_| c.sneaks(true, false)), "on foot, with the button still down");
        c.riding = Some(2);
        assert!(!(0..99).any(|_| c.sneaks(true, false)), "and in the next jet");
        assert!(!c.sneaks(false, true) && !c.sneaks(false, true) && !c.sneaks(true, false), "a look at the menu is no press");
        assert!(!c.sneaks(false, false) && c.sneaks(true, false), "let go of and pressed it gets them out");
    }

    #[test]
    fn the_views_show_while_they_change_and_go_again() {
        let mut c = ClientState { announce: 60, ..Default::default() };
        c.next_view();
        let shown = (0..200).take_while(|_| (c.view_named > 0, c.fade()).0).count();
        assert_eq!((c.view, shown, c.announce), (1, 50, 9));
    }

    #[test]
    fn a_choice_goes_from_the_flight_to_the_settings_and_back() {
        let mut c = ClientState::default();
        // The game's own keeping of them wins when it opens.
        assert_eq!(c.agree([Some(1), Some(1), Some(4), Some(2)]), [None; 4]);
        assert_eq!((c.mode, c.stunt, c.view, c.smoke), (1, true, 4, 2));
        // Chosen in flight: to be kept.
        c.set_view(2);
        c.mode = 3;
        assert_eq!(c.agree([Some(1), Some(1), Some(4), Some(2)]), [Some(3), None, Some(2), None]);
        // Not kept after all: it stays as chosen, and is not put back.
        assert_eq!(c.agree([Some(1), Some(1), Some(4), Some(2)]), [None; 4]);
        assert_eq!((c.mode, c.view), (3, 2));
        assert_eq!(c.agree([Some(3), Some(1), Some(2), Some(2)]), [None; 4]);
        // Chosen on the settings page: taken in.
        assert_eq!(c.agree([Some(3), Some(0), Some(2), Some(0)]), [None; 4]);
        assert_eq!((c.mode, c.stunt, c.view, c.smoke), (3, false, 2, 0));
    }

    #[test]
    fn a_missile_after_the_pilot_is_as_near_to_them_as_the_server_says() {
        let mut c = ClientState::default();
        let told = |back: f64| Hunter { missile: 9, off: [0.0, 0.0, -back], go: [0.0, 0.0, 40.0], ..Hunter::default() };
        c.hunted(told(90.0));
        assert!(c.shown(9) && !c.shown(8), "not once more where the game thinks it is");
        // However fast the jet itself goes: between two ticks it closes in evenly.
        c.hunted(told(80.0));
        c.chase();
        let at = |c: &ClientState, partial| c.chasers[0].from([5.0, 200.0, 1000.0], partial);
        assert_eq!([at(&c, 0.0), at(&c, 0.5), at(&c, 1.0)], [[5.0, 200.0, 910.0], [5.0, 200.0, 915.0], [5.0, 200.0, 920.0]]);
        c.chase();
        assert_eq!(at(&c, 1.0), [5.0, 200.0, 930.0], "late news does not stop it");
        // It went off, or lost them: nobody says so, there is only no more word of it.
        for _ in 0..LOST {
            c.chase();
        }
        assert!(c.chasers.is_empty());
        for n in 0..40 {
            c.hunted(Hunter { missile: n, ..Hunter::default() });
        }
        assert_eq!(c.chasers.len(), 16, "no more than anyone could tell apart");
    }

    #[test]
    fn missiles_and_flares_go_at_the_press_and_are_counted_with_the_server() {
        let mut c = aloft(2, false);
        c.hear(Panel {
            entity: 1,
            mine: true,
            tick: 1,
            at: [0.0, 200.0, 0.0],
            speed: 4.0,
            throttle: 1.0,
            missiles: 2,
            salvos: 1,
            launched: 250,
            flared: 9,
            lock: 1.0,
            target: [0.0, 200.0, 90.0],
            ..Panel::default()
        });
        c.fly(&Sky, &|_, _| 1.0, [0.0; 2], 0.0);
        c.note([false; 2]);
        let names = |cues: Vec<Cue>| -> Vec<_> { cues.iter().map(|q| voice::CUES[usize::from(q.which)]).collect() };
        let heard = names(c.note([true, true]));
        assert!(["missile_launch", "flare_dispense", "voice_fox_two"].iter().all(|n| heard.contains(n)), "{heard:?}");
        assert_eq!(c.darts.len(), 1, "it is on its way");
        let now = c.panels[&1].1;
        assert_eq!((now.missiles, now.salvos, now.flared), (1, 0, 10), "and off the display");
        assert!(names(c.note([true, false])).is_empty() && c.darts.len() == 1, "not two at once");
        assert_eq!(names(c.note([false, true])), ["cannon_empty"]);
        for _ in 0..arms::PAUSE {
            c.note([false; 2]);
        }
        assert!(names(c.note([true, false])).contains(&"missile_launch"));
        let word = c.own.as_mut().unwrap().word();
        assert_eq!(word.fired, [252, 10]);
        // The server has heard of the first and its ground crew has put one back.
        c.hear(Panel { entity: 1, tick: 5, missiles: 2, salvos: 0, launched: 251, flared: 10, shot: 77, ..Panel::default() });
        assert_eq!(c.own.unwrap().aboard(), [1, 0]);
        c.note([false; 2]);
        assert_eq!(c.mirrored, [77], "the server's own of it is not shown twice");
    }

    #[test]
    fn a_crash_goes_up_at_once_and_only_once() {
        let mut c = aloft(2, false);
        c.fly(&Sky, &|_, _| 1.0, [0.0; 2], 0.0);
        c.note([false; 2]);
        // A blow that a whole jet survives and this one does not.
        c.own.as_mut().unwrap().told.damage = 90.0;
        c.own.as_mut().unwrap().pilot.blow = (1..100).map(|i| f64::from(i) * 0.05).find(|b| (20.0..90.0).contains(&rules::harm(*b))).unwrap();
        let heard: Vec<_> = c.note([true, false]).iter().map(|q| voice::CUES[usize::from(q.which)]).collect();
        assert!(heard.contains(&"catastrophic_explosion"), "{heard:?}");
        assert!(c.blasts.len() == 1 && c.own.unwrap().pilot.lost.is_some());
        assert!(c.note([true, true]).is_empty() && !c.heard.contains_key(&1), "its engine is silent");
        c.boom(Blast { jet: 1, size: 1.2, ..Blast::default() });
        assert!(c.blasts.len() == 1 && c.darts.is_empty(), "the server tells of the same one");
        // A busy server hears of it late: until then the jet does not come back.
        let word = c.word(false, [false; 2]).unwrap();
        c.word(false, [false; 2]);
        for t in 1..200 {
            c.fly(&Sky, &|_, _| 1.0, [0.0; 2], f64::from(t));
        }
        assert!(c.own.unwrap().pilot.lost.is_some());
        // It had it otherwise, and the jet flies on. The next crash is one again.
        c.blasts.clear();
        (c.own.as_mut().unwrap().told.damage, c.own.as_mut().unwrap().told.heard) = (0.0, word.n);
        for t in 200..400 {
            c.fly(&Sky, &|_, _| 1.0, [0.0; 2], f64::from(t));
        }
        c.note([false; 2]);
        let own = c.own.as_mut().unwrap();
        assert!(own.pilot.lost.is_none() && !own.ended);
        own.pilot.lost = Some(0.0);
        c.note([false; 2]);
        assert_eq!(c.blasts.len(), 1);
    }

    #[test]
    fn the_pilots_own_hit_is_seen_at_once_and_only_once() {
        let mut c = ClientState::default();
        let dart = arms::Dart::new(Craft::Felon, 0, 9, [0.0; 3], [0.0, 0.0, 5.0], [0.0; 3], arms::Aim::Ahead);
        c.strikes(&dart, [0.0, 64.0, 90.0]);
        assert_eq!((c.blasts.len(), c.guessed.len()), (1, 1));
        let told = Blast { jet: 77, at: [0.5, 64.5, 93.0], size: 0.7, dust: 0.8, ..Blast::default() };
        c.boom(told);
        assert!(c.blasts.len() == 1 && c.dust == [told] && c.guessed.is_empty(), "the server's word of it brings the dust");
        c.boom(Blast { jet: 78, ..told });
        assert_eq!(c.blasts.len(), 2, "another missile");
        c.boom(Blast { size: 0.0, ..told });
        assert!(c.blasts.len() == 2 && c.dust.len() == 2);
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
        let other = Stick { jet: 8, ..Default::default() }.after(Some(last));
        assert!(!other.launch && other.drag == [0.0; 2], "nor in another jet, whose first word was lost");
        let mut c = ClientState { riding: Some(9), ..Default::default() };
        assert_eq!(c.word(true, [false; 2]).map(|w| w.jet), Some(9), "each word says which jet it is for");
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

    struct Sky;
    impl pilot::Land for Sky {
        fn solids(&self, _: pilot::P, _: pilot::P) -> Vec<[pilot::P; 2]> {
            Vec::new()
        }
        fn bars(&self, _: pilot::P, _: pilot::P) -> Option<(pilot::P, bool)> {
            None
        }
        fn height(&self, _: f64, _: f64) -> Option<f64> {
            Some(0.0)
        }
        fn water(&self, _: pilot::P) -> bool {
            false
        }
        fn sky(&self, _: f64) -> bool {
            true
        }
    }

    /// A jet in the air under this client's own hands.
    fn aloft(mode: u8, stunt: bool) -> ClientState {
        let mut c = ClientState { riding: Some(1), mode, stunt, ..Default::default() };
        let speed = rules::tuning(Craft::Raptor, mode).dry as f32;
        let at = [0.0, 200.0, 0.0];
        c.hear(Panel { entity: 1, mine: true, at, speed, throttle: 1.0, ..Panel::default() });
        c.held = Some([0.0; 2]);
        c
    }

    #[test]
    fn the_jet_goes_with_the_finger_in_the_same_frame_and_needs_no_server() {
        for mode in 0..4 {
            for stunt in [false, true] {
                let mut c = aloft(mode, stunt);
                c.fly(&Sky, &|_, _| 1.0, [0.0; 2], 0.0);
                let first = c.shot.unwrap().turn;
                // A flick of 5 degrees up and 6 aside, seen at 60 frames a second.
                c.fly(&Sky, &|_, _| 1.0, [3.0, -2.5], 1.0 / 3.0);
                let seen = c.shot.unwrap().turn.off(first);
                assert!(seen > 1.0, "mode {mode} {stunt}: the picture turns {seen} in the first frame");
                assert!(c.attitude(1, 1.0).unwrap().off(Turn::default()) > 0.4, "and so does the jet");
                c.fly(&Sky, &|_, _| 1.0, [6.0, -5.0], 2.0 / 3.0);
                for n in 3..40 {
                    c.fly(&Sky, &|_, _| 1.0, [6.0, -5.0], f64::from(n) / 3.0);
                }
                let pitch = c.attitude(1, 1.0).unwrap().angles(0.0)[1];
                assert!((-9.0..-4.0).contains(&pitch), "mode {mode} {stunt}: {pitch}");
                let own = c.own.unwrap();
                assert!(own.pilot.at[2] > f64::from(own.told.speed) * 10.0, "and flies on: {:?}", own.pilot.at);
            }
        }
    }

    #[test]
    fn at_a_pc_the_look_turns_as_far_as_on_foot_and_can_be_the_other_way_about() {
        let mut c = aloft(1, false);
        c.fly(&Sky, &|_, _| 1.0, [0.0; 2], 0.0);
        c.fly(&Sky, &|_, _| 1.0, [10.0, 6.0], 1.0 / 3.0);
        let [yaw, pitch, _] = c.own.unwrap().pilot.aim.look.angles(0.0);
        assert!((yaw - 10.0).abs() < 0.3 && (pitch - 6.0).abs() < 0.3, "{yaw} {pitch}");
        c.inverts = true;
        assert_eq!(c.finger([13.0, 11.0]), [3.0, -5.0]);
    }

    #[test]
    fn at_a_pc_a_pilot_looks_round_without_steering() {
        for stunt in [false, true] {
            let mut c = aloft(1, stunt);
            let mut look = [0.0f32; 2];
            let mut fly = |c: &mut ClientState, frames: std::ops::Range<u32>, by: [f32; 2]| {
                for n in frames {
                    look = [look[0] + by[0], look[1] + by[1]];
                    c.fly(&Sky, &|_, _| 1.0, look, f64::from(n) / 3.0);
                }
            };
            fly(&mut c, 0..2, [0.0; 2]);
            let (way, view) = (c.attitude(1, 1.0).unwrap(), c.shot.unwrap().turn);
            c.desk.see(Default::default(), false, true);
            fly(&mut c, 2..32, [4.0, 1.0]);
            assert_eq!((c.orbit, c.dragged), ([120.0, 30.0], [0.0; 2]), "{stunt}");
            assert!(c.attitude(1, 1.0).unwrap().off(way) < 0.5, "{stunt}: the jet stays on its way");
            assert!(c.shot.unwrap().turn.off(view) > 90.0, "{stunt}: and the view goes round it");
            // Round and round, but never over its head.
            fly(&mut c, 32..92, [4.0, 4.0]);
            assert_eq!(c.orbit, [0.0, desk::STEEP], "{stunt}");
            c.desk.see(Default::default(), false, false);
            fly(&mut c, 92..152, [0.0; 2]);
            assert_eq!(c.orbit, [0.0; 2], "{stunt}: let go of, it is behind the jet again");
            assert!(c.shot.unwrap().turn.off(view) < 6.0 && c.attitude(1, 1.0).unwrap().off(way) < 0.5, "{stunt}");
        }
    }

    #[test]
    fn at_a_pc_getting_out_takes_a_moment_in_the_air_and_none_on_the_ground() {
        let mut c = aloft(1, false);
        c.fly(&Sky, &|_, _| 1.0, [0.0; 2], 0.0);
        assert_eq!((0..99).take_while(|_| !c.leaves(true)).count() as u32, desk::LEAVES);
        assert!(!c.leaves(false) && c.leaving == 0 && !c.leaves(true), "let go of, it begins anew");
        c.own.as_mut().unwrap().pilot.grounded = true;
        assert!(!c.leaves(false) && c.leaves(true) && c.leaving == 0);
        c.riding = None;
        assert!(c.leaves(true), "and on foot it is for sneaking");
    }

    #[test]
    fn at_a_pc_a_key_turns_the_smoke_off_and_on_as_it_was() {
        let mut c = aloft(1, false);
        c.puff();
        assert_eq!((c.smoke, c.changed.0), (1, "WHITE SMOKE"), "never chosen, it is white");
        c.smoke = 3;
        c.puff();
        assert_eq!((c.smoke, c.changed.0), (0, "SMOKE OFF"));
        c.puff();
        assert_eq!((c.smoke, c.changed.0), (3, "BLUE SMOKE"));
        c.swap_hands();
        assert!(c.stunt && c.changed.0.starts_with("STUNT"));
        c.swap_hands();
        assert!(!c.stunt && c.changed.0.starts_with("EASY"));
        (0..99).for_each(|_| c.fade());
        assert_eq!(c.changed.1, 0);
    }

    #[test]
    fn it_flies_the_same_at_any_frame_rate_and_not_at_all_while_paused() {
        let end = |per_tick: u32| {
            let mut c = aloft(1, false);
            let mut look = [0.0f32; 2];
            c.fly(&Sky, &|_, _| 1.0, look, 0.0);
            for t in 0..30 {
                for f in 1..=per_tick {
                    if t < 15 {
                        look[0] += 4.0 / per_tick as f32;
                    }
                    c.fly(&Sky, &|_, _| 1.0, look, f64::from(t) + f64::from(f) / f64::from(per_tick));
                }
            }
            c.own.unwrap().pilot
        };
        let base = end(6);
        for rate in [1, 2, 3, 8] {
            let other = end(rate);
            let far = far(base.at, other.at);
            assert!(base.turn.off(other.turn) < 6.0 && far < 6.0, "{rate} frames a tick: {far}");
        }
        let mut c = aloft(1, false);
        (0..600).for_each(|_| c.fly(&Sky, &|_, _| 1.0, [0.0; 2], 5.0));
        let was = c.own.unwrap().pilot.at;
        (0..600).for_each(|_| c.fly(&Sky, &|_, _| 1.0, [0.0; 2], 5.0));
        assert_eq!(c.own.unwrap().pilot.at, was);
    }

    #[test]
    fn the_server_goes_by_where_the_pilot_has_flown_and_no_further_than_a_jet_can() {
        let word = |at: [f64; 3], moved| {
            let flown = Flown { at, go: [0.0, 0.0, 3.0], speed: 3.0, throttle: 0.7, facing: [0.0, -5.0, 20.0], moved, blow: 0.6, ..Flown::default() };
            Stick { mode: 1, flown: Some(flown), ..Stick::default() }
        };
        let mut j = Jet::default();
        assert!(j.led(Some((Stick::default(), 1)), [0.0; 3]).is_none() && !j.led, "a client that does not fly it");
        let mut at = [0.0, 100.0, 0.0];
        for n in 1..60 {
            let (by, f) = j.led(Some((word([0.0, 100.0, f64::from(n) * 3.0], 0), 1)), at).unwrap();
            assert!(f.blow > 0.5 && j.flight.speed == 3.0 && j.flight.roll == 20.0);
            at = std::array::from_fn(|i| at[i] + by[i]);
            j.left = Some(at);
        }
        assert_eq!((at[2], j.moved), (177.0, 0));
        // No word for a few ticks: on as it went, then it waits. The blow is told once.
        let old = word(at, 0);
        for since in 2..12 {
            let (by, f) = j.led(Some((old, since)), at).unwrap();
            assert_eq!((by[2], f.blow), (if since < GOES_ON { 3.0 } else { 0.0 }, 0.0));
        }
        // Someone else moves it: the pilot's client is told, and its old places do not count.
        j.left = Some([5.0, 100.0, 0.0]);
        let (by, _) = j.led(Some((old, 1)), at).unwrap();
        assert_eq!((by, j.moved), ([0.0; 3], 1));
        j.left = Some(at);
        assert_eq!(j.led(Some((word([at[0], at[1], at[2] + 2.0], 1), 1)), at).unwrap().0, [0.0, 0.0, 2.0]);
        // Nor does one half the world away, or one that is no place at all.
        j.left = Some(at);
        assert_eq!(j.led(Some((word([90_000.0, 100.0, 0.0], 1), 1)), at).unwrap().0, [0.0; 3]);
        assert_eq!(j.moved, 2);
        assert!(j.led(Some((word([f64::NAN, 100.0, 0.0], 2), 1)), at).is_none());
    }

    #[test]
    fn the_pilots_client_goes_where_the_server_puts_the_jet() {
        let mut c = aloft(1, false);
        c.fly(&Sky, &|_, _| 1.0, [0.0; 2], 0.0);
        c.fly(&Sky, &|_, _| 1.0, [0.0; 2], 2.0);
        let was = c.own.unwrap().pilot.at;
        c.hear(Panel { entity: 1, tick: 9, at: [0.0, 200.0, 1.0], damage: 30.0, ..Panel::default() });
        assert_eq!(c.own.unwrap().pilot.at, was, "an old place is no matter");
        assert_eq!(c.own.unwrap().panel().damage, 30.0, "but the hull is the server's");
        c.hear(Panel { entity: 1, tick: 10, at: [500.0, 90.0, 1.0], moved: 1, ..Panel::default() });
        let own = c.own.as_mut().unwrap();
        assert_eq!((own.pilot.at, own.word().moved), ([500.0, 90.0, 1.0], 1));
    }

    #[test]
    fn what_became_of_the_jet_is_told_once_and_never_lost() {
        let mut own = Own::default();
        (own.pilot.blow, own.pilot.scraped) = (0.8, true);
        let first = Stick { flown: Some(own.word()), ..Stick::default() };
        let second = Stick { flown: Some(own.word()), ..Stick::default() };
        assert!(second.flown.unwrap().blow == 0.0 && !second.flown.unwrap().scraped);
        // Two words in one tick of the server's: the second does not hide the first.
        let both = second.after(Some(first)).flown.unwrap();
        assert!((both.blow - 0.8).abs() < 1.0e-6 && both.scraped);
    }

    #[test]
    fn the_pilot_hears_the_jet_at_once() {
        let mut c = aloft(1, false);
        c.fly(&Sky, &|_, _| 1.0, [0.0; 2], 0.0);
        c.note([false; 2]);
        let hears = |c: &mut ClientState| -> Vec<_> { c.note([false; 2]).iter().map(|q| voice::CUES[usize::from(q.which)]).collect() };
        assert!(hears(&mut c).is_empty());
        c.own.as_mut().unwrap().pilot.flight.burner = true;
        assert_eq!(hears(&mut c), ["afterburner_ignite"]);
        c.own.as_mut().unwrap().pilot.scraped = true;
        assert_eq!(hears(&mut c), ["impact"]);
        assert!(c.shake > 0.5);
    }
}
