//! The opponent's head. It gets what a player sees, a moment late, and answers with what a player has:
//! a way to walk, a way to look, sprint and hit. It has the reach, the speed and the hits of anyone.
//!
//! Places are the rink's: it defends +x (red) and shoots at -x (black).
use crate::rink::{GLASS, GOAL, MOUTH, WALL};

pub type P = [f64; 2];

pub fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
pub fn add(a: P, b: P, k: f64) -> P {
    [a[0] + b[0] * k, a[1] + b[1] * k]
}
pub fn len(a: P) -> f64 {
    a[0].hypot(a[1])
}
fn unit(a: P) -> P {
    let l = len(a);
    if l < 1e-6 { [-1.0, 0.0] } else { [a[0] / l, a[1] / l] }
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Easy,
    Normal,
    Hard,
}

impl Level {
    /// How many ticks late it sees.
    pub fn late(self) -> usize {
        match self {
            Level::Easy => 8,
            Level::Normal => 5,
            Level::Hard => 3,
        }
    }
    /// The ticks between two hits. Ten is as fast as hits count.
    fn rest(self) -> u32 {
        match self {
            Level::Easy => 26,
            Level::Normal => 16,
            Level::Hard => 11,
        }
    }
    /// How far off its aim can be, in degrees.
    fn wobble(self) -> f64 {
        match self {
            Level::Easy => 16.0,
            Level::Normal => 7.0,
            Level::Hard => 2.5,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    pub at: P,
    pub speed: P,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Pig,
    Player,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keys {
    /// Where to walk: no longer than one.
    pub walk: P,
    /// Where to look, and so to hit.
    pub look: P,
    pub sprint: bool,
    pub hit: Option<Target>,
}

#[derive(Debug)]
pub struct Brain {
    pub level: Level,
    /// Ticks since its last hit.
    rested: u32,
    /// Ticks since it last checked the player.
    calm: u32,
    /// It lets go of forward: its own W-tap.
    tap: u32,
    /// How long the pig has lain by the player, and nothing came of it.
    waited: u32,
    /// Where the player's shots cross its line, as it remembers them.
    habit: f64,
    /// The side it goes around the pig.
    side: f64,
    seed: u64,
}

/// Reach is three blocks from the eye to the body's side: this is to its middle, and level.
const REACH: f64 = 2.9;

impl Brain {
    pub fn new(level: Level, seed: u64) -> Self {
        Self { level, rested: 99, calm: 99, tap: 0, waited: 0, habit: 0.0, side: 1.0, seed: seed | 1 }
    }

    /// From -1 to 1.
    fn chance(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % 20_001) as f64 / 10_000.0 - 1.0
    }

    /// The player hit the pig, and it flies like this: next time it stands more to that side.
    pub fn saw_a_shot(&mut self, pig: Body) {
        if pig.speed[0] > 0.1 {
            let z = (pig.at[1] + pig.speed[1] / pig.speed[0] * (GOAL - pig.at[0])).clamp(-MOUTH, MOUTH);
            self.habit = self.habit * 0.7 + z * 0.3;
        }
    }

    /// The place on the player's line that is hardest for them to cover.
    fn aim(&self, pig: P, player: P) -> P {
        let mut best = ([-GOAL - 1.0, 0.0], f64::MIN);
        for i in -3..=3 {
            let goal = [-GOAL - 1.0, f64::from(i) * 0.65];
            let way = sub(goal, pig);
            let on = (dot(sub(player, pig), way) / dot(way, way)).clamp(0.0, 1.0);
            let room = len(sub(player, add(pig, way, on)));
            // Far from the player's body, then short, then away from the walls.
            let worth = room.min(6.0) - 0.12 * len(way) - 0.04 * goal[1].abs();
            if worth > best.1 {
                best = (goal, worth);
            }
        }
        best.0
    }

    pub fn think(&mut self, me: Body, pig: Body, player: Body) -> Keys {
        self.rested += 1;
        self.calm += 1;
        self.tap = self.tap.saturating_sub(1);
        let gap = len(sub(pig.at, me.at));
        let theirs = len(sub(pig.at, player.at));
        // The pig slides on while it walks there.
        let lead = (gap * 2.5).min(14.0);
        let mut soon = add(pig.at, pig.speed, lead * 0.6);
        soon = [soon[0].clamp(-GOAL, GOAL), soon[1].clamp(-GLASS[1], GLASS[1])];
        let way = unit(sub(self.aim(soon, player.at), soon));
        // The place from which a hit sends the pig that way.
        let behind = add(soon, way, -1.9);
        let behind = [behind[0].clamp(-WALL[0], WALL[0]), behind[1].clamp(-WALL[1], WALL[1])];

        let coming = pig.speed[0] > 0.12;
        // The player has the pig, not just stands nearer to it.
        let losing = theirs < 3.2 && theirs + 1.0 < gap && me.at[0] > pig.at[0] - 1.0;
        self.waited = if losing && len(pig.speed) < 0.15 { self.waited + 1 } else { self.waited.saturating_sub(1) };
        // It waits for a mistake, but not forever.
        let guard = losing && pig.at[0] < 15.0 && self.waited % 90 < 25;
        let mut to = behind;
        if guard || (coming && gap > 4.0) {
            // It waits between the pig and its own line, where the shot will come.
            let x = (pig.at[0] + 7.0).clamp(12.0, 22.0);
            // On the line from the pig to its goal, and a little to where the shots go.
            let straight = pig.at[1] * ((GOAL - x) / (GOAL - pig.at[0]).max(1.0)).clamp(0.0, 1.0) + self.habit * 0.4;
            let z = if coming { pig.at[1] + pig.speed[1] / pig.speed[0] * (x - pig.at[0]) } else { straight };
            // One that misses the goal is no reason to leave it.
            let wide = MOUTH + 2.5 + (GOAL - x) * 0.4;
            to = [x, z.clamp(-wide, wide)];
        } else if me.at[0] < pig.at[0] + 0.8 && gap < 3.5 {
            // On the wrong side of it: around, not through, or it would push it home.
            let past = sub(me.at, pig.at)[1];
            if past.abs() > 0.4 {
                self.side = past.signum();
            }
            if pig.at[1].abs() > GLASS[1] - 2.0 {
                self.side = -pig.at[1].signum();
            }
            to = [pig.at[0] + 2.2, pig.at[1] + self.side * 2.3];
        }

        // On ice one must brake: it steers by where it slides to.
        let push = sub(sub(to, me.at), [me.speed[0] * 6.0, me.speed[1] * 6.0]);
        let far = len(push);
        let mut walk = if far < 0.3 { [0.0, 0.0] } else { unit(push) };
        if self.tap > 0 {
            walk = [0.0, 0.0];
        }
        let near = gap < 4.5;
        let mut look = if near { unit(sub(pig.at, me.at)) } else { unit(push) };
        let mut hit = None;

        if gap < REACH && self.rested >= self.level.rest() {
            let line = unit(sub(pig.at, me.at));
            // Straight at the goal, or in need anywhere but home.
            let danger = pig.at[0] > 13.0 || theirs < REACH;
            let good = dot(line, way) > 0.86;
            // Beside its own goal a hit to the middle is an own goal, and so is one back at it.
            let safe = if pig.at[0] > GOAL - 2.5 { line[0] < -0.35 || line[1] * pig.at[1] > 0.0 } else { line[0] < 0.1 };
            let stuck = self.rested > 50;
            if (good || danger || stuck) && safe || (good && pig.at[0] < 0.0) {
                hit = Some(Target::Pig);
                let to = if good { way } else { line };
                let off = (self.chance() * self.level.wobble()).to_radians();
                look = [to[0] * off.cos() - to[1] * off.sin(), to[0] * off.sin() + to[1] * off.cos()];
            }
        }
        let them = sub(player.at, me.at);
        if hit.is_none()
            && len(them) < REACH
            && theirs < 3.5
            && theirs < gap
            && self.rested >= self.level.rest()
            && self.calm > 30
        {
            hit = Some(Target::Player);
            look = unit(them);
            self.calm = 0;
        }
        // Alone and far out it dribbles: a soft hit keeps the pig close.
        let dribble = hit == Some(Target::Pig) && theirs > 9.0 && pig.at[0] > -8.0 && pig.at[0] < 10.0;
        let sprint = self.tap == 0 && !dribble && dot(unit(walk), look) > 0.6 && len(walk) > 0.5;
        // The easy one runs only to hit.
        let sprint = sprint && (self.level != Level::Easy || gap < 5.0);
        if hit.is_some() {
            self.rested = 0;
            self.tap = 2;
        }
        Keys { walk, look, sprint: sprint || (hit.is_some() && !dribble && len(me.speed) > 0.1), hit }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rink of numbers: bodies slide as on the game's ice, hits push as the game's do.
    fn play(level: Level, ticks: usize, mut them: impl FnMut(usize, Body, Body) -> Option<P>) -> [u32; 2] {
        let mut goals = [0, 0];
        let mut brain = Brain::new(level, 7);
        let start = || {
            (
                Body { at: [4.0, 0.0], speed: [0.0; 2] },
                Body::default(),
                Body { at: [-4.0, 0.0], speed: [0.0; 2] },
            )
        };
        let (mut me, mut pig, mut player) = start();
        let mut seen = std::collections::VecDeque::from(vec![(pig, player); level.late()]);
        for t in 0..ticks {
            seen.push_back((pig, player));
            let (p, q) = seen.pop_front().unwrap();
            let keys = brain.think(me, p, q);
            assert!(len(keys.walk) < 1.001 && (len(keys.look) - 1.0).abs() < 1e-6, "{keys:?}");
            if keys.hit == Some(Target::Pig) {
                assert!(len(sub(pig.at, me.at)) < 6.0);
                let from = unit(sub(pig.at, me.at));
                pig.speed = add([pig.speed[0] / 2.0, pig.speed[1] / 2.0], from, 0.4);
                if keys.sprint {
                    pig.speed = add([pig.speed[0] / 2.0, pig.speed[1] / 2.0], keys.look, 0.5);
                }
            }
            me.speed = add(me.speed, keys.walk, if keys.sprint { 0.029 } else { 0.0225 });
            if let Some(push) = them(t, player, pig) {
                player.speed = add(player.speed, push, 0.029);
            }
            // The glass stops the pig, but for the goals. It does not stop the players.
            let mouth = pig.at[1].abs() < MOUTH;
            let glass = if mouth { [27.5, if pig.at[0].abs() > GLASS[0] { MOUTH } else { GLASS[1] }] } else { GLASS };
            for (b, walls) in [(&mut me, WALL), (&mut pig, glass), (&mut player, WALL)] {
                b.at = add(b.at, b.speed, 1.0);
                b.speed = [b.speed[0] * 0.892, b.speed[1] * 0.892];
                for (i, wall) in walls.into_iter().enumerate() {
                    if b.at[i].abs() > wall {
                        b.at[i] = b.at[i].clamp(-wall, wall);
                        b.speed[i] = 0.0;
                    }
                }
            }
            if crate::rink::goal(pig.at) {
                goals[usize::from(pig.at[0] > 0.0)] += 1;
                (me, pig, player) = start();
                seen = std::collections::VecDeque::from(vec![(pig, player); level.late()]);
            }
        }
        goals
    }

    #[test]
    fn it_scores_against_nobody_and_never_on_itself() {
        for level in [Level::Easy, Level::Normal, Level::Hard] {
            let [scored, own] = play(level, 4800, |_, _, _| None);
            println!("{level:?}: {scored} goals, {own} own goals in a match");
            assert!(scored >= 6, "{level:?} scored {scored}");
            assert_eq!(own, 0, "{level:?}");
        }
    }

    #[test]
    fn a_better_level_scores_more() {
        let keeper = |_: usize, me: Body, pig: Body| Some(unit(sub([pig.at[0] - 3.0, pig.at[1]], add(me.at, me.speed, 6.0))));
        let of = |level| play(level, 24_000, keeper)[0];
        let (easy, hard) = (of(Level::Easy), of(Level::Hard));
        println!("easy {easy}, normal {}, hard {hard}", of(Level::Normal));
        assert!(hard > easy);
    }

    #[test]
    fn it_steps_into_the_way_of_a_shot() {
        let mut brain = Brain::new(Level::Hard, 3);
        let me = Body { at: [16.0, 0.0], speed: [0.0; 2] };
        let shot = Body { at: [2.0, 0.0], speed: [0.5, 0.2] };
        let keys = brain.think(me, shot, Body { at: [0.0, 0.0], speed: [0.0; 2] });
        assert!(keys.walk[1] > 0.5, "{keys:?}");
    }
}
