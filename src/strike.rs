//! A missile's blast in the world: the blocks it finds there, those it breaks, and what comes down
//! after it. What breaks and what falls is src/warhead.rs's to say. All of it is on the server, and
//! none of it where the world's mob_griefing rule is off: that is how its owner keeps what is built.

use super::warhead::{self, Cell, Dice, P, Site, Stuff};
use mod_api::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::ControlFlow;

/// An explosion to come at the end of the tick, and how strong.
#[derive(Clone, Debug)]
pub struct Boom {
    pub level: LevelRef,
    pub at: P,
    pub power: f32,
    /// A missile's knows what it does. Any other is the game's to reckon.
    pub hit: Option<Hit>,
}

/// What a missile does where it goes off.
#[derive(Clone, Debug, Default)]
pub struct Hit {
    pub at: P,
    /// Who let it go.
    pub by: Option<EntityRef>,
    /// The blocks its blast breaks, and those that have lost their hold then, from the bottom up.
    pub breaks: Vec<Cell>,
    pub falls: Vec<Cell>,
    /// The highest row that is known of.
    top: i32,
}

/// Whether blocks may be broken in this world.
pub fn may(host: &dyn ServerHost, level: LevelRef) -> bool {
    !matches!(level.game_rule(host, "minecraft:mob_griefing"), Ok(Some(GameRuleValue::Bool(false))))
}

/// What stands in the way of a blast at `c`.
fn stuff(host: &mut dyn ServerHost, level: LevelRef, c: Cell, state: BlockState) -> Stuff {
    let mut full = 0.0;
    let _ = level.visit_block_shape(host, state, c, BlockShapeKind::Collision, &mut |[x, y, z, x2, y2, z2]| {
        full += (x2 - x) * (y2 - y) * (z2 - z);
        ControlFlow::Continue(())
    });
    match level.explosion_resistance(host, c, None, c.map(f64::from), 8.0, false, ExplosionInteraction::Mob) {
        // What gives way like leaves and beds carries nothing.
        Some(ExplosionResistance::Resists(r)) => Stuff::of(r, full > 0.03 && r >= 0.25, full <= 0.0 && r >= 100.0),
        Some(ExplosionResistance::NoResistance) => Stuff::Air,
        _ => Stuff::Rock,
    }
}

/// The blocks about `at`.
fn site(host: &mut dyn ServerHost, level: LevelRef, at: Cell) -> Site {
    let mut known: HashMap<BlockState, Stuff> = HashMap::new();
    Site::read(at, |c| match level.block_state(host, c) {
        Some(state) => *known.entry(state).or_insert_with(|| stuff(host, level, c, state)),
        // Over the top of the world there is nothing.
        None if c[1] > at[1] && level.is_loaded(host, [c[0], at[1], c[2]]) => Stuff::Air,
        None => Stuff::Rock,
    })
}

/// What a missile with so much `power` does that goes off at `at`, or strikes a block there on its way
/// `into` it.
pub fn hits(host: &mut dyn ServerHost, level: LevelRef, by: Option<EntityRef>, at: P, into: Option<P>, power: f32) -> Hit {
    let short = |way: P| {
        let long = way.iter().map(|v| v * v).sum::<f64>().sqrt().max(1.0e-6);
        std::array::from_fn(|i| at[i] - way[i] / long * 0.4)
    };
    let nothing = Hit { at: into.map_or(at, short), by, ..Hit::default() };
    let about = [-1.0, 1.0].map(|side| std::array::from_fn::<f64, 3, _>(|i| at[i] + side * 13.0));
    let [[x, y, z], [x2, y2, z2]] = about;
    let near = level.visit_block_collisions(host, [x, y, z, x2, y2, z2], &mut |_| ControlFlow::Break(()));
    if !may(host, level) || !matches!(near, Some(ControlFlow::Break(()))) {
        return nothing;
    }
    let site = site(host, level, warhead::cell(at));
    let (at, mut breaks) = into.map_or_else(|| (at, Vec::new()), |way| warhead::fuse(&site, at, way));
    breaks.extend(warhead::blast(&site, at, power, &mut Dice::new(warhead::cell(at))));
    breaks.sort_unstable();
    breaks.dedup();
    let falls = warhead::falls(&site, &breaks);
    Hit { at, by, breaks, falls, top: site.top() }
}

impl Boom {
    /// It goes off. What comes down after it, if anything does.
    pub fn go_off(self, host: &mut dyn ServerHost) -> Option<Ruin> {
        let Self { level, at, power, hit } = self;
        let Some(hit) = hit else {
            let _ = level.explode(host, None, at, power, false, ExplosionInteraction::Mob, ExplosionSettings::default());
            return None;
        };
        // First those about, while the walls are still there that they stand behind.
        let calculator = ExplosionCalculator { explodes_blocks: false, ..ExplosionCalculator::default() };
        let settings = ExplosionSettings { calculator: Some(calculator), ..ExplosionSettings::default() };
        let by = hit.by.filter(|by| by.level(host) == Some(level));
        let _ = level.explode(host, by, at, power, false, ExplosionInteraction::Mob, settings);
        if hit.breaks.is_empty() {
            return None;
        }
        // Of so many blocks only a few are left whole enough to pick up.
        let broke = level.explosion_destroy_blocks(host, &hit.breaks, None, at, power, false, ExplosionInteraction::Mob);
        if !matches!(broke, Ok(1..)) || hit.falls.is_empty() {
            return None;
        }
        Some(Ruin::new(host, level, warhead::cell(at), hit.falls, hit.top))
    }
}

/// Of the blocks that come down in a tick, so many are seen to fall. The rest are dust: a tower's
/// thousands would be too much for a phone.
const SEEN: usize = 7;
/// How often what is above the last blocks to fall is looked at in turn.
const CLIMBS: u32 = 14;

/// What is left of a building without anything to stand on, as it comes down: from the bottom up, a
/// few rows a tick.
#[derive(Debug)]
pub struct Ruin {
    pub level: LevelRef,
    at: Cell,
    left: VecDeque<Cell>,
    /// Those with something in them, which is not lost.
    full: HashSet<Cell>,
    top: i32,
    /// The cells over the highest row, whose blocks have nothing under them now.
    loose: Vec<Cell>,
    pace: usize,
    wait: u32,
    climbs: u32,
    age: u32,
    dice: Dice,
}

/// The dust of a tick of it: where, and how much, 0 to 1.
pub type Dust = (P, f32);

impl Ruin {
    fn new(host: &dyn ServerHost, level: LevelRef, at: Cell, falls: Vec<Cell>, top: i32) -> Self {
        let mut ruin = Self {
            level,
            at,
            left: VecDeque::new(),
            full: HashSet::new(),
            top,
            loose: Vec::new(),
            pace: 0,
            wait: 3,
            climbs: 0,
            age: 0,
            dice: Dice::new(at),
        };
        ruin.take(host, falls);
        ruin
    }

    fn take(&mut self, host: &dyn ServerHost, falls: Vec<Cell>) {
        let end = |i: usize, most: bool| {
            let all = falls.iter().map(|c| c[i]);
            if most { all.max().unwrap_or(0) + 1 } else { all.min().unwrap_or(0) }
        };
        let [low, high] = [false, true].map(|most| std::array::from_fn(|i| end(i, most)));
        self.full = self.level.block_entities(host, low, high).unwrap_or_default().into_iter().map(|e| e.pos).collect();
        self.pace = (falls.len() / 18).clamp(18, 110);
        self.left = falls.into();
    }

    /// A tick of it. The dust that rises, and whether that was all.
    pub fn tick(&mut self, host: &mut dyn ServerHost) -> (Option<Dust>, bool) {
        self.age += 1;
        if self.wait > 0 {
            self.wait -= 1;
            return (None, false);
        }
        if self.left.is_empty() {
            // On up, to what stood on that.
            let loose = std::mem::take(&mut self.loose);
            if loose.is_empty() || self.climbs >= CLIMBS || !may(host, self.level) {
                return (None, true);
            }
            self.climbs += 1;
            let site = site(host, self.level, [self.at[0], loose[0][1] + warhead::DEEP, self.at[2]]);
            self.top = site.top();
            self.take(host, warhead::follows(&site, &loose));
            return (None, self.left.is_empty());
        }
        let batch: Vec<Cell> = self.left.drain(..self.pace.min(self.left.len())).collect();
        let each = batch.len().div_ceil(SEEN);
        let mut middle = [0.0; 3];
        for (n, c) in batch.iter().enumerate() {
            (0..3).for_each(|i| middle[i] += (f64::from(c[i]) + 0.5) / batch.len() as f64);
            if c[1] == self.top {
                self.loose.push([c[0], c[1] + 1, c[2]]);
            }
            self.drop(host, *c, n % each == 0);
        }
        ((self.age % 3 == 0 || batch.len() < self.pace).then_some((middle, (batch.len() as f32 / 40.0).clamp(0.25, 1.0))), false)
    }

    /// One block of it comes down, `seen` to fall or as dust.
    fn drop(&mut self, host: &mut dyn ServerHost, c: Cell, seen: bool) {
        let level = self.level;
        let Some(state) = level.block_state(host, c) else { return };
        let mut full = 0.0;
        let _ = level.visit_block_shape(host, state, c, BlockShapeKind::Collision, &mut |[x, y, z, x2, y2, z2]| {
            full += (x2 - x) * (y2 - y) * (z2 - z);
            ControlFlow::Continue(())
        });
        // Gone since, or something else is there now.
        if full <= 0.03 {
            return;
        }
        if self.full.contains(&c) {
            let _ = level.destroy_block(host, c, true, None, None, false);
            return;
        }
        if seen {
            let _ = level.block_break_effect(host, c, state);
        }
        if !level.remove_block(host, c, false) || !seen || full < 0.45 {
            return;
        }
        let mut falling = Falling::default();
        (falling.drop_item, falling.hurts) = (false, true);
        let mut way = || (self.dice.roll() - 0.5) * 0.16;
        let go = [way(), -0.04, way()];
        let _ = level.spawn_falling_block(host, state, [f64::from(c[0]) + 0.5, f64::from(c[1]), f64::from(c[2]) + 0.5], go, falling);
    }
}
