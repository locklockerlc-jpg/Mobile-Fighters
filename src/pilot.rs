//! The pilot's own jet, as their own phone flies it at every frame: the hands, the engine, the way
//! it goes and what it meets there. Nothing in it waits for a tick or a server. No game types.

use super::{
    aim::Aim,
    feel::{Feel, part},
    hitbox::AXIS,
    radar,
    rules::{self, Controls, Flight},
    turn::Turn,
};

pub type P = [f64; 3];

/// The land as the jet finds it.
pub trait Land {
    /// The solid boxes that touch the one from `min` to `max`, but no leaves: those give way.
    fn solids(&self, min: P, max: P) -> Vec<[P; 2]>;
    /// Where something solid other than leaves bars the way, and whether from above.
    fn bars(&self, from: P, to: P) -> Option<(P, bool)>;
    /// How high the land is there. None while it has not come.
    fn height(&self, x: f64, z: f64) -> Option<f64>;
    /// About how high it is where it has not come, as it is seen from afar.
    fn guess(&self, _x: f64, _z: f64) -> Option<f64> {
        None
    }
    fn water(&self, at: P) -> bool;
    /// Whether there is an open sky so high up in this world.
    fn sky(&self, high: f64) -> bool;
}

/// What the pilot does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    /// How far the finger has gone, in degrees: right and down.
    pub drag: [f32; 2],
    /// The stick: left (positive) and right, forward and back.
    pub side: f32,
    pub push: f32,
    pub mode: u8,
    /// The finger pulls and rolls the jet itself, rather than the look it goes after.
    pub stunt: bool,
}

/// The land ahead as the server foretells it, where it has not come yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub from: [f64; 2],
    /// A level unit vector, and how far apart the heights along it are.
    pub way: [f64; 2],
    pub apart: f64,
    pub heights: Vec<Option<f64>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pilot {
    /// The jet's ground point.
    pub at: P,
    pub flight: Flight,
    pub aim: Aim,
    /// How it points, and what the finger still asks of it in the stunt scheme.
    pub turn: Turn,
    pub feel: Feel,
    pub grounded: bool,
    /// How it last went, in blocks a tick.
    pub go: P,
    /// How far under its place it is still drawn, after the wheels climbed a block.
    pub settle: f64,
    guide: radar::Guide,
    /// Degrees the nose is off the way the pilot has it, for a climb it is given.
    pub lean: f32,
    pub guided: bool,
    /// Ticks in the air, and how far the pilot has steered up and down in it, in degrees.
    pub aloft: f32,
    steered: f32,
    /// The hardest blow since the server was last told, whether a wing caught on something, and
    /// whether it came down in water.
    pub blow: f64,
    pub scraped: bool,
    pub splashed: bool,
    spared: f32,
    /// Broken, and for how long: it holds still for the server's word.
    pub lost: Option<f32>,
    /// Over land that has not come.
    blind: bool,
    /// How high it is above the land.
    pub above: f64,
    pub wet: bool,
}

/// Half of the box that meets the land across, and how tall it is.
const HALF: f64 = 1.3;
const TALL: f64 = 2.4;
/// What the wheels climb, and what they do at flying speed.
const STEP: f64 = 1.05;
const LEAP: f64 = 2.05;
/// Ticks it waits for the server to see a crash.
const WAITS: f32 = 30.0;
/// Ticks for the view to make up for a climbed block.
const SETTLES: f32 = 1.6;
/// Ticks in which the look comes up after the jet when that is held out of a dive.
const LEVELS_OUT: f32 = 9.0;
/// Ticks after lift-off in which the look is brought up by itself.
const CLIMBS_OUT: f32 = 26.0;
/// Over the hills: from here on a jet nobody steers flies level after take-off.
const LEVELS: f64 = 205.0;
/// Degrees of steering up and down after which the climb is the pilot's own.
const STEERED: f32 = 2.0;
/// How much of its speed a held roll goes aside with.
const SLIDES: f64 = 0.34;

impl Pilot {
    /// Takes over a jet: where it is, how it points and what its engine does.
    pub fn new(at: P, flight: Flight, grounded: bool) -> Self {
        let turn = Turn::new(flight.yaw, flight.pitch, flight.roll);
        let aim = Aim::from(turn, flight.yaw);
        let aloft = if grounded { 0.0 } else { CLIMBS_OUT };
        Self { at, flight, aim, turn, grounded, aloft, steered: if grounded { 0.0 } else { STEERED }, ..Self::default() }
    }

    /// Where it is drawn.
    pub fn shown(&self) -> P {
        [self.at[0], self.at[1] - self.settle, self.at[2]]
    }

    /// How it is drawn: with the nose up or down a climb it is given.
    pub fn drawn(&self) -> Turn {
        if self.lean.abs() < 0.05 {
            return self.turn;
        }
        let [yaw, pitch, roll] = self.turn.angles(self.flight.yaw);
        Turn::new(yaw, (pitch + self.lean).clamp(-90.0, 90.0), roll)
    }

    pub fn speed(&self) -> f64 {
        self.flight.speed
    }

    /// Its wheels are out.
    pub fn gear(&self) -> bool {
        self.grounded || self.flight.speed < rules::tuning(self.flight.craft, self.flight.mode).takeoff
    }

    /// Flies for `ticks`.
    pub fn fly(&mut self, land: &dyn Land, told: Option<&Told>, mut hands: Hands, ticks: f32) {
        if let Some(waited) = &mut self.lost {
            *waited += ticks;
            if *waited < WAITS {
                return;
            }
            // The server saw no crash: on with it, slowly.
            (self.lost, self.flight.speed) = (None, 0.0);
        }
        // The finger counts even when no time has gone.
        let steps = (ticks * 2.0).ceil().clamp(1.0, 40.0);
        for _ in 0..steps as u32 {
            self.piece(land, told, hands, ticks / steps);
            hands.drag = [0.0; 2];
        }
    }

    fn piece(&mut self, land: &dyn Land, told: Option<&Told>, hands: Hands, dt: f32) {
        let t = &self.flight.tuned(hands.mode);
        self.come_up(land);
        self.above = land.height(self.at[0], self.at[2]).map_or(f64::INFINITY, |h| self.at[1] - h);
        let speed = self.flight.speed;
        // The hands.
        let was = self.drawn();
        let (mut held, mut toward) = (None, None);
        if hands.stunt {
            if self.grounded {
                self.feel = Feel::default();
            } else {
                self.feel.finger(hands.drag, t, speed);
                self.turn = self.feel.steer(self.turn, t, speed, hands.side, dt).0;
                held = Some(self.turn);
            }
        } else {
            self.aim.finger(hands.drag);
            self.steered = if self.grounded { 0.0 } else { self.steered + hands.drag[1].abs() };
            self.climb_out(land, dt);
            if self.grounded {
                let [yaw, pitch, _] = self.aim.look.angles(self.flight.yaw);
                toward = Some(yaw);
                self.flight.feel.asked[0] = if pitch < -3.0 { pitch.max(-25.0) } else { 0.0 };
            } else {
                self.turn = self.aim.steer(t, speed, hands.side, dt).0;
                held = Some(self.turn);
            }
        }
        if speed < t.stall && let Some(turn) = &mut held {
            let [yaw, pitch, roll] = turn.angles(self.flight.yaw);
            let by = 2.6 * dt * (1.0 - speed / t.stall) as f32;
            let down = Turn::new(yaw, rules::sag(pitch, by), roll);
            self.aim.droop(by);
            (*turn, self.turn) = (down, down);
        }
        if dt <= 0.0 {
            return;
        }

        // The engine and the way it goes.
        let under = land.height(self.at[0], self.at[2]);
        let covered = under.is_some_and(|h| self.at[1] + 0.5 < h);
        let controls = Controls {
            throttle: hands.push,
            side: hands.side,
            mode: hands.mode,
            high: self.at[1] >= rules::CEILING,
            open: land.sky(self.at[1]) && (!covered || speed > rules::LOW_SPEED),
            drag: if hands.stunt { hands.drag } else { [0.0; 2] },
            held: held.map(|h| h.angles(self.flight.yaw)),
            toward,
        };
        let mut v = self.flight.fly(controls, self.grounded, dt);
        if self.grounded {
            self.turn = Turn::new(self.flight.yaw, self.flight.pitch, self.flight.roll);
            self.aim.rests(self.turn);
        }
        if !hands.stunt && !self.grounded {
            // A roll held on goes aside.
            let right = self.aim.look.apply([-1.0, 0.0, 0.0]);
            let by = f64::from(self.aim.spinning(t)) * (self.flight.speed * SLIDES).min(1.3);
            (0..3).for_each(|i| v[i] += right[i] * by);
        }
        self.clear(land, told, &mut v, dt);
        if !self.grounded && !covered && let Some(h) = under {
            soften(&mut v, self.at[1] - h, self.flight.throttle, self.flight.pitch);
        }
        self.go_on(land, v, dt);
        self.wings(land, was, dt);
        self.water(land, v, dt);

        self.settle *= f64::from(1.0 - part(dt, SETTLES));
        self.spared = (self.spared - dt).max(0.0);
        self.aloft = if self.grounded { 0.0 } else { self.aloft + dt };
    }

    /// Leaving the runway the look is brought up with the nose, if the pilot leaves it level, so
    /// that the jet climbs away. Clear of the hills it is brought level again: low, where the speed
    /// is felt, and not up and up until the pilot sees to it.
    fn climb_out(&mut self, land: &dyn Land, dt: f32) {
        let pitch = self.aim.look.angles(0.0)[1];
        if self.aloft >= CLIMBS_OUT {
            let above = land.height(self.at[0], self.at[2]).map_or(f64::INFINITY, |h| self.at[1] - h);
            if self.steered < STEERED && self.at[1] > LEVELS && above > 60.0 {
                self.aim.look = self.aim.look.pull(-(pitch + 0.1) * part(dt, 14.0), 0.0);
            }
            return;
        }
        let fast = self.flight.speed >= rules::tuning(self.flight.craft, self.flight.mode).takeoff * rules::ROTATES;
        if fast && self.flight.throttle >= 0.55 && pitch > -rules::LIFTS && pitch < 14.0 {
            self.aim.look = self.aim.look.pull(-1.2 * dt, 0.0);
        }
    }

    /// What there is to clear ahead: of what has come, if `all`, and of what is foretold beyond.
    fn needs(&self, land: &dyn Land, told: Option<&Told>, all: bool) -> Vec<(f64, f64)> {
        let f = rules::forward(self.flight.yaw, 0.0);
        let (ahead, aside) = ([f[0], f[2]], [-f[2], f[0]]);
        let mut needs = Vec::new();
        if all {
            for along in 0..48 {
                let d = f64::from(along) * 4.0;
                for side in [-5.0, 0.0, 5.0] {
                    let at = [self.at[0] + ahead[0] * d + aside[0] * side, self.at[2] + ahead[1] * d + aside[1] * side];
                    needs.extend(land.height(at[0], at[1]).map(|h| (d, h + radar::CLEAR_SEEN)));
                }
            }
        }
        for along in 0..24 {
            let d = f64::from(along) * 16.0;
            let at = [self.at[0] + ahead[0] * d, self.at[2] + ahead[1] * d];
            if let Some(h) = land.guess(at[0], at[1]).filter(|_| land.height(at[0], at[1]).is_none()) {
                needs.push((d, if all { h + radar::CLEAR_TOLD } else { h }));
            }
        }
        let Some(told) = told else { return needs };
        for (i, h) in told.heights.iter().enumerate() {
            let Some(h) = h else { continue };
            let d = i as f64 * told.apart;
            let at = [told.from[0] + told.way[0] * d, told.from[1] + told.way[1] * d];
            let to = [at[0] - self.at[0], at[1] - self.at[2]];
            let along = to[0] * ahead[0] + to[1] * ahead[1];
            // Turned away from there since.
            if along < -told.apart || (to[0] * aside[0] + to[1] * aside[1]).abs() > 24.0 + along.abs() * 0.12 {
                continue;
            }
            if land.height(at[0], at[1]).is_none() {
                needs.push((along.max(0.0), if all { h + radar::CLEAR_TOLD } else { *h }));
            }
        }
        needs
    }

    /// Lifts the way over land that has not come yet, and over all of it with the radar on.
    fn clear(&mut self, land: &dyn Land, told: Option<&Told>, v: &mut P, dt: f32) {
        let (radar, fast) = (rules::tuning(self.flight.craft, self.flight.mode).radar, self.flight.speed > rules::LOW_SPEED);
        self.guided = false;
        let along = v[0].hypot(v[2]);
        let (asked, speed, ahead) = (v[1], self.flight.speed, rules::forward(self.flight.yaw, 0.0));
        // Held out of a dive, it goes forward with what the dive had.
        let level = |climb: f64| if asked < 0.0 && climb > asked { (speed.powi(2) - climb.powi(2)).max(0.0).sqrt().max(along) } else { along };
        let mut on = along;
        if self.grounded || self.at[1] >= rules::CEILING + 60.0 {
            self.guide = radar::Guide::default();
        } else if fast && radar {
            let needs = self.needs(land, told, true);
            let climb = self.guide.climb(self.at[1], self.flight.speed, asked, needs.into_iter(), dt);
            self.guided = (climb - asked).abs() > 0.5;
            (v[1], on) = (climb, level(climb));
        } else {
            self.guide = radar::Guide::default();
            let needs = self.needs(land, told, false);
            let climb = radar::lift(self.at[1], along, asked, needs.iter().copied());
            // The faster it goes on, the sooner the land ahead of it comes.
            v[1] = radar::lift(self.at[1], level(climb), climb, needs.into_iter());
            self.guided = v[1] > asked + 0.3;
            on = level(v[1]);
        }
        if on > along {
            (v[0], v[2]) = (ahead[0] * on, ahead[2] * on);
        }
        let off = if self.guided {
            let path = -(v[1].atan2(on.max(1.0)).to_degrees()) as f32;
            // Out of a dive the look comes up with the jet, not to stare at the ground from then on.
            let look = self.aim.look.angles(self.flight.yaw)[1];
            if look > path.max(2.0) {
                self.aim.look = self.aim.look.pull((path.max(2.0) - look) * part(dt, LEVELS_OUT), 0.0);
            }
            (path - self.flight.pitch).clamp(-60.0, 60.0)
        } else {
            0.0
        };
        self.lean += (off - self.lean) * part(dt, 3.5);
    }

    /// Goes on by `v` a tick for `dt`, round what is in the way or up over it, and takes the blow.
    fn go_on(&mut self, land: &dyn Land, v: P, dt: f32) {
        let far = v.map(|v| v * f64::from(dt));
        let long = far.iter().fold(0.0f64, |a, b| a.max(b.abs()));
        let steps = (long / 0.8).ceil().clamp(1.0, 64.0);
        let mut by = far.map(|v| v / steps);
        let step = if self.flight.speed > rules::CRASH_SPEED { LEAP } else { STEP };
        let (mut hit, mut down, was) = ([false; 3], false, self.grounded);
        for _ in 0..steps as u32 {
            let min = [0, 1, 2].map(|i| self.at[i] + by[i].min(0.0) - if i == 1 { 0.1 } else { HALF + 0.01 });
            let max = [0, 1, 2].map(|i| self.at[i] + by[i].max(0.0) + if i == 1 { TALL + step } else { HALF + 0.01 });
            let solids = land.solids(min, max);
            // Down or up, then the way it goes most, then the other.
            let got = clip(&solids, self.at, 1, by[1]);
            if (got - by[1]).abs() > 1.0e-6 {
                down |= by[1] < 0.0;
                (hit[1], by[1]) = (true, 0.0);
            }
            self.at[1] += got;
            let across = if by[0].abs() > by[2].abs() { [0, 2] } else { [2, 0] };
            for i in across {
                let got = clip(&solids, self.at, i, by[i]);
                if (got - by[i]).abs() < 1.0e-6 {
                    self.at[i] += got;
                    continue;
                }
                // Few runways are flat: up over it, if it is low enough.
                let mut to = self.at;
                to[i] += by[i];
                let top = solids.iter().filter(|s| touches(s, to)).map(|s| s[1][1]).fold(f64::MIN, f64::max);
                let up = top - self.at[1];
                let room = up <= step && (clip(&solids, self.at, 1, up) - up).abs() < 1.0e-6;
                let raised = [self.at[0], self.at[1] + up, self.at[2]];
                if room && (clip(&solids, raised, i, by[i]) - by[i]).abs() < 1.0e-6 {
                    self.at = raised;
                    self.at[i] += by[i];
                    self.settle = (self.settle + up).min(LEAP.max(self.settle));
                    by[1] = by[1].max(0.0);
                } else {
                    self.at[i] += got;
                    (hit[i], by[i]) = (true, 0.0);
                }
            }
        }
        // Over the edge of a block the wheels go down with the ground.
        if was && !down && v[1] <= 0.0 && self.flight.speed < rules::tuning(self.flight.craft, self.flight.mode).takeoff {
            let min = [self.at[0] - HALF, self.at[1] - STEP, self.at[2] - HALF];
            let solids = land.solids(min, [self.at[0] + HALF, self.at[1], self.at[2] + HALF]);
            let got = clip(&solids, self.at, 1, -STEP);
            if got > -STEP + 1.0e-6 {
                self.at[1] += got;
                self.settle += got;
                down = true;
            }
        }
        if was && !down {
            // Off the ground, what is left of the pull goes on.
            self.feel.asked = [(self.flight.feel.asked[0] - self.flight.pitch).min(0.0), 0.0];
        }
        self.grounded = down;

        let wall = (if hit[0] { v[0] } else { 0.0 }).hypot(if hit[2] { v[2] } else { 0.0 });
        let floor = match (hit[1], v[1] < 0.0) {
            (true, true) if !was => -v[1] - rules::SAFE_SINK,
            (true, false) => v[1] * 0.4,
            _ => 0.0,
        };
        self.struck(wall.max(floor));
        // One that is lost is told of as it came in.
        self.go = std::array::from_fn(|i| if hit[i] && self.lost.is_none() { 0.0 } else { v[i] });
        if hit[1] && !down {
            // Under a roof.
            self.flight.way[1] = self.flight.way[1].min(0.0);
        }
        let kept = self.go[0].hypot(self.go[2]);
        if hit[0] || hit[2] {
            self.flight.speed = kept.min(self.flight.speed);
        }
    }

    fn struck(&mut self, blow: f64) {
        self.blow = self.blow.max(blow);
        if rules::harm(blow) >= 100.0 {
            self.lost = Some(0.0);
        }
    }

    /// A wing, the nose or the tail that catches on something is torn free, at a price. Ground
    /// under it is the wheels' matter.
    fn wings(&mut self, land: &dyn Land, was: Turn, dt: f32) {
        if self.flight.speed < rules::CRASH_SPEED || self.spared > 0.0 || self.lost.is_some() {
            return;
        }
        let now = self.drawn();
        let before = std::array::from_fn(|i| self.at[i] - self.go[i] * f64::from(dt));
        let point = |at: P, turn: Turn, p: P| {
            let q = turn.apply([p[0], p[1] - AXIS, p[2]]);
            [at[0] + q[0], at[1] + AXIS + q[1], at[2] + q[2]]
        };
        let level = now.up()[1] > 0.7;
        let caught = self.flight.craft.frame().probes.iter().any(|p| {
            let hit = land.bars(point(before, was, *p), point(self.at, now, *p));
            hit.is_some_and(|(at, above)| !above && !(level && at[1] < self.at[1] + STEP))
        });
        if caught {
            self.flight.speed *= 0.85;
            (self.scraped, self.spared) = (true, 15.0);
        }
    }

    /// Water stops a jet too: a dive breaks it, one that skims in is dragged to a halt, and it
    /// floats. With the engine at full it gets up and away again.
    fn water(&mut self, land: &dyn Land, v: P, dt: f32) {
        let [x, y, z] = self.at;
        let deep = |up: f64| land.water([x, y + up, z]);
        let wet = self.flight.speed < rules::LOW_SPEED && deep(0.35);
        if wet && !self.wet && !self.grounded {
            self.splashed = true;
            self.struck(rules::splash(v));
        }
        self.wet = wet;
        if !wet {
            return;
        }
        let pushes = self.flight.throttle > 0.5;
        if !pushes || self.flight.speed > rules::tuning(self.flight.craft, self.flight.mode).takeoff * 1.4 {
            self.flight.speed *= 0.93f64.powf(f64::from(dt));
        }
        self.flight.fall = 0.0;
        // Up to the surface, and it rides there as on wheels.
        let up = if deep(0.8) { 0.22 } else { 0.08 };
        let (min, max) = ([self.at[0] - HALF, self.at[1], self.at[2] - HALF], [self.at[0] + HALF, self.at[1] + TALL + 0.3, self.at[2] + HALF]);
        self.at[1] += clip(&land.solids(min, max), self.at, 1, up * f64::from(dt));
        if self.go[1] <= 0.0 {
            self.grounded = true;
        }
    }

    /// Land that comes while the jet is where it will be puts it out on top.
    fn come_up(&mut self, land: &dyn Land) {
        let here = land.height(self.at[0], self.at[2]);
        if std::mem::replace(&mut self.blind, here.is_none())
            && let Some(h) = here
            && self.at[1] < h + 1.0
        {
            let up = h + 4.0 - self.at[1];
            self.at[1] += up;
            self.settle = (self.settle + up).min(12.0);
        }
    }
}

/// Low down and coming in gently, the last of the way down is gentler still: a landing, not a blow.
fn soften(v: &mut P, above: f64, throttle: f64, pitch: f32) {
    if v[1] >= 0.0 || above < 0.0 {
        return;
    }
    if throttle < 0.5 && above < 18.0 && pitch < 38.0 {
        v[1] = v[1].max(-(0.16 + above * 0.055));
    } else if above < 6.0 && pitch < 24.0 {
        v[1] = v[1].max(-(0.24 + above * 0.13));
    }
}

/// Whether the jet's box at `at` and a solid one share room.
fn touches(s: &[P; 2], at: P) -> bool {
    let e = 1.0e-6;
    s[1][0] > at[0] - HALF + e
        && s[0][0] < at[0] + HALF - e
        && s[1][2] > at[2] - HALF + e
        && s[0][2] < at[2] + HALF - e
        && s[1][1] > at[1] + e
        && s[0][1] < at[1] + TALL - e
}

/// How far the jet's box gets along one axis. What it is already in does not hold it.
fn clip(solids: &[[P; 2]], at: P, axis: usize, mut by: f64) -> f64 {
    let min = [at[0] - HALF, at[1], at[2] - HALF];
    let max = [at[0] + HALF, at[1] + TALL, at[2] + HALF];
    let e = 1.0e-6;
    for s in solids {
        if (0..3).any(|i| i != axis && (s[1][i] <= min[i] + e || s[0][i] >= max[i] - e)) {
            continue;
        }
        if by > 0.0 && s[0][axis] >= max[axis] - e {
            by = by.min((s[0][axis] - max[axis]).max(0.0));
        } else if by < 0.0 && s[1][axis] <= min[axis] + e {
            by = by.max((s[1][axis] - min[axis]).min(0.0));
        }
    }
    by
}

#[cfg(test)]
mod tests {
    use super::super::aim::LOOKS;
    use super::super::craft::Craft;
    use super::*;

    /// Land made of columns: how high each is, `None` for not come yet, with water up to a height.
    struct Made<F: Fn(i32, i32) -> Option<i32>> {
        tops: F,
        sea: f64,
    }
    impl<F: Fn(i32, i32) -> Option<i32>> Land for Made<F> {
        fn solids(&self, min: P, max: P) -> Vec<[P; 2]> {
            let mut out = Vec::new();
            for x in min[0].floor() as i32..=max[0].floor() as i32 {
                for z in min[2].floor() as i32..=max[2].floor() as i32 {
                    let Some(top) = (self.tops)(x, z) else { continue };
                    for y in min[1].floor() as i32..=(max[1].floor() as i32).min(top - 1) {
                        let b = [x, y, z].map(f64::from);
                        out.push([b, b.map(|v| v + 1.0)]);
                    }
                }
            }
            out
        }
        fn bars(&self, from: P, to: P) -> Option<(P, bool)> {
            (1..=8).find_map(|n| {
                let at: P = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * f64::from(n) / 8.0);
                let top = f64::from((self.tops)(at[0].floor() as i32, at[2].floor() as i32)?);
                (at[1] < top).then_some((at, from[1] >= top))
            })
        }
        fn height(&self, x: f64, z: f64) -> Option<f64> {
            (self.tops)(x.floor() as i32, z.floor() as i32).map(|h| f64::from(h).max(self.sea))
        }
        fn water(&self, at: P) -> bool {
            at[1] < self.sea
        }
        fn sky(&self, _: f64) -> bool {
            true
        }
    }
    fn plain() -> Made<impl Fn(i32, i32) -> Option<i32>> {
        Made { tops: |_, _| Some(64), sea: 0.0 }
    }
    fn parked() -> Pilot {
        Pilot::new([0.0, 64.0, 0.0], Flight::default(), true)
    }
    fn cruising(y: f64, mode: u8) -> Pilot {
        let speed = rules::tuning(Default::default(), mode).dry;
        Pilot::new([0.0, y, 0.0], Flight { throttle: 1.0, speed, mode, ..Default::default() }, false)
    }
    /// At sixty frames a second, until it is lost.
    fn fly(p: &mut Pilot, land: &dyn Land, hands: Hands, ticks: u32) {
        for _ in 0..ticks * 3 {
            if p.lost.is_some() {
                break;
            }
            p.fly(land, None, Hands { drag: hands.drag.map(|v| v / 3.0), ..hands }, 1.0 / 3.0);
        }
    }
    fn full(mode: u8) -> Hands {
        Hands { push: 1.0, mode, ..Hands::default() }
    }

    #[test]
    fn a_loop_by_finger_goes_round_with_the_finger() {
        let up = |p: &Pilot| p.turn.apply([0.0, 1.0, 0.0])[1];
        for (mode, over_by, round_by) in [(0, 24, 48), (1, 24, 48), (2, 32, 100), (3, 32, 100)] {
            for pull in [5.0f32, 9.0] {
                let mut p = cruising(400.0, mode);
                let hands = |down| Hands { drag: [0.0, down], stunt: true, mode, ..Hands::default() };
                let mut over = None;
                let round = (0..200).find(|&t| {
                    fly(&mut p, &plain(), hands(-pull), 1);
                    over = over.or((up(&p) < -0.9).then_some(t));
                    over.is_some() && up(&p) > 0.95
                });
                assert!(over.is_some_and(|t| t < over_by), "mode {mode}, finger {pull}: upside down at {over:?}");
                assert!(round.is_some_and(|t| t < round_by), "mode {mode}, finger {pull}: round at {round:?}");
                // The finger is lifted, and nothing is left to do soon after.
                fly(&mut p, &plain(), hands(0.0), 7);
                let nose = p.turn;
                fly(&mut p, &plain(), hands(0.0), 5);
                let moved = super::super::aim::angle(nose.ahead(), p.turn.ahead());
                assert!(moved < 3.0, "mode {mode}, finger {pull}: still turns by {moved}");
            }
        }
    }

    /// A plain that has not come yet, and is seen from afar.
    struct Haze(f64);
    impl Land for Haze {
        fn solids(&self, _: P, _: P) -> Vec<[P; 2]> {
            Vec::new()
        }
        fn bars(&self, _: P, _: P) -> Option<(P, bool)> {
            None
        }
        fn height(&self, _: f64, _: f64) -> Option<f64> {
            None
        }
        fn guess(&self, _: f64, _: f64) -> Option<f64> {
            Some(self.0)
        }
        fn water(&self, _: P) -> bool {
            false
        }
        fn sky(&self, _: f64) -> bool {
            true
        }
    }

    #[test]
    fn a_dive_at_full_speed_never_goes_under_land_that_has_yet_to_come() {
        for (craft, speed, down) in [Craft::Raptor, Craft::Blackbird].into_iter().zip([33.0, 48.5]).flat_map(|(c, v)| [20.0, 48.0, 75.0].map(|d| (c, v, d))) {
            let turn = Turn::new(0.0, down, 0.0);
            let mut p = Pilot::new([0.0, 700.0, 0.0], Flight { craft, throttle: 1.0, speed, burner: true, armed: true, mode: 2, pitch: down, ..Default::default() }, false);
            (p.turn, p.aim.look) = (turn, turn);
            let (mut low, mut last, mut slow) = (f64::INFINITY, p.at, f64::INFINITY);
            for _ in 0..260 {
                p.fly(&Haze(63.0), None, Hands { push: 1.0, mode: 2, ..Hands::default() }, 1.0 / 3.0);
                low = low.min(p.at[1]);
                last = p.at;
                slow = slow.min(p.go.iter().map(|v| v * v).sum::<f64>().sqrt());
            }
            assert!((68.0..90.0).contains(&low), "{craft:?} {down} down: {low}");
            assert!(slow > speed * 0.9, "{craft:?} {down} down: as slow as {slow} on its way out");
            let look = p.aim.look.angles(0.0)[1];
            assert!(look < 12.0 && p.lost.is_none() && p.speed() > 25.0, "{down} down: looks {look} at {last:?}");
        }
    }

    #[test]
    fn it_takes_off_by_itself_and_climbs_out() {
        for mode in 0..4 {
            for stunt in [false, true] {
                let (land, mut p) = (plain(), parked());
                fly(&mut p, &land, Hands { stunt, ..full(mode) }, 110);
                assert!(!p.grounded && p.lost.is_none(), "{mode} {stunt}");
                let y = p.at[1];
                fly(&mut p, &land, Hands { mode, stunt, ..Hands::default() }, 40);
                assert!(y > 64.5 && p.at[1] > y + 4.0, "mode {mode} stunt {stunt}: {y} {}", p.at[1]);
                assert_eq!(p.blow, 0.0);
            }
        }
    }

    #[test]
    fn it_flies_where_the_pilot_looks() {
        for mode in 0..4 {
            let (land, mut p) = (plain(), cruising(120.0, mode));
            fly(&mut p, &land, Hands { drag: [90.0 / LOOKS / 6.0, 0.0], mode, ..Hands::default() }, 6);
            let mut soon = p;
            fly(&mut soon, &land, Hands { mode, ..Hands::default() }, 8);
            // Heading 90 is west.
            assert!(soon.go[0] < -0.8 * soon.speed(), "mode {mode}: in under a second it goes there: {:?}", soon.go);
            fly(&mut p, &land, Hands { mode, ..Hands::default() }, 60);
            assert!((p.at[1] - 120.0).abs() < 1.0 && p.go[1].abs() < 0.02, "and keeps its height: {} {:?}", p.at[1], p.go);
        }
    }

    #[test]
    fn the_same_flight_at_any_frame_rate() {
        let land = Made { tops: |x, _| Some(64 + (x.abs() / 9 % 3)), sea: 0.0 };
        let mut ends = Vec::new();
        for fps in [20u32, 30, 60, 120] {
            let mut p = parked();
            let dt = 20.0 / fps as f32;
            for f in 0..fps * 12 {
                let time = f as f32 / fps as f32;
                let drag = if (6.0..7.5).contains(&time) { [2.0 * dt, -1.5 * dt] } else { [0.0; 2] };
                p.fly(&land, None, Hands { push: 1.0, drag, ..full(1) }, dt);
            }
            assert!(p.lost.is_none());
            ends.push(p.at);
        }
        let long = ends[0].iter().map(|v| v * v).sum::<f64>().sqrt();
        for e in &ends {
            let off = (0..3).map(|i| (e[i] - ends[2][i]).powi(2)).sum::<f64>().sqrt();
            assert!(off < long * 0.06, "{ends:?}");
        }
    }

    #[test]
    fn a_gentle_approach_lands_and_rolls_out_unhurt() {
        for mode in 0..4 {
            let (land, mut p) = (plain(), cruising(84.0, mode));
            p.flight.throttle = 0.2;
            // Looking down at the runway, some 12 degrees.
            fly(&mut p, &land, Hands { drag: [0.0, 12.0 / LOOKS / 4.0], push: -1.0, mode, ..Hands::default() }, 4);
            let mut down = None;
            for n in 0..400 {
                fly(&mut p, &land, Hands { push: -1.0, mode, ..Hands::default() }, 1);
                if p.grounded && down.is_none() {
                    down = Some(n);
                }
            }
            assert!(down.is_some() && p.grounded && p.speed() < 0.02, "mode {mode}: {down:?} {:?}", p.at);
            assert!(p.lost.is_none() && rules::harm(p.blow) == 0.0, "mode {mode}: {}", p.blow);
            assert!((p.at[1] - 64.0).abs() < 0.01);
        }
    }

    #[test]
    fn low_over_hills_it_bumps_along_and_a_cliff_or_a_dive_breaks_it() {
        // Steps of a block every six, up and down.
        let hills = Made { tops: |_, z| Some(64 + (z.div_euclid(6) % 4 - 2).abs()), sea: 0.0 };
        let mut p = cruising(66.5, 1);
        fly(&mut p, &hills, Hands { mode: 1, ..Hands::default() }, 60);
        assert!(p.lost.is_none() && rules::harm(p.blow) == 0.0, "{}", p.blow);
        assert!(p.at[2] > 100.0);

        let cliff = Made { tops: |_, z| Some(if z > 60 { 90 } else { 64 }), sea: 0.0 };
        let mut p = cruising(70.0, 1);
        fly(&mut p, &cliff, Hands { mode: 1, ..Hands::default() }, 60);
        assert!(p.lost.is_some() && p.at[2] < 60.0, "{:?}", p.at);

        let land = plain();
        let mut p = cruising(150.0, 1);
        fly(&mut p, &land, Hands { drag: [0.0, 70.0 / LOOKS / 5.0], mode: 1, ..Hands::default() }, 5);
        fly(&mut p, &land, Hands { mode: 1, ..Hands::default() }, 60);
        assert!(p.lost.is_some(), "a dive: {:?} {:?}", p.at, p.go);
    }

    #[test]
    fn at_top_speed_it_goes_through_nothing() {
        let wall = Made { tops: |_, z| Some(if z == 900 { 200 } else { 64 }), sea: 0.0 };
        for (craft, speed) in [(Craft::Raptor, 33.0), (Craft::Blackbird, 49.0)] {
            let mut p = cruising(120.0, 2);
            (p.flight.craft, p.flight.speed, p.flight.burner, p.flight.armed) = (craft, speed, true, true);
            for _ in 0..40 {
                p.fly(&wall, None, Hands { mode: 2, ..Hands::default() }, 1.0);
            }
            assert!(p.lost.is_some() && (890.0..901.0).contains(&p.at[2]), "{:?}", p.at);
        }
    }

    #[test]
    fn it_taxis_over_steps_and_the_view_does_not_jump() {
        let steps = Made { tops: |_, z| Some(64 + z.div_euclid(5).clamp(0, 6)), sea: 0.0 };
        let mut p = parked();
        p.at[2] = -8.0;
        let (mut most, mut last) = (0.0f64, p.shown()[1]);
        for _ in 0..1200 {
            let push = if p.flight.throttle < 0.2 { 1.0 } else { 0.0 };
            p.fly(&steps, None, Hands { push, ..Hands::default() }, 1.0 / 3.0);
            most = most.max((p.shown()[1] - last).abs());
            last = p.shown()[1];
        }
        assert!(p.at[1] > 69.9 && p.grounded, "{:?}", p.at);
        assert!(most < 0.4, "{most}");
        assert_eq!(rules::harm(p.blow), 0.0);
    }

    #[test]
    fn land_not_yet_come_never_stops_it_and_it_comes_out_on_top() {
        // Nothing past 100 until later, and then hills of 110.
        let near = Made { tops: |_, z| (z < 100).then_some(64), sea: 0.0 };
        let told = Told { from: [0.0, 0.0], way: [0.0, 1.0], apart: 8.0, heights: (0..60).map(|i| Some(if i > 14 { 110.0 } else { 64.0 })).collect() };
        for (told, clear) in [(Some(&told), true), (None, false)] {
            let mut p = cruising(80.0, 1);
            let hands = Hands { mode: 1, ..Hands::default() };
            let mut slowest = f64::MAX;
            for _ in 0..300 {
                let z = p.at[2];
                p.fly(&near, told, hands, 1.0 / 3.0);
                slowest = slowest.min(p.at[2] - z);
            }
            assert!(p.at[2] > 200.0 && slowest > 0.3, "{slowest} {:?}", p.at);
            assert_eq!(p.at[1] > 115.0, clear, "{:?}", p.at);
            let all = Made { tops: |_, z| Some(if z < 100 { 64 } else { 110 }), sea: 0.0 };
            p.fly(&all, None, hands, 1.0 / 3.0);
            assert!(p.at[1] >= 110.0 && p.lost.is_none());
            // The picture makes up for it bit by bit.
            assert!(clear || p.settle > 3.0);
        }
    }

    #[test]
    fn it_floats_and_gets_up_again() {
        let sea = Made { tops: |_, _| Some(40), sea: 63.0 };
        let mut p = cruising(72.0, 1);
        p.flight.throttle = 0.0;
        fly(&mut p, &sea, Hands { drag: [0.0, 10.0 / LOOKS / 4.0], push: -1.0, mode: 1, ..Hands::default() }, 4);
        fly(&mut p, &sea, Hands { push: -1.0, mode: 1, ..Hands::default() }, 300);
        assert!(p.wet && p.splashed && p.speed() < 0.05 && p.lost.is_none(), "{p:?}");
        assert!((62.0..63.0).contains(&p.at[1]), "{:?}", p.at);
        fly(&mut p, &sea, full(1), 200);
        assert!(p.at[1] > 66.0, "{:?} {}", p.at, p.speed());
        // Straight down it breaks.
        let mut p = cruising(120.0, 1);
        fly(&mut p, &sea, Hands { drag: [0.0, 80.0 / LOOKS / 5.0], mode: 1, ..Hands::default() }, 5);
        fly(&mut p, &sea, Hands { mode: 1, ..Hands::default() }, 40);
        assert!(p.lost.is_some() && p.splashed);
    }

    #[test]
    fn a_wing_that_catches_costs_speed_once() {
        // A pole beside the way.
        let pole = Made { tops: |x, z| Some(if x == 4 && z == 40 { 110 } else { 64 }), sea: 0.0 };
        let mut p = cruising(90.0, 1);
        fly(&mut p, &pole, Hands { mode: 1, ..Hands::default() }, 30);
        assert!(p.scraped && p.lost.is_none() && p.at[2] > 50.0, "{p:?}");
    }

    #[test]
    fn a_crash_nobody_saw_does_not_hold_it_for_ever() {
        let land = plain();
        let mut p = cruising(90.0, 1);
        p.lost = Some(0.0);
        p.fly(&land, None, Hands { mode: 1, ..Hands::default() }, 20.0);
        assert_eq!(p.at[2], 0.0);
        p.fly(&land, None, Hands { mode: 1, ..Hands::default() }, 20.0);
        fly(&mut p, &land, Hands { mode: 1, ..Hands::default() }, 40);
        assert!(p.lost.is_none() && p.at[2] > 0.0);
    }

    #[test]
    fn a_held_roll_goes_aside_and_a_wild_pilot_does_no_harm() {
        let land = plain();
        let mut p = cruising(120.0, 1);
        fly(&mut p, &land, Hands { side: -1.0, mode: 1, ..Hands::default() }, 14);
        assert!(p.at[0] < -4.0, "to the right, which is west: {:?}", p.at);
        let mut dice = 11u32;
        let mut roll = || {
            dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (dice >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
        };
        for stunt in [false, true] {
            let mut p = cruising(400.0, 1);
            for n in 0..6000 {
                let hands = Hands { drag: [roll() * 90.0, roll() * 90.0], side: roll(), push: roll(), mode: (n / 100 % 4) as u8, stunt };
                p.fly(&land, None, hands, roll().abs() * 2.0);
                assert!(p.at.iter().chain(&p.go).all(|v| v.is_finite()) && p.turn.0.iter().all(|v| v.is_finite()));
                if p.lost.is_some() {
                    p = cruising(400.0, 1);
                }
            }
        }
    }

    fn felon(y: f64, mode: u8, speed: f64) -> Pilot {
        Pilot::new([0.0, y, 0.0], Flight { craft: Craft::Felon, throttle: 0.7, speed, mode, ..Default::default() }, false)
    }

    /// The stick held back and the nose flicked up, then forward again: how far off its way the nose
    /// was, the lowest speed, and the pilot after that.
    fn rears(mut p: Pilot, stunt: bool) -> (f32, f64, Pilot) {
        let (mut most, mut low) = (0.0f32, f64::MAX);
        let mode = p.flight.mode;
        for frame in 0..180 {
            let drag = if frame < 24 { [0.0, -14.0 / 3.0] } else { [0.0; 2] };
            let push = if frame < 78 { -1.0 } else { 1.0 };
            p.fly(&Haze(0.0), None, Hands { push, mode, stunt, drag, ..Hands::default() }, 1.0 / 3.0);
            (most, low) = (most.max(p.flight.astray()), low.min(p.flight.speed));
        }
        (most, low, p)
    }

    #[test]
    fn the_su_57_rears_up_and_flies_on_and_the_f_22_does_not() {
        for mode in 0..4 {
            for stunt in [false, true] {
                for speed in [1.5, 2.2, 3.0] {
                    let (off, low, p) = rears(felon(400.0, mode, speed), stunt);
                    println!("{mode} {stunt} {speed}: {off:.0} degrees off, down to {low:.2}");
                    assert!(off > 85.0, "{mode} {stunt} {speed}: {off}");
                    assert!(low < speed * 0.8 && low > rules::tuning(p.flight.craft, mode).stall, "{mode} {stunt} {speed}: {low}");
                    assert!(p.lost.is_none() && p.flight.loose == 0.0 && p.flight.astray() < 3.0, "{p:?}");
                }
            }
            let (off, _, p) = rears(Pilot::new([0.0, 400.0, 0.0], Flight { throttle: 0.7, speed: 2.2, mode, ..Default::default() }, false), false);
            assert!(off < 45.0 && p.flight.loose == 0.0, "an F-22 turns as it did: {off}");
        }
    }

    #[test]
    fn a_calm_way_in_to_land_does_not_rear_it_up() {
        for mode in 0..4 {
            let mut p = felon(300.0, mode, 1.6);
            for frame in 0..200 {
                // Some thirty degrees a second, up and to the side.
                let hands = Hands { push: -1.0, mode, drag: [0.25, if frame % 100 < 50 { -0.4 } else { 0.4 }], ..Hands::default() };
                p.fly(&Haze(0.0), None, hands, 1.0 / 3.0);
                assert!(p.flight.loose < 0.05, "{mode} {frame}: {}", p.flight.loose);
            }
        }
    }

    #[test]
    fn a_su_57_that_lands_opens_its_parachutes_once_and_stands() {
        for mode in 0..4 {
            let (land, mut p) = (plain(), felon(84.0, mode, rules::tuning(Craft::Felon, mode).dry));
            // In with some power left, and the stick back once the wheels are down.
            p.flight.throttle = 0.5;
            fly(&mut p, &land, Hands { drag: [0.0, 10.0 / LOOKS / 4.0], mode, ..Hands::default() }, 4);
            let (mut opened, mut was, mut down) = (0, false, None);
            for _ in 0..1500 {
                let push = if down.is_some() { -1.0 } else { 0.0 };
                p.fly(&land, None, Hands { push, mode, ..Hands::default() }, 1.0 / 3.0);
                assert!(!p.flight.chutes || p.grounded, "{mode}");
                opened += u32::from(p.flight.chutes && !was);
                was = p.flight.chutes;
                if p.grounded && down.is_none() {
                    down = Some(p.flight.speed / rules::tuning(Craft::Felon, mode).takeoff);
                }
            }
            println!("{mode}: down at {down:?} of its take-off speed, opened {opened}");
            assert!(opened == 1 && p.grounded && p.flight.speed == 0.0, "{mode}: {opened} {down:?} {}", p.flight.speed);
        }
    }
}
