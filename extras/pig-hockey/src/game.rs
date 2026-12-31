//! `/rink`: a match of pig hockey against the `brain`, high over the player's own world.
//!
//! The opponent's body is a mannequin: it slides, falls and is knocked away by the game's own rules.
//! Each tick it gets the push that a player's keys give a player. Its hits are those of a hidden
//! player who stands in the same place, so they reach, charge and push as anyone's.
use crate::{
    brain::{self, Body, Brain, Keys, Level, P, Target},
    rink,
};
use mod_api::{
    BlockUpdateFlags, Command, CommandInvocation, EntityRef, GameMode, Hand, HostBlockStates, LevelRef,
    PermissionLevel, PlayerRef, RegisterCommandsEvent, ServerHost, SpawnReason, Text,
};
use std::{
    collections::VecDeque,
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

/// The height of the ice. Mountains end below it, and the stands end below the sky's limit.
const HEIGHT: i32 = 262;
/// An inning, as on the real rink's board.
const SECONDS: u32 = 240;
/// Blocks set in a tick: a phone goes on running meanwhile.
const AT_ONCE: usize = 1200;
const NAME: &str = "PigBot";
/// What both hit with. Its mark is how it is found again.
const STICK: &str = "stick[enchantments={knockback:1},custom_name={text:\"KB stick\",italic:false},custom_data={pig_hockey:1b}]";
/// How high the pig floats: level with the glass, 3.3 over the floor its blocks lie on.
const HANG: f64 = 2.3;
/// How much of its speed a thing on packed ice keeps in a tick, beyond what one in the air keeps.
const ICE_SLIP: f64 = 0.98;
const UUID: u128 = 0x7069_675f_686f_636b_6579;
/// Everything alive or written on the rink carries it, so that nothing is left behind.
const TAG: &str = "pig_hockey_rink";

/// Where a rink stands in this world, and how to bring its player back. Kept in the world's folder.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    middle: [i32; 3],
    from: [f64; 3],
    yaw: f32,
    mode: GameMode,
}

impl Place {
    fn write(&self) -> String {
        let ([x, y, z], [a, b, c]) = (self.middle, self.from);
        format!("{x} {y} {z} {a} {b} {c} {} {}", self.yaw, mode_name(self.mode))
    }

    fn read(text: &str) -> Option<Self> {
        let w: Vec<&str> = text.split_whitespace().collect();
        let [x, y, z, a, b, c, yaw, mode] = w[..] else { return None };
        Some(Self {
            middle: [x.parse().ok()?, y.parse().ok()?, z.parse().ok()?],
            from: [a.parse().ok()?, b.parse().ok()?, c.parse().ok()?],
            yaw: yaw.parse().ok()?,
            mode: [GameMode::Survival, GameMode::Creative, GameMode::Adventure, GameMode::Spectator]
                .into_iter()
                .find(|&m| mode_name(m) == mode)?,
        })
    }

    /// A place of the rink in the world: its feet are on the ice.
    fn spot(&self, [x, z]: P) -> [f64; 3] {
        let [a, b, c] = self.middle.map(f64::from);
        [a + 0.5 + x, b + 1.0, c + 0.5 + z]
    }

    fn on_rink(&self, at: [f64; 3]) -> P {
        [at[0] - f64::from(self.middle[0]) - 0.5, at[2] - f64::from(self.middle[2]) - 0.5]
    }
}

fn mode_name(mode: GameMode) -> &'static str {
    match mode {
        GameMode::Creative => "creative",
        GameMode::Adventure => "adventure",
        GameMode::Spectator => "spectator",
        _ => "survival",
    }
}

fn note(host: &dyn ServerHost) -> Option<PathBuf> {
    Some(host.world_dir()?.join("sunrise-mod-data").join("pig_hockey_rink.txt"))
}

enum Now {
    Build { from: usize },
    /// The pig waits over the middle, and the players wait.
    FaceOff { left: u32 },
    Play,
    /// A goal, or the end: a moment to look at it.
    Pause { left: u32, over: bool },
    Clear { from: usize },
}

struct Match {
    level: LevelRef,
    place: Place,
    me: PlayerRef,
    /// None without an opponent.
    skill: Option<Level>,
    now: Now,
    blocks: Vec<rink::Block>,
    body: Option<EntityRef>,
    hitter: Option<PlayerRef>,
    pig: Option<EntityRef>,
    brain: Brain,
    seen: VecDeque<(Body, Body)>,
    before: Option<(P, P)>,
    /// Ticks since the opponent's last hit: its charge.
    charge: i32,
    ticks: u32,
    score: [u32; 2],
    hits: u32,
    /// Where the player last hit the pig, and their longest shot so far.
    shot: Option<P>,
    longest: f64,
    /// The player's hit is a tick old, and the pig flies.
    look: bool,
}

#[derive(Default)]
pub struct Rink {
    game: Mutex<Option<Match>>,
    /// The entities the player hit since the last tick.
    hits: Mutex<Vec<i32>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn commands(rink: &Arc<Rink>, event: &mut RegisterCommandsEvent<'_>) {
    let games = [
        ("rink", Some(Level::Normal)),
        ("rink easy", Some(Level::Easy)),
        ("rink normal", Some(Level::Normal)),
        ("rink hard", Some(Level::Hard)),
        ("rink solo", None),
    ];
    for (usage, skill) in games {
        let rink = rink.clone();
        event.commands.push(Command::new(usage).executes(move |host, _, call| rink.start(host, call, skill)));
    }
    let rink = rink.clone();
    event.commands.push(Command::new("rink stop").executes(move |host, _, call| rink.stop(host, call)));
}

fn no(why: &str) -> Box<Text> {
    Box::new(Text::literal(why))
}

impl Rink {
    fn start(&self, host: &mut dyn ServerHost, call: &CommandInvocation, skill: Option<Level>) -> Result<i32, Box<Text>> {
        let me = call.player().ok_or_else(|| no("Only a player can play."))?;
        let who = me.entity();
        let (Some(level), Some(at)) = (who.level(host), who.position(host)) else {
            return Err(no("You are not in a world yet."));
        };
        if level.dimension_id() != "minecraft:overworld" {
            return Err(no("Go to the Overworld first: the rink is built there."));
        }
        let mut game = lock(&self.game);
        if let Some(game) = game.as_mut() {
            if game.me != me {
                return Err(no("Someone else is on the rink."));
            }
            if matches!(game.now, Now::Clear { .. } | Now::Build { .. }) {
                return Err(no("One moment: the rink is still being built or taken down."));
            }
            game.skill = skill;
            game.fresh(host);
            return Ok(1);
        }
        let note = note(host).ok_or_else(|| no("This world has no folder to remember the rink in."))?;
        let blocks = rink::blocks();
        // One that stands already is used again. Its player's way home is the first one.
        let old = fs::read_to_string(&note).ok().and_then(|text| Place::read(&text));
        let place = match old {
            Some(place) => place,
            None => {
                if level.height(host).is_none_or(|(low, high)| low + high <= HEIGHT + rink::TOP) {
                    return Err(no("This world is not high enough for the rink."));
                }
                let place = Place {
                    middle: [at[0].floor() as i32, HEIGHT, at[2].floor() as i32],
                    from: at,
                    yaw: who.rotation(host).map_or(0.0, |r| r[0]),
                    mode: me.game_mode(host).unwrap_or(GameMode::Survival),
                };
                // Nothing of the player's is built over.
                let states = |[x, y, z]: [i32; 3]| {
                    let [a, b, c] = place.middle;
                    level.block_state(host, [a + x, b + y, c + z])
                };
                for (at, _) in &blocks {
                    if let Some(state) = states(*at)
                        && host.block_states().is_air(state) != Some(true)
                    {
                        return Err(no("Something is built high up here. Walk 100 blocks away and try again."));
                    }
                }
                fs::create_dir_all(note.parent().expect("a folder"))
                    .and_then(|()| fs::write(&note, place.write()))
                    .map_err(|_| no("The rink could not be saved, so it was not built."))?;
                place
            }
        };
        let seed = (at[0].to_bits() ^ at[2].to_bits().rotate_left(17)) ^ 0x9E37_79B9;
        *game = Some(Match {
            level,
            place,
            me,
            skill,
            now: Now::Build { from: 0 },
            blocks,
            body: None,
            hitter: None,
            pig: None,
            brain: Brain::new(skill.unwrap_or(Level::Normal), seed),
            seen: VecDeque::new(),
            before: None,
            charge: 0,
            ticks: 0,
            score: [0; 2],
            hits: 0,
            shot: None,
            longest: 0.0,
            look: false,
        });
        say(host, me, "Building the rink above you...");
        Ok(1)
    }

    fn stop(&self, host: &mut dyn ServerHost, call: &CommandInvocation) -> Result<i32, Box<Text>> {
        let me = call.player().ok_or_else(|| no("Only a player can do that."))?;
        let place = note(host).and_then(|n| fs::read_to_string(n).ok()).and_then(|text| Place::read(&text));
        let mut game = lock(&self.game);
        if game.is_none() {
            // The world was closed on the rink: everything needed is in the note.
            let (Some(place), Some(level)) = (place, me.entity().level(host)) else {
                return Err(no("There is no rink here. /rink builds one."));
            };
            if level.dimension_id() != "minecraft:overworld" {
                return Err(no("Go to the Overworld first."));
            }
            *game = Some(Match {
                level,
                place,
                me,
                skill: None,
                now: Now::Play,
                blocks: rink::blocks(),
                body: None,
                hitter: None,
                pig: None,
                brain: Brain::new(Level::Normal, 1),
                seen: VecDeque::new(),
                before: None,
                charge: 0,
                ticks: 0,
                score: [0; 2],
                hits: 0,
                shot: None,
                longest: 0.0,
                look: false,
            });
        }
        let game = game.as_mut().expect("a game");
        if game.me != me {
            return Err(no("Someone else is on the rink."));
        }
        game.now = Now::Clear { from: 0 };
        say(host, me, "Taking the rink down...");
        Ok(1)
    }

    pub fn hit(&self, host: &mut dyn ServerHost, entity: i32) {
        if host.players().acting_player().is_some_and(|p| p.is_fake(host) != Some(true)) {
            lock(&self.hits).push(entity);
        }
    }

    pub fn forget(&self) {
        *lock(&self.game) = None;
        lock(&self.hits).clear();
    }

    pub fn tick(&self, host: &mut dyn ServerHost, level: LevelRef) {
        // Out of the lock while it runs: its own hits come back to `hit`.
        let Some(mut game) = ({
            let mut game = lock(&self.game);
            if game.as_ref().is_some_and(|g| g.level == level) { game.take() } else { None }
        }) else {
            return;
        };
        let hits = std::mem::take(&mut *lock(&self.hits));
        if game.tick(host, &hits) {
            *lock(&self.game) = Some(game);
        }
    }
}

fn say(host: &mut dyn ServerHost, me: PlayerRef, line: &str) {
    run(host, me, &format!("tellraw @s {{\"text\":\"{line}\",\"color\":\"gold\"}}"));
}

fn run(host: &mut dyn ServerHost, me: PlayerRef, line: &str) -> bool {
    me.entity().run_command(host, line, PermissionLevel::Gamemasters, true)
}

fn data(host: &mut dyn ServerHost, entity: EntityRef, tag: &str) -> bool {
    entity.run_command(host, &format!("data merge entity @s {tag}"), PermissionLevel::Gamemasters, true)
}

fn hold(host: &mut dyn ServerHost, entity: EntityRef) {
    let line = format!("item replace entity @s weapon.mainhand with {STICK}");
    entity.run_command(host, &line, PermissionLevel::Gamemasters, true);
}

fn title(host: &mut dyn ServerHost, me: PlayerRef, big: &str, small: &str, color: &str) {
    run(host, me, "title @s times 0 25 5");
    run(host, me, &format!("title @s subtitle {{\"text\":\"{small}\"}}"));
    run(host, me, &format!("title @s title {{\"text\":\"{big}\",\"color\":\"{color}\"}}"));
}

impl Match {
    /// False when there is nothing left to do.
    fn tick(&mut self, host: &mut dyn ServerHost, hits: &[i32]) -> bool {
        if self.me.level(host).is_none() {
            // Gone. The note stays, and with it the way home.
            self.empty(host);
            return false;
        }
        match self.now {
            Now::Build { from } => {
                if let Some(next) = self.set(host, from, false) {
                    self.now = Now::Build { from: next };
                } else {
                    self.board(host);
                    self.fresh(host);
                }
                return true;
            }
            Now::Clear { from } => {
                if from == 0 {
                    self.empty(host);
                    run(host, self.me, "scoreboard objectives remove pig_rink");
                }
                if let Some(next) = self.set(host, from, true) {
                    // They stand on it until the last block: only then they go home.
                    self.now = Now::Clear { from: next };
                    return true;
                }
                self.take_stick(host);
                self.me.entity().teleport_to(host, self.place.from, Some([self.place.yaw, 0.0]));
                self.me.set_game_mode(host, self.place.mode);
                if let Some(note) = note(host) {
                    let _ = fs::remove_file(note);
                }
                say(host, self.me, "The rink is gone. /rink builds it again.");
                return false;
            }
            _ => {}
        }

        let Some(at) = self.me.entity().position(host) else { return true };
        let mine = self.place.on_rink(at);
        let low = f64::from(self.place.middle[1]);
        if mine[0].abs() > 60.0 || mine[1].abs() > 45.0 || at[1] < low - 5.0 {
            self.empty(host);
            run(host, self.me, "scoreboard objectives remove pig_rink");
            self.take_stick(host);
            self.me.set_game_mode(host, self.place.mode);
            say(host, self.me, "You left the rink. /rink brings you back, /rink stop takes it down.");
            return false;
        }
        // Nobody dies or starves here.
        if let Some(living) = host.living(self.me.entity()) {
            let full = living.max_health(host).unwrap_or(20.0);
            living.set_health(host, full);
        }
        self.me.set_food_level(host, 20);

        let (Some(pig), true) = (self.pig, self.pig.and_then(|p| p.position(host)).is_some()) else {
            self.face_off(host);
            return true;
        };
        if let Some(living) = host.living(pig) {
            living.set_health(host, 10.0);
        }
        self.float(host, pig);
        match self.now {
            Now::FaceOff { left } => {
                pig.teleport_to(host, self.over_middle(), None);
                let _ = pig.set_delta_movement(host, [0.0; 3]);
                if left % 20 == 0 && left > 0 {
                    title(host, self.me, &(left / 20).to_string(), "", "yellow");
                    self.sound(host, "minecraft:block.note_block.hat", 1.0);
                }
                self.now = if left == 0 {
                    title(host, self.me, "GO!", "", "green");
                    self.sound(host, "minecraft:block.note_block.pling", 2.0);
                    Now::Play
                } else {
                    Now::FaceOff { left: left - 1 }
                };
            }
            Now::Pause { left, over } => {
                if left > 0 {
                    self.now = Now::Pause { left: left - 1, over };
                } else if !over {
                    self.face_off(host);
                }
                // After the end the pig stays, to practise on.
            }
            _ => self.play(host, hits, pig, mine),
        }
        true
    }

    fn play(&mut self, host: &mut dyn ServerHost, hits: &[i32], pig: EntityRef, mine: P) {
        let Some(spot) = pig.position(host) else { return };
        let ball = self.place.on_rink(spot);
        let (last_ball, last_mine) = self.before.replace((ball, mine)).unwrap_or((ball, mine));
        let pig_now = Body { at: ball, speed: brain::sub(ball, last_ball) };
        let me_now = Body { at: mine, speed: brain::sub(mine, last_mine) };

        if self.look {
            self.look = false;
            self.brain.saw_a_shot(pig_now);
        }
        for &hit in hits {
            if hit == pig.id() as i32 {
                self.hits += 1;
                self.end_shot(ball);
                self.shot = Some(ball);
                self.look = true;
            } else if self.body.is_some_and(|b| hit == b.id() as i32) {
                self.hits += 1;
            }
        }

        if self.skill.is_some() {
            self.opponent(host, pig, pig_now, me_now);
        }

        if ball[0].abs() > rink::out_of_play()[0] || ball[1].abs() > rink::out_of_play()[1] {
            say(host, self.me, "The pig got out. Face-off!");
            self.face_off(host);
            return;
        }
        if rink::goal(ball) {
            // Red is the opponent's end.
            let mine = ball[0] > 0.0;
            self.end_shot(ball);
            self.score[usize::from(!mine)] += 1;
            self.show(host);
            let score = format!("{} : {}", self.score[0], self.score[1]);
            if mine {
                title(host, self.me, "GOAL!", &score, "green");
                self.sound(host, "minecraft:entity.player.levelup", 1.0);
            } else {
                title(host, self.me, "PigBot scores", &score, "red");
                self.sound(host, "minecraft:block.note_block.bass", 0.6);
            }
            self.now = Now::Pause { left: 40, over: false };
            return;
        }
        self.ticks += 1;
        if self.ticks % 20 == 0 {
            self.show(host);
            if self.ticks / 20 >= SECONDS {
                self.over(host);
            }
        }
    }

    fn end_shot(&mut self, ball: P) {
        if let Some(from) = self.shot.take() {
            self.longest = self.longest.max(brain::len(brain::sub(ball, from)));
        }
    }

    fn opponent(&mut self, host: &mut dyn ServerHost, pig: EntityRef, pig_now: Body, me_now: Body) {
        let (Some(body), Some(at)) = (self.body, self.body.and_then(|b| b.position(host))) else {
            self.arrive(host);
            return;
        };
        if let Some(living) = host.living(body) {
            living.set_health(host, 20.0);
        }
        self.seen.push_back((pig_now, me_now));
        while self.seen.len() > self.brain.level.late() + 1 {
            self.seen.pop_front();
        }
        let &(ball, them) = self.seen.front().expect("just seen");
        let late = (self.seen.len() - 1) as f64;
        // It guesses where they are by now, as anyone does.
        let guess = |b: Body| Body { at: brain::add(b.at, b.speed, late * 0.8), ..b };
        let speed = body.delta_movement(host).unwrap_or([0.0; 3]);
        let me = Body { at: self.place.on_rink(at), speed: [speed[0], speed[2]] };
        let keys = self.brain.think(me, guess(ball), guess(them));
        self.charge += 1;
        self.walk(host, body, speed, keys);
        if let Some(target) = keys.hit {
            let whom = match target {
                Target::Pig => pig,
                Target::Player => self.me.entity(),
            };
            self.strike(host, body, at, whom, keys);
        }
    }

    /// The push that these keys give a player (`LivingEntity.travel`), before the body's own tick
    /// slides it, brakes it and stops it at the walls.
    fn walk(&self, host: &mut dyn ServerHost, body: EntityRef, speed: [f64; 3], keys: Keys) {
        let ground = body.on_ground(host) == Some(true);
        let run = if keys.sprint { 1.3 } else { 1.0 };
        // On packed ice, and in the air.
        let slip: f64 = 0.98 * 0.91;
        let push = 0.98 * if ground { 0.1 * run * 0.216_000_02 / slip.powi(3) * 0.91_f64.powi(3) } else { 0.02 * run };
        let _ = body.set_delta_movement(
            host,
            [speed[0] + keys.walk[0] * push, speed[1], speed[2] + keys.walk[1] * push],
        );
        let yaw = yaw(keys.look);
        body.set_rotation(host, yaw, 10.0);
        body.set_head_yaw(host, yaw);
        let _ = body.set_body_yaw(host, yaw);
    }

    fn strike(&mut self, host: &mut dyn ServerHost, body: EntityRef, at: [f64; 3], whom: EntityRef, keys: Keys) {
        if let Some(living) = host.living(body) {
            living.swing(host, Hand::Main, false);
        }
        // A miss is a miss: from its eye to the nearest of the body, three blocks.
        let Some([low, high]) = whom.bounding_box(host) else { return };
        let eye = [at[0], at[1] + 1.62, at[2]];
        let gap = (0..3).map(|i| (eye[i] - eye[i].clamp(low[i], high[i])).powi(2)).sum::<f64>().sqrt();
        if gap > 3.0 {
            return;
        }
        let Some(hitter) = self.hitter else { return };
        let hand = hitter.entity();
        hand.teleport_to(host, at, Some([yaw(keys.look), 10.0]));
        hand.set_rotation(host, yaw(keys.look), 10.0);
        hand.set_sprinting(host, keys.sprint);
        hitter.set_attack_strength_ticker(host, self.charge);
        let _ = hitter.attack(host, whom);
        hand.set_sprinting(host, false);
        // Out of the way, where nobody can hit it or see it.
        hand.teleport_to(host, [at[0], at[1] - 40.0, at[2]], None);
        self.charge = 0;
    }

    /// Sets or clears the rink's next blocks. None once all are.
    fn set(&self, host: &mut dyn ServerHost, from: usize, clear: bool) -> Option<usize> {
        let [a, b, c] = self.place.middle;
        let air = host.block_state_id("minecraft:air")?;
        // From the top down when it goes, so that the carpets don't drop.
        let place = |i: usize| if clear { self.blocks.len() - 1 - i } else { i };
        let end = (from + AT_ONCE).min(self.blocks.len());
        for i in from..end {
            let ([x, y, z], block) = self.blocks[place(i)];
            let state = if clear { air } else { host.block_state_id(block).unwrap_or(air) };
            let flags = BlockUpdateFlags::CLIENTS | BlockUpdateFlags::KNOWN_SHAPE | BlockUpdateFlags::SUPPRESS_DROPS;
            if self.level.set_block(host, [a + x, b + y, c + z], state, flags).is_err() {
                // Not loaded yet: again next tick, from here.
                return Some(i);
            }
        }
        (end < self.blocks.len()).then_some(end)
    }

    /// Takes away all that is not a block.
    fn empty(&mut self, host: &mut dyn ServerHost) {
        host.commands().run_command(&format!("kill @e[type=!player,tag={TAG}]"));
        for it in [self.pig.take(), self.body.take()].into_iter().flatten() {
            it.discard(host);
        }
        if let Some(hitter) = self.hitter.take() {
            hitter.remove_fake(host);
        }
    }

    /// It neither sinks nor rises, and slides as if it lay on the ice: that brakes it a little more
    /// than the air does.
    fn float(&self, host: &mut dyn ServerHost, pig: EntityRef) {
        let (Some([x, y, z]), Some([a, _, c])) = (pig.position(host), pig.delta_movement(host)) else { return };
        let high = self.over_middle()[1];
        if (y - high).abs() > 0.01 {
            pig.teleport_to(host, [x, high, z], None);
        }
        let _ = pig.set_delta_movement(host, [a * ICE_SLIP, 0.0, c * ICE_SLIP]);
    }

    fn over_middle(&self) -> [f64; 3] {
        let [x, y, z] = self.place.spot([0.0, 0.0]);
        [x, y + HANG, z]
    }

    fn take_stick(&self, host: &mut dyn ServerHost) {
        run(host, self.me, "clear @s stick[custom_data~{pig_hockey:1b}]");
    }

    /// The writing: the names on the wall and the score over the middle.
    fn board(&mut self, host: &mut dyn ServerHost) {
        host.commands().run_command(&format!("kill @e[type=text_display,tag={TAG}]"));
        let mut write = |[x, y, z]: [f64; 3], turn: f32, size: f32, tag: &str, text: &str, color: &str| {
            let [a, _, c] = self.place.spot([x, z]);
            let y = f64::from(self.place.middle[1]) + y;
            host.commands().run_command(&format!(
                "summon text_display {a} {y} {c} {{Tags:[{TAG},{tag}],Rotation:[{turn}f,0f],background:0,text:{{text:\"{text}\",color:\"{color}\"}},brightness:{{sky:15,block:15}},transformation:{{left_rotation:[0f,0f,0f,1f],right_rotation:[0f,0f,0f,1f],translation:[0f,0f,0f],scale:[{size}f,{size}f,{size}f]}}}}"
            ));
        };
        // On the near wall one looks at them from the ice: they face -z.
        write([15.0, 3.6, 14.45], 180.0, 5.0, "ad", "NELLS DINER", "gold");
        write([-1.0, 3.6, 14.45], 180.0, 5.0, "ad", "PIG HOCKEY", "light_purple");
        write([-16.0, 3.6, 14.45], 180.0, 5.0, "ad", "PABLOS FISH", "white");
        write([0.0, 15.0, 3.55], 0.0, 9.0, "pig_hockey_score", "0 : 0", "red");
        write([0.0, 15.0, -3.55], 180.0, 9.0, "pig_hockey_score", "0 : 0", "red");
        run(host, self.me, "scoreboard objectives remove pig_rink");
        run(host, self.me, "scoreboard objectives add pig_rink dummy \"Inning\"");
        run(host, self.me, "scoreboard objectives setdisplay sidebar pig_rink");
    }

    fn show(&self, host: &mut dyn ServerHost) {
        let left = SECONDS.saturating_sub(self.ticks / 20);
        let [mine, theirs] = self.score;
        for (name, value) in [("Remaining", left), ("You", mine), (NAME, theirs)] {
            run(host, self.me, &format!("scoreboard players set {name} pig_rink {value}"));
        }
        if self.ticks % 20 != 0 || self.ticks == 0 {
            // The board over the ice, only when it changed.
            host.commands().run_command(&format!(
                "execute as @e[type=text_display,tag=pig_hockey_score] run data modify entity @s text set value {{text:\"{mine} : {theirs}\",color:\"red\"}}"
            ));
        }
    }

    /// A new match on the rink that stands.
    fn fresh(&mut self, host: &mut dyn ServerHost) {
        self.brain = Brain::new(self.skill.unwrap_or(Level::Normal), u64::from(self.ticks) * 977 + 5);
        (self.score, self.ticks, self.hits, self.longest) = ([0; 2], 0, 0, 0.0);
        self.show(host);
        self.take_stick(host);
        run(host, self.me, &format!("give @s {STICK}"));
        self.face_off(host);
        match self.skill {
            Some(level) => say(host, self.me, &format!("You against PigBot ({level:?}). Hold the KB stick, and hit the pig into the RED goal!")),
            None => say(host, self.me, "Just you and the pig. Hit it into the RED goal with the KB stick!"),
        }
        say(host, self.me, "/rink easy, normal, hard or solo starts again. /rink stop brings you home.");
    }

    fn face_off(&mut self, host: &mut dyn ServerHost) {
        self.empty_players(host);
        self.me.set_game_mode(host, GameMode::Adventure);
        self.me.entity().teleport_to(host, self.place.spot([-5.0, 0.0]), Some([-90.0, 10.0]));
        self.pig = self.level.spawn_mob(host, "minecraft:pig", self.over_middle(), SpawnReason::Command);
        if let Some(pig) = self.pig {
            pig.add_tag(host, TAG);
            pig.set_no_gravity(host, true);
            // A pink one that has grown up, whatever lives in this place. Only hits move it.
            data(host, pig, "{variant:\"minecraft:temperate\",Age:0,PersistenceRequired:1b,attributes:[{id:\"minecraft:movement_speed\",base:0.0}]}");
        }
        if self.skill.is_some() {
            self.arrive(host);
        }
        self.seen.clear();
        self.before = None;
        self.shot = None;
        self.look = false;
        self.now = Now::FaceOff { left: 60 };
    }

    fn empty_players(&mut self, host: &mut dyn ServerHost) {
        host.commands().run_command(&format!("kill @e[type=mannequin,tag={TAG}]"));
        for it in [self.pig.take(), self.body.take()].into_iter().flatten() {
            it.discard(host);
        }
        host.commands().run_command(&format!("kill @e[type=pig,tag={TAG}]"));
    }

    fn arrive(&mut self, host: &mut dyn ServerHost) {
        let at = self.place.spot([5.0, 0.0]);
        let body = self.level.spawn_mob(host, "minecraft:mannequin", at, SpawnReason::Command);
        if let Some(body) = body {
            body.add_tag(host, TAG);
            body.set_rotation(host, 90.0, 10.0);
            body.set_head_yaw(host, 90.0);
            let _ = body.set_custom_name(host, Some(Text::literal(NAME)));
            body.set_custom_name_visible(host, true);
            data(host, body, "{hide_description:1b}");
            hold(host, body);
        }
        self.body = body;
        if self.hitter.is_none() {
            self.hitter = host.fake_player(self.level, UUID, NAME);
        }
        if let Some(hitter) = self.hitter {
            hitter.entity().teleport_to(host, [at[0], at[1] - 40.0, at[2]], None);
            hold(host, hitter.entity());
        }
    }

    fn over(&mut self, host: &mut dyn ServerHost) {
        let [mine, theirs] = self.score;
        let score = format!("{mine} : {theirs}");
        let (word, color) = match mine.cmp(&theirs) {
            _ if self.skill.is_none() => ("TIME!", "gold"),
            std::cmp::Ordering::Greater => ("YOU WIN!", "green"),
            std::cmp::Ordering::Equal => ("DRAW", "yellow"),
            std::cmp::Ordering::Less => ("YOU LOSE", "red"),
        };
        title(host, self.me, word, &score, color);
        self.sound(host, "minecraft:entity.firework_rocket.launch", 1.0);
        say(host, self.me, &format!("{score}. You landed {} hits. Your longest shot went {:.0} blocks.", self.hits, self.longest));
        say(host, self.me, "/rink plays again. /rink stop brings you home.");
        if let Some(body) = self.body.take() {
            body.discard(host);
        }
        self.now = Now::Pause { left: 0, over: true };
    }

    fn sound(&self, host: &mut dyn ServerHost, sound: &str, pitch: f32) {
        run(host, self.me, &format!("playsound {sound} master @s ~ ~ ~ 1 {pitch}"));
    }
}

/// The game's angle for a way over the ground.
fn yaw([x, z]: P) -> f32 {
    (-x).atan2(z).to_degrees() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_home_is_remembered() {
        for mode in [GameMode::Survival, GameMode::Creative, GameMode::Adventure, GameMode::Spectator] {
            let place = Place { middle: [-7, HEIGHT, 12], from: [-6.5, 64.0, 12.25], yaw: -90.5, mode };
            assert_eq!(Place::read(&place.write()), Some(place));
        }
        assert_eq!(Place::read("half a no"), None);
    }

    #[test]
    fn the_rink_turns_as_the_game_does() {
        assert_eq!(yaw([0.0, 1.0]).abs(), 0.0);
        assert_eq!(yaw([1.0, 0.0]), -90.0);
        assert_eq!(yaw([-1.0, 0.0]), 90.0);
        let place = Place { middle: [10, HEIGHT, -4], from: [0.0; 3], yaw: 0.0, mode: GameMode::Survival };
        assert_eq!(place.on_rink(place.spot([3.0, -2.0])), [3.0, -2.0]);
    }
}
