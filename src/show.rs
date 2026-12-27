//! What is to be seen about the jets: flames, vapour, trails, tracers, crashes, and the air and the
//! clouds that rush by. All of it moves with every frame. No game types.
use super::brush::{Brush, Kind, Tint, add, dice, dot, long, mix, sub, tint, unit};
use super::{
    craft::{Craft, Look, Thrust},
    hitbox::AXIS,
    land,
    pilot::P,
    turn::Turn,
};
use std::collections::{HashMap, VecDeque};

/// Blocks a tick at the speed of sound.
const SOUND: f64 = 17.15;

/// One jet as this frame shows it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen {
    pub craft: Craft,
    pub id: u32,
    /// Its ground point, how it is turned, and how it goes, in blocks a tick.
    pub at: P,
    pub turn: Turn,
    pub go: P,
    pub throttle: f32,
    pub burner: bool,
    pub gear: bool,
    pub grounded: bool,
    /// How hard it turns, in degrees a tick.
    pub pull: f32,
    pub firing: bool,
    pub smoke: Option<u32>,
    pub damage: f32,
    /// How its nozzles stand, left and right, or its only one.
    pub thrust: [Option<Thrust>; 2],
    /// What its laser is on, and how much of that is left to see, 1 to 0.
    pub beam: Option<(P, f32)>,
    /// The ground under it, and whether that is water.
    pub under: Option<(f64, bool)>,
}

impl Seen {
    /// A place on the jet in the world.
    pub fn on(&self, p: P) -> P {
        let q = self.turn.apply([p[0], p[1] - AXIS, p[2]]);
        [self.at[0] + q[0], self.at[1] + AXIS + q[1], self.at[2] + q[2]]
    }
    fn way(&self, v: P) -> P {
        self.turn.apply(v)
    }
    fn speed(&self) -> f64 {
        long(self.go)
    }
    fn look(&self) -> &'static Look {
        &self.craft.frame().look
    }
    /// What draws lines behind it: left tip, right tip, left engine, right engine.
    fn ends(&self) -> [P; 4] {
        let Look { tip: [x, y, z], nozzles, .. } = *self.look();
        // The only one is on both sides.
        [[x, y, z], [-x, y, z], nozzles[0], nozzles[nozzles.len() - 1]].map(|p| self.on(p))
    }
}

/// A missile or a flare, as this frame shows it.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub id: u32,
    pub at: P,
    pub go: P,
    pub flare: bool,
}

fn smooth(v: f64, from: f64, to: f64) -> f64 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where the wing tips and the engines were, a moment ago.
#[derive(Clone, Copy, Debug)]
struct Knot {
    /// Left tip, right tip, left engine, right engine.
    at: [P; 4],
    born: f64,
    vapour: f32,
    trail: f32,
    smoke: Option<u32>,
}

#[derive(Default)]
struct Wake {
    knots: VecDeque<Knot>,
    seen: f64,
    /// As it was in the last frame.
    grounded: bool,
    burner: bool,
    /// Ticks it has been slower than sound.
    under: f64,
    /// What is left of a round, a puff of spray and one of damage till the next.
    round: f64,
    spray: f64,
    hurt: f64,
}

#[derive(Clone, Copy, Debug)]
struct Puff {
    kind: Kind,
    at: P,
    go: P,
    /// What the air takes of its way in a tick, and what lifts it, or draws it down.
    drag: f64,
    rise: f64,
    born: f64,
    life: f64,
    size: [f64; 2],
    tint: Tint,
    seed: u32,
    spin: f32,
}

/// A ring that runs out over its plane.
#[derive(Clone, Copy, Debug)]
struct Ring {
    at: P,
    u: P,
    v: P,
    born: f64,
    life: f64,
    size: [f64; 2],
    tint: Tint,
}

const PUFFS: usize = 520;
/// Ticks that vapour, an engine's trail and coloured smoke stay.
const VAPOUR: f64 = 13.0;
const TRAIL: f64 = 90.0;
const SMOKE: f64 = 120.0;

#[derive(Default)]
pub struct Show {
    time: f64,
    wakes: HashMap<u32, Wake>,
    /// Behind missiles.
    lines: HashMap<u32, VecDeque<(P, f64)>>,
    puffs: Vec<Puff>,
    rings: Vec<Ring>,
    rolled: u32,
}

impl Show {
    fn roll(&mut self) -> f64 {
        self.rolled = self.rolled.wrapping_add(1);
        dice(self.rolled as i32, 77, -5, 3).into()
    }
    fn within(&mut self, r: f64) -> f64 {
        (self.roll() * 2.0 - 1.0) * r
    }
    fn puff(&mut self, p: Puff) {
        if self.puffs.len() < PUFFS {
            self.puffs.push(p);
        }
    }

    /// On to `time`, in ticks, with the jets and missiles as they are then.
    pub fn step(&mut self, time: f64, jets: &[Seen], spots: &[Spot]) {
        let dt = time - self.time;
        self.time = time;
        if !(-0.5..60.0).contains(&dt) {
            // Another world, or a long sleep.
            (self.wakes, self.lines) = Default::default();
            self.puffs.clear();
            self.rings.clear();
            return;
        }
        let dt = dt.max(0.0);
        for p in self.puffs.iter_mut().filter(|p| p.born <= time) {
            let kept = (-p.drag * dt).exp();
            p.go = p.go.map(|v| v * kept);
            p.go[1] += p.rise * dt;
            p.at = add(p.at, p.go, dt);
        }
        self.puffs.retain(|p| time - p.born < p.life);
        self.rings.retain(|r| time - r.born < r.life);
        for j in jets {
            self.follow(j, dt);
        }
        self.wakes.retain(|_, w| time - w.seen < SMOKE);
        for w in self.wakes.values_mut() {
            while w.knots.front().is_some_and(|k| time - k.born > if k.smoke.is_some() { SMOKE } else if k.trail > 0.02 { TRAIL } else { VAPOUR }) {
                w.knots.pop_front();
            }
        }
        for s in spots {
            if s.flare {
                if self.roll() < dt * 1.2 {
                    let (seed, spin) = ((self.roll() * 64.0) as u32, self.roll() as f32 * 6.0);
                    let p = Puff { kind: Kind::Puff, at: s.at, go: [0.0, 0.02, 0.0], drag: 0.1, rise: 0.0, born: time, life: 26.0, size: [0.35, 1.5], tint: [0.92, 0.92, 0.92, 0.55], seed, spin };
                    self.puff(p);
                }
                continue;
            }
            let line = self.lines.entry(s.id).or_default();
            if line.back().is_none_or(|l| time - l.1 > 0.45) {
                line.push_back((s.at, time));
            }
        }
        self.lines.retain(|_, l| {
            while l.front().is_some_and(|k| time - k.1 > 50.0) {
                l.pop_front();
            }
            !l.is_empty()
        });
    }

    /// What one jet leaves behind in this frame.
    fn follow(&mut self, j: &Seen, dt: f64) {
        let time = self.time;
        let speed = j.speed();
        let new = !self.wakes.contains_key(&j.id);
        let wake = self.wakes.entry(j.id).or_default();
        let landed = j.grounded && !wake.grounded;
        // A dive pulled out of slows it for a moment, and breaks no barrier after.
        let breaks = speed >= SOUND && wake.under > 12.0;
        wake.under = if speed < SOUND { wake.under + dt } else { 0.0 };
        let lit = j.burner && !wake.burner;
        (wake.grounded, wake.burner, wake.seen) = (j.grounded, j.burner, time);
        let pulls = smooth(j.pull.abs().into(), 1.6, 5.5) * smooth(speed, 0.9, 1.8);
        let sonic = (-((speed - SOUND) / 1.5).powi(2)).exp();
        let vapour = if j.gear { 0.0 } else { (pulls.max(sonic * 0.8).max(smooth(speed, 9.0, 26.0) * 0.42)) as f32 };
        let trail = if j.throttle > 0.3 && speed > 1.5 { smooth(j.at[1], 210.0, 300.0) as f32 * 0.5 } else { 0.0 };
        if wake.knots.back().is_none_or(|k| time - k.born > 0.5) {
            wake.knots.push_back(Knot { at: j.ends(), born: time, vapour, trail, smoke: j.smoke.filter(|_| !j.gear) });
            if wake.knots.len() > 280 {
                wake.knots.pop_front();
            }
        }
        if new {
            return;
        }
        let steps = |left: &mut f64, by: f64, each: f64| -> u32 {
            *left += by;
            let n = (*left / each).floor().clamp(0.0, 8.0);
            *left = (*left - n * each).min(each);
            n as u32
        };
        let [each, thick] = j.look().tracer;
        let rounds = if j.firing { steps(&mut wake.round, dt, each) } else { 0 };
        let above = j.under.map(|(h, _)| j.at[1] - h);
        let low = above.map_or(0.0, |a| 1.0 - smooth(a, 5.0, 24.0));
        let wash = !j.grounded && low > 0.02 && speed > 1.6;
        let spray = if wash { steps(&mut wake.spray, speed * dt, 5.0) } else { 0 };
        let hurt = if j.damage > 45.0 { steps(&mut wake.hurt, dt, 0.7) } else { 0 };

        if breaks {
            // Through the sound barrier: a ring of white runs out behind it. One alone: two would
            // lie in each other like the skins of an onion.
            let (u, v) = (j.way([1.0, 0.0, 0.0]), j.way([0.0, 1.0, 0.0]));
            let at = j.on([0.0, AXIS, -1.0]);
            self.rings.push(Ring { at: add(at, j.go, 0.6), u, v, born: time, life: 12.0, size: [3.0, 34.0], tint: [1.0, 1.0, 1.0, 0.7] });
            let flash = Puff { kind: Kind::Glow, at: add(at, j.go, 0.8), go: j.go, drag: 0.0, rise: 0.0, born: time, life: 5.0, size: [12.0, 20.0], tint: [0.9, 0.95, 1.0, 0.75], seed: 0, spin: 0.0 };
            self.puff(flash);
        }
        if let Some([r, g, bl]) = j.look().lights.filter(|_| lit) {
            for t in j.thrust.into_iter().flatten() {
                let (root, back) = (j.on(t.root), j.way(t.back));
                for (far, size, life) in [(0.8, 5.2, 16.0), (3.4, 4.6, 14.0), (6.4, 3.6, 12.0)] {
                    let p = Puff { kind: Kind::Glow, at: add(root, back, far), go: j.go, drag: 0.0, rise: 0.0, born: time, life, size: [size, size * 1.25], tint: [r, g, bl, 1.0], seed: 0, spin: 0.0 };
                    self.puff(p);
                }
            }
        }
        for i in 0..rounds {
            let aim = [self.within(0.006), self.within(0.006), 1.0];
            let go = add(j.go, j.way(aim), 24.0);
            let at = add(j.on(j.look().gun), go, f64::from(i) * 0.5 + 0.2);
            let p = Puff { kind: Kind::Streak, at, go, drag: 0.0, rise: 0.0, born: time, life: 7.0, size: [thick, thick * 0.73], tint: [1.0, 0.82, 0.40, 1.0], seed: 1, spin: 0.0 };
            self.puff(p);
        }
        if landed && speed > 0.7 {
            let [x, up, z] = j.look().wheels;
            for x in [x, -x] {
                for _ in 0..7 {
                    let at = add(j.on([x, up, z]), j.go, -self.roll());
                    let go = [self.within(0.05), 0.03 + self.roll() * 0.05, self.within(0.05)];
                    let p = Puff { kind: Kind::Puff, at, go: add(go, j.go, 0.25), drag: 0.12, rise: 0.0, born: time, life: 22.0 + self.roll() * 14.0, size: [0.4, 2.3], tint: [0.88, 0.89, 0.92, 0.62], seed: (self.roll() * 64.0) as u32, spin: self.roll() as f32 * 6.0 };
                    self.puff(p);
                }
            }
        }
        if let Some((ground, water)) = j.under.filter(|_| spray > 0) {
            let way = unit([j.go[0], 0.0, j.go[2]], [0.0, 0.0, 1.0]);
            let side = [way[2], 0.0, -way[0]];
            let force = (speed / 10.0).min(1.0);
            for n in 0..spray {
                for s in [1.0, -1.0] {
                    let back = -6.0 - f64::from(n) * 5.0 - self.roll() * 5.0;
                    let mut at = add(add(j.at, way, back), side, s * (1.0 + self.roll() * 2.0));
                    at[1] = ground + 0.3;
                    let out = s * (0.10 + 0.32 * force * self.roll());
                    let up = (0.10 + 0.40 * force * self.roll()) * low;
                    let go = add(add([0.0, up, 0.0], side, out), way, speed * 0.10);
                    let shade = 0.55 + 0.25 * self.roll() as f32;
                    let (tint, big) = if water { ([0.93, 0.97, 1.0, 0.75 * low as f32], 4.6) } else { ([shade, shade * 0.86, shade * 0.66, 0.42 * low as f32], 5.4) };
                    let p = Puff { kind: Kind::Puff, at, go, drag: 0.10, rise: if water { -0.016 } else { 0.0 }, born: time, life: 17.0 + self.roll() * 12.0, size: [0.9, big * (0.6 + 0.6 * force)], tint, seed: (self.roll() * 64.0) as u32, spin: self.roll() as f32 * 6.0 };
                    self.puff(p);
                }
            }
        }
        for _ in 0..hurt {
            let [x, up, z] = j.look().hurt;
            let at = j.on([x + self.within(0.5), up, z]);
            let hot = if j.damage > 75.0 { 0.75 } else { 0.0 };
            let p = Puff { kind: Kind::Fire, at, go: j.go.map(|v| v * 0.55), drag: 0.2, rise: 0.004, born: time, life: 40.0, size: [0.7, 3.4], tint: [0.8, 0.16, 0.0, hot], seed: (self.roll() * 64.0) as u32, spin: self.roll() as f32 * 6.0 };
            self.puff(p);
        }
    }

    /// What is left of walls and earth rolls out over the ground and hangs there: so `much`, 0 to 1.
    pub fn dust(&mut self, at: P, much: f32) {
        let (time, much) = (self.time, f64::from(much.clamp(0.0, 1.0)));
        for n in 0..(much * 20.0).ceil() as u32 {
            let turn = self.roll() * std::f64::consts::TAU;
            let out = (0.25 + self.roll() * 0.75) * (0.5 + 0.7 * much);
            let go = [turn.cos() * out, 0.05 + self.roll() * 0.30 * much, turn.sin() * out];
            let at = add(at, [self.within(2.0), self.within(1.2), self.within(2.0)], 1.0);
            let shade = 0.46 + self.roll() as f32 * 0.16;
            let p = Puff { kind: Kind::Puff, at, go, drag: 0.11, rise: 0.002, born: time + f64::from(n % 4), life: 60.0 + self.roll() * 50.0, size: [1.6, (5.0 + self.roll() * 3.5) * (0.6 + 0.4 * much)], tint: [shade, shade * 0.93, shade * 0.83, 0.62], seed: (self.roll() * 64.0) as u32, spin: self.roll() as f32 * 6.0 };
            self.puff(p);
        }
    }

    /// A jet, or a missile, goes up: `size` 1 is a jet.
    pub fn blast(&mut self, at: P, go: P, size: f64) {
        let time = self.time;
        let carried = go.map(|v| (v * 0.12).clamp(-1.2, 1.2));
        // A missile's is a small one, as long as it takes nothing along.
        let more = if size > 0.8 { 1.0 } else { (size * 0.9).clamp(0.35, 0.6) };
        let many = |n: f64| (n * more).ceil() as u32;
        self.puff(Puff { kind: Kind::Glow, at: add(at, [0.0, 2.0, 0.0], size), go: [0.0; 3], drag: 0.0, rise: 0.0, born: time, life: 9.0, size: [30.0 * size, 20.0 * size], tint: [1.0, 0.86, 0.60, 1.0], seed: 0, spin: 0.0 });
        self.puff(Puff { kind: Kind::Spark, at: add(at, [0.0, 2.0, 0.0], size), go: [0.0; 3], drag: 0.0, rise: 0.0, born: time, life: 5.0, size: [26.0 * size, 44.0 * size], tint: [1.0, 0.95, 0.85, 1.0], seed: 0, spin: 0.35 });
        self.rings.push(Ring { at: add(at, [0.0, 0.5, 0.0], 1.0), u: [1.0, 0.0, 0.0], v: [0.0, 0.0, 1.0], born: time, life: 15.0, size: [2.0 * size, 40.0 * size], tint: [1.0, 0.97, 0.92, 0.8] });
        // The ball of fire, thrown out all round, and what climbs from it.
        for n in 0..many(34.0) {
            let (turn, up) = (self.roll() * std::f64::consts::TAU, self.roll().powf(0.8) * 1.15 - 0.15);
            let flat = (1.0 - up * up).max(0.0).sqrt();
            let out = (0.45 + self.roll() * 0.95) * size;
            let v = [turn.cos() * flat * out, up * out + 0.12 * size, turn.sin() * flat * out];
            let late = f64::from(n % 5) * 0.8;
            let p = Puff { kind: Kind::Fire, at, go: add(v, carried, 1.0), drag: 0.17, rise: 0.006, born: time + late, life: 30.0 + self.roll() * 34.0, size: [1.5 * size, (3.6 + self.roll() * 2.8) * size], tint: [0.96, 0.14 + 0.08 * self.roll() as f32, 0.0, 1.0], seed: (self.roll() * 64.0) as u32, spin: self.roll() as f32 * 6.0 };
            self.puff(p);
        }
        // The column of smoke that stands over it, and the wreck that feeds it.
        for n in 0..many(58.0) {
            let late = 6.0 + f64::from(n) * 3.4 / more;
            let at = add(at, [self.within(1.6), 0.8, self.within(1.6)], size);
            let go = [0.012 + self.within(0.02), 0.22 + self.roll() * 0.14, self.within(0.02)];
            let hot = (0.75 - 0.010 * f64::from(n)).max(0.0) as f32;
            let p = Puff { kind: Kind::Fire, at, go: go.map(|v| v * size), drag: 0.012, rise: 0.0, born: time + late, life: 70.0 + self.roll() * 50.0, size: [1.2 * size, (4.4 + self.roll() * 2.6) * size], tint: [0.86, 0.13 + 0.07 * self.roll() as f32, 0.0, hot], seed: (self.roll() * 64.0) as u32, spin: self.roll() as f32 * 6.0 };
            self.puff(p);
            let at = add(at, [self.within(1.2), -1.0, self.within(1.2)], size);
            let p = Puff { kind: Kind::Fire, at, go: [0.0, 0.10 * size, 0.0], drag: 0.02, rise: 0.0, born: time + late + 4.0, life: 15.0, size: [1.1 * size, 0.7 * size], tint: [0.95, 0.12, 0.0, 1.25], seed: n, spin: self.roll() as f32 * 6.0 };
            self.puff(p);
        }
        // Sparks and burning pieces.
        for n in 0..many(46.0) {
            let (turn, up) = (self.roll() * std::f64::consts::TAU, 0.15 + self.roll() * 0.85);
            let flat = (1.0 - up * up).max(0.0).sqrt();
            let out = (0.8 + self.roll() * 1.7) * size;
            let v = add([turn.cos() * flat * out, up * out, turn.sin() * flat * out], carried, 1.0);
            let piece = n % 6 == 0;
            let p = if piece {
                Puff { kind: Kind::Fire, at, go: v, drag: 0.02, rise: -0.035, born: time, life: 34.0 + self.roll() * 20.0, size: [0.7 * size, 0.5 * size], tint: [1.0, 0.2, 0.0, 1.4], seed: n, spin: 0.0 }
            } else {
                Puff { kind: Kind::Streak, at, go: v, drag: 0.05, rise: -0.035, born: time, life: 16.0 + self.roll() * 22.0, size: [0.10, 0.05], tint: [1.0, 0.72, 0.30, 1.0], seed: n, spin: 0.0 }
            };
            self.puff(p);
        }
    }

    /// Paints it all, farthest first. `pace` is how the one who looks goes, in blocks a tick, and
    /// `room` where their jet is, when they see the coarse land over new chunks.
    pub fn paint(&self, b: &mut Brush, jets: &[Seen], spots: &[Spot], pace: P, room: Option<land::Room>) {
        let time = self.time;
        for j in jets {
            shade(b, j, room);
        }
        clouds(b, pace);
        for (id, w) in &self.wakes {
            self.wake(b, w, jets.iter().find(|j| j.id == *id));
        }
        for l in self.lines.values() {
            let head = spots.iter().find(|s| l.back().is_some_and(|b| long(sub(s.at, b.0)) < 40.0)).map(|s| (s.at, time));
            let knots = l.iter().copied().chain(head).map(|(at, born)| {
                let age = (time - born) / 50.0;
                (at, 0.16 + age * 1.1, [0.95, 0.95, 0.96, (0.85 * (1.0 - age).powi(2)) as f32])
            });
            b.band(5, knots);
        }
        for r in &self.rings {
            let t = ((time - r.born) / r.life).clamp(0.0, 1.0);
            let size = r.size[0] + (r.size[1] - r.size[0]) * (1.0 - (1.0 - t).powi(2));
            let mut c = r.tint;
            c[3] *= ((1.0 - t) * (1.0 - t)) as f32;
            b.plate(Kind::Ring, 1, r.at, r.u.map(|v| v * size), r.v.map(|v| v * size), c);
        }
        let mut order: Vec<_> = self.puffs.iter().filter(|p| p.born <= time).map(|p| (dot(sub(p.at, b.eye), b.ahead), p)).collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, p) in order {
            puff(b, p, ((time - p.born) / p.life).clamp(0.0, 1.0));
        }
        streaks(b, pace);
        for j in jets {
            cone(b, j);
            flames(b, j, time);
            lights(b, j, time);
            if j.firing && dice((time * 3.0) as i32, j.id as i32, 0, 5) > 0.35 {
                let (gun, big) = (j.on(j.look().gun), (j.look().tracer[1] / 0.11).sqrt());
                b.dot(Kind::Spark, 2, gun, 1.5 * big, time as f32, [1.0, 0.85, 0.5, 1.0]);
                b.dot(Kind::Glow, 2, gun, 1.3 * big, 0.0, [1.0, 0.7, 0.3, 0.9]);
            }
            laser(b, j, time);
        }
        for s in spots {
            let far = long(sub(s.at, b.eye));
            let least = far * 0.012;
            if s.flare {
                b.dot(Kind::Glow, 3, s.at, (1.5f64).max(least * 2.0), 0.0, [1.0, 0.72, 0.42, 0.5]);
                b.dot(Kind::Spark, 3, s.at, (0.95f64).max(least * 1.6), time as f32 * 0.7, [1.0, 0.95, 0.82, 1.0]);
            } else {
                let way = unit(s.go, [0.0, 0.0, 1.0]);
                b.beam(Kind::Flame, 4, add(s.at, way, -1.0), add(s.at, way, -4.2), [0.24, 0.24], [[1.0, 0.0, 0.0, 1.0]; 2]);
                b.dot(Kind::Glow, 3, add(s.at, way, -1.2), (1.5f64).max(least * 1.6), 0.0, [1.0, 0.75, 0.4, 0.9]);
            }
        }
    }

    fn wake(&self, b: &mut Brush, w: &Wake, jet: Option<&Seen>) {
        let time = self.time;
        // From where the jet is in this very frame.
        let head = w.knots.back().zip(jet).map(|(k, j)| Knot {
            at: j.ends(),
            born: time,
            ..*k
        });
        let knots = || w.knots.iter().copied().chain(head);
        for tip in 0..2 {
            b.band(tip as u32, knots().map(|k| {
                let age = ((time - k.born) / VAPOUR).min(1.0);
                (k.at[tip], 0.05 + age * 0.55, [1.0, 1.0, 1.0, k.vapour * (1.0 - age as f32).powi(2) * 0.9])
            }));
        }
        if w.knots.iter().any(|k| k.trail > 0.01) {
            // One engine leaves one.
            let engines = if w.knots.back().is_some_and(|k| k.at[2] == k.at[3]) { 1 } else { 2 };
            for engine in 2..2 + engines {
                b.band(engine as u32, knots().map(|k| {
                    let age = ((time - k.born) / TRAIL).min(1.0);
                    let comes = smooth(time - k.born, 0.6, 3.0);
                    (k.at[engine], 0.45 + age * 2.6, [1.0, 1.0, 1.0, k.trail * (comes * (1.0 - age).powi(2)) as f32])
                }));
            }
        }
        if w.knots.iter().any(|k| k.smoke.is_some()) {
            b.band(9, knots().map(|k| {
                let age = ((time - k.born) / SMOKE).min(1.0);
                let c = tint(k.smoke.unwrap_or(0xFFFFFF), 0.0);
                let a = if k.smoke.is_some() { 0.92 * smooth(time - k.born, 0.0, 0.6) * (1.0 - age).powf(1.3) } else { 0.0 };
                (mix(k.at[2], k.at[3], 0.5), 0.55 + age.sqrt() * 2.6, [c[0], c[1], c[2], a as f32])
            }));
        }
    }
}

fn puff(b: &mut Brush, p: &Puff, t: f64) {
    let grown = 1.0 - (1.0 - t).powi(3);
    let size = p.size[0] + (p.size[1] - p.size[0]) * grown;
    let fade = (1.0 - t) as f32;
    // Nothing is seen from inside a puff but white for a moment.
    let near = smooth(long(sub(p.at, b.eye)), size * 0.25, size * 1.1) as f32;
    let [r, g, bl, a] = p.tint;
    match p.kind {
        Kind::Fire => {
            let shown = (fade * 2.2).min(1.0) * (t as f32 * 14.0).min(1.0) * near;
            b.dot(Kind::Fire, p.seed, p.at, size, p.spin, [r * shown, g, bl, (a * (1.0 - t as f32 * 1.35)).clamp(0.004, 1.0)]);
        }
        Kind::Streak => {
            let back = add(p.at, p.go, -0.42);
            b.beam(Kind::Streak, p.seed, p.at, back, p.size, [[r, g, bl, a * fade.sqrt()]; 2]);
            b.dot(Kind::Glow, p.seed, mix(p.at, back, 0.4), size * 5.0, 0.0, [r, g, bl, a * fade * 0.7]);
        }
        Kind::Glow | Kind::Spark => b.dot(p.kind, p.seed, p.at, size, p.spin, [r, g, bl, a * fade * fade]),
        kind => b.dot(kind, p.seed, p.at, size, p.spin + t as f32 * 0.5, [r, g, bl, a * fade * near * (t as f32 * 12.0).min(1.0)]),
    }
}

/// The beam that blinds a missile, thin and flickering, and the blinded eye at its end.
fn laser(b: &mut Brush, j: &Seen, time: f64) {
    let Some((from, (at, left))) = j.look().laser.map(|p| j.on(p)).zip(j.beam) else { return };
    let a = left.sqrt() * (0.75 + 0.25 * (time * 5.0).sin() as f32);
    let thin = (long(sub(from, b.eye)) * 0.0022).clamp(0.025, 0.12);
    for (wide, tint) in [(thin * 3.2, [1.0, 0.10, 0.16, 0.45 * a]), (thin, [1.0, 0.72, 0.70, a])] {
        b.band(0, [(from, wide, tint), (at, wide, tint)].into_iter());
    }
    b.dot(Kind::Glow, 5, from, 0.7, 0.0, [1.0, 0.25, 0.25, a]);
    b.dot(Kind::Spark, 5, at, (2.4f64).max(long(sub(at, b.eye)) * 0.03), time as f32, [1.0, 0.55, 0.5, a]);
}

fn flames(b: &mut Brush, j: &Seen, time: f64) {
    if j.throttle < 0.03 {
        return;
    }
    let power = f64::from(j.throttle);
    let burner = if j.burner { 1.0f32 } else { 0.0 };
    let right = j.way([1.0, 0.0, 0.0]);
    let ([broad, flat], [far, knots]) = (j.look().flame, j.look().burn);
    let fast = (j.speed() / 20.0).min(1.0);
    let strong = if j.burner { 1.0 } else { 0.22 + 0.45 * j.throttle };
    for (n, t) in j.thrust.into_iter().flatten().enumerate() {
        let seed = j.id.wrapping_mul(2) + n as u32;
        let (x, root, back, up) = (t.root[0], j.on(t.root), j.way(t.back), j.way(t.up));
        let beat = 1.0 + 0.045 * (time * 2.9 + x * 9.0).sin() + 0.035 * (time * 6.7 + x * 3.0).sin();
        let length = if j.burner { (6.6 + 3.0 * fast) * far } else { 0.7 + 1.9 * power } * beat;
        let wide = if j.burner { 0.66 } else { 0.40 } * broad;
        // From behind a flame is a tunnel of light, from the side a tongue.
        let see = unit(sub(root, b.eye), back);
        let end_on = dot(see, back).abs();
        let side = (1.0 - end_on.powi(9)) as f32;
        let tongue = [burner, 0.0, 0.0, strong * side];
        b.beam(Kind::Flame, seed, add(root, back, -0.12), add(root, back, length), [wide, wide], [tongue; 2]);
        const DISCS: usize = 28;
        let deep = end_on.powi(6) as f32;
        for i in 0..DISCS {
            let i = if dot(see, back) < 0.0 { i } else { DISCS - 1 - i };
            let t = (i as f64 + 0.4) / DISCS as f64;
            let r = wide * (0.62 + 0.45 * (t * 5.0).min(1.0)) * (1.0 - t).powf(0.42);
            let a = strong * 0.36 * deep * (1.0 - t as f32).powf(0.7);
            if a < 0.01 {
                continue;
            }
            let c = [t as f32, burner, 0.0, a];
            b.plate(Kind::Disc, seed + i as u32, add(root, back, length * t), right.map(|v| v * r), up.map(|v| v * r * (flat + (1.0 - flat) * t)), c);
        }
        if j.burner {
            // The bright knots in it.
            let each = 5.0 / knots;
            for k in 0..knots as u32 {
                let k = f64::from(k) * each;
                let t = 0.07 + 0.125 * k;
                b.dot(Kind::Glow, 1, add(root, back, length * t), (0.42 - 0.05 * k) * broad.max(1.2) / 1.2, 0.0, [1.0, 0.86, 0.70, 0.75 - 0.13 * k as f32]);
            }
        }
        b.dot(Kind::Glow, 1, add(root, back, 0.25), 0.8 + 1.1 * f64::from(burner), 0.0, [1.0, 0.62, 0.26, 0.25 + 0.45 * burner]);
        if j.burner {
            b.dot(Kind::Glow, 1, add(root, back, length * 0.3), 5.4 * beat, 0.0, [1.0, 0.46, 0.14, 0.22]);
        }
    }
}

/// The cone of vapour a jet wears near the speed of sound, and the mist on its wings in a hard turn.
fn cone(b: &mut Brush, j: &Seen) {
    let speed = j.speed();
    if j.grounded {
        return;
    }
    let sonic = (-((speed - SOUND + 0.4) / 1.5).powi(2)).exp() as f32;
    if sonic > 0.02 {
        for (z, from, to, deep, a, seed) in [(0.2, 1.5, 6.2, 4.4, 0.85, 1u32), (-3.4, 1.3, 3.4, 2.6, 0.55, 2)] {
            const SIDES: usize = 18;
            let at = |i: usize, r: f64, z: f64| {
                let (s, c) = (i as f64 * std::f64::consts::TAU / SIDES as f64).sin_cos();
                j.on([c * r, AXIS + s * r * 0.86, z])
            };
            for i in 0..SIDES {
                let on = [i, i + 1].map(|i| i as f32 / SIDES as f32 * 6.0 - 3.0);
                b.piece(
                    Kind::Shell,
                    seed,
                    [at(i, from, z), at(i, to, z - deep), at(i + 1, to, z - deep), at(i + 1, from, z)],
                    [[on[0], 0.0], [on[0], 1.0], [on[1], 1.0], [on[1], 0.0]],
                    [[1.0, 1.0, 1.0, a * sonic]; 4],
                );
            }
        }
    }
    let pulls = (smooth(j.pull.abs().into(), 2.6, 7.0) * smooth(speed, 1.0, 2.0)) as f32;
    if pulls > 0.02 && !j.gear {
        for s in [1.0, -1.0] {
            for ([x, z, u, v], seed) in j.look().mist.into_iter().zip(11u32..) {
                let at = j.on([s * x, AXIS + 0.42, z]);
                b.plate(Kind::Puff, seed, at, j.way([u, 0.0, 0.0]), j.way([0.0, 0.18, v]), [1.0, 1.0, 1.0, 0.62 * pulls]);
            }
        }
    }
}

/// The lamps on its wing tips and tail.
fn lights(b: &mut Brush, j: &Seen, time: f64) {
    let ([wing, fin], right) = (j.look().lamps, |[x, y, z]: P| [-x, y, z]);
    let beat = (time / 26.0).fract();
    let flash = if beat < 0.06 || (0.12..0.18).contains(&beat) { 1.0 } else { 0.0 };
    for (at, c, a) in [
        (wing, [1.0, 0.12, 0.10], 0.55),
        (right(wing), [0.10, 1.0, 0.25], 0.55),
        (fin, [1.0, 1.0, 1.0], flash),
        (right(fin), [1.0, 1.0, 1.0], flash),
    ] {
        let at = j.on(at);
        let far = long(sub(at, b.eye));
        b.dot(Kind::Glow, 7, at, (0.30f64).max(far * 0.007), 0.0, [c[0], c[1], c[2], a]);
    }
}

/// Its shadow on the ground, fainter the higher it is. On land that stands nearer it does so as well,
/// and is as much smaller: it looks the same.
fn shade(b: &mut Brush, j: &Seen, room: Option<land::Room>) {
    let Some((ground, _)) = j.under else { return };
    let above = j.at[1] - ground;
    if !(-0.6..120.0).contains(&above) {
        return;
    }
    let a = (0.50 * (1.0 - above / 120.0).powf(1.4)) as f32;
    let nose = j.way([0.0, 0.0, 1.0]);
    let way = unit([nose[0], 0.0, nose[2]], [0.0, 0.0, 1.0]);
    let side = [way[2], 0.0, -way[0]];
    let flat = j.way([1.0, 0.0, 0.0]);
    let wing = flat[0].hypot(flat[2]).max(0.2);
    let soft = 1.0 + above.max(0.0) / 60.0;
    let eye = b.eye;
    let part = room.map_or(1.0, |r| r.on_top(sub([j.at[0], ground, j.at[2]], eye)));
    let at = |z: f64| add(eye, sub(add([j.at[0], ground + 0.07 + above.max(0.0) * 0.004, j.at[2]], way, z), eye), part);
    for ([z, u, v], (wing, a)) in j.look().shadow.into_iter().zip([(1.0, a), (wing, a * 0.8), (wing, a * 0.6)]) {
        let u = u * wing;
        b.plate(Kind::Shade, 1, at(z), side.map(|v| v * u * soft * part), way.map(|w| w * v * soft * part), [0.0, 0.0, 0.0, a]);
    }
}

/// The air itself: specks that stand still in it, drawn out by the speed.
fn streaks(b: &mut Brush, pace: P) {
    let speed = long(pace);
    let strong = smooth(speed, 4.0, 18.0) as f32;
    if strong < 0.02 {
        return;
    }
    const CELL: f64 = 15.0;
    let way = pace.map(|v| v / speed);
    let half = way.map(|v| v * (speed * 0.21).min(7.5));
    // Seen looking back as well as ahead.
    let on = if dot(b.ahead, way) < 0.0 { -1.0 } else { 1.0 };
    let mid = add(b.eye, way, 46.0 * on);
    let from = mid.map(|v| ((v - 62.0) / CELL).floor() as i32);
    let to = mid.map(|v| ((v + 62.0) / CELL).floor() as i32);
    for x in from[0]..=to[0] {
        for y in from[1]..=to[1] {
            for z in from[2]..=to[2] {
                if dice(x, y, z, 1) > 0.62 {
                    continue;
                }
                let at: P = [(x, 2), (y, 3), (z, 4)].map(|(c, n)| (f64::from(c) + f64::from(dice(x, y, z, n))) * CELL);
                let off = sub(at, b.eye);
                let along = dot(off, way);
                let out = long(add(off, way, -along));
                let along = along * on;
                // Not into the jet, which is straight ahead, nor into the eye.
                let shown = smooth(out, 5.0, 9.0) * (1.0 - smooth(out, 26.0, 44.0)) * (1.0 - smooth(along, 70.0, 105.0)) * smooth(along, -12.0, 4.0);
                if shown < 0.01 {
                    continue;
                }
                let wide = 0.022 + 0.0011 * long(off);
                let a = strong * 0.62 * shown as f32 * (0.4 + 0.6 * dice(x, y, z, 5));
                b.beam(Kind::Streak, 0, sub(at, half), add(at, half, 1.0), [wide, wide], [[1.0, 1.0, 1.0, a]; 2]);
            }
        }
    }
}

/// Clouds that stand in the sky over the land, to be flown past and through.
fn clouds(b: &mut Brush, pace: P) {
    const CELL: P = [250.0, 120.0, 250.0];
    const SEES: f64 = 1050.0;
    const PUFFS: u32 = 9;
    let fast = smooth(long(pace), 1.5, 8.0) as f32;
    let eye = b.eye;
    if eye[1] < 170.0 || fast < 0.02 {
        return;
    }
    let reach = |i: usize| if i == 1 { 230.0 } else { SEES };
    let from: [i32; 3] = std::array::from_fn(|i| ((eye[i] - reach(i)) / CELL[i]).floor() as i32);
    let to: [i32; 3] = std::array::from_fn(|i| ((eye[i] + reach(i)) / CELL[i]).floor() as i32);
    let mut found = Vec::new();
    for x in from[0]..=to[0] {
        for y in from[1].max(2)..=to[1] {
            for z in from[2]..=to[2] {
                if dice(x, y, z, 21) > 0.24 {
                    continue;
                }
                let at: P = [(x, 22), (y, 23), (z, 24)].map(|(c, n)| f64::from(c) + f64::from(dice(x, y, z, n)));
                let at: P = std::array::from_fn(|i| at[i] * CELL[i]);
                let off = sub(at, eye);
                let (far, ahead) = (long(off), dot(off, b.ahead));
                if far < SEES && ahead > -60.0 && at[1] > 262.0 {
                    found.push((ahead, far, at, [x, y, z]));
                }
            }
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, far, at, [x, y, z]) in found {
        let shown = (1.0 - smooth(far, SEES * 0.55, SEES)) as f32 * fast;
        // Long the way the wind has drawn it, flat below and heaped up in its middle.
        let (s, c) = (f64::from(dice(x, y, z, 25)) * 6.3).sin_cos();
        let big = 0.7 + 0.7 * f64::from(dice(x, y, z, 26));
        let mut puffs: Vec<_> = (0..PUFFS)
            .map(|n| {
                let r = |k| f64::from(dice(x, y, z, 30 + n * 4 + k)) * 2.0 - 1.0;
                let along = (f64::from(n) + 0.5) / f64::from(PUFFS) * 2.0 - 1.0;
                let heap = 1.0 - along * along;
                let size = (19.0 + 13.0 * heap + 6.0 * r(0)) * big;
                let (u, v) = (along * 58.0 * big, r(1) * 20.0 * big);
                let up = (heap * 9.0 + r(2) * 5.0) * big;
                let at = add(at, [u * c - v * s, up, u * s + v * c], 1.0);
                (dot(sub(at, eye), b.ahead), at, size, r(3) as f32, up / (14.0 * big), n)
            })
            .collect();
        puffs.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, at, size, turn, high, n) in puffs {
            // Through it: a flicker of white, not a wall.
            let near = smooth(long(sub(at, eye)), 3.0, size * 1.6) as f32;
            let seed = (dice(x, y, z, 70 + n) * 64.0) as u32;
            let lit = 0.90 + 0.10 * high.clamp(0.0, 1.0) as f32;
            b.dot(Kind::Cloud, seed, at, size, turn * 0.25, [lit * 0.985, lit * 0.995, lit.max(0.97), 0.50 * shown * (0.22 + 0.78 * near)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jet(z: f64, speed: f64) -> Seen {
        Seen { thrust: Craft::Raptor.thrust([0.0; 3]), id: 7, at: [0.0, 90.0, z], go: [0.0, 0.0, speed], throttle: 1.0, burner: true, under: Some((80.0, true)), ..Seen::default() }
    }
    fn brush(z: f64) -> Brush {
        Brush::new([0.0, 95.0, z - 15.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0])
    }

    #[test]
    fn a_long_fast_flight_stays_within_bounds_and_is_all_numbers() {
        let mut s = Show::default();
        let (mut z, mut most) = (0.0, 0);
        for n in 0..1800 {
            let speed = (f64::from(n) * 0.03).min(33.5);
            z += speed / 3.0;
            let j = Seen { pull: if n % 90 < 20 { 6.0 } else { 0.0 }, firing: n % 200 < 60, smoke: (n > 900).then_some(0xFF0000), ..jet(z, speed) };
            s.step(f64::from(n) / 3.0, &[j], &[]);
            if n == 1000 {
                s.blast([0.0, 80.0, z + 50.0], [0.0, 0.0, 20.0], 1.0);
            }
            let mut b = brush(z);
            s.paint(&mut b, &[j], &[], j.go, None);
            assert_eq!(b.bytes.len() % 96, 0);
            for v in b.bytes.chunks(24).flat_map(|c| c[..20].chunks(4)) {
                assert!(f32::from_le_bytes(v.try_into().unwrap()).is_finite());
            }
            most = most.max(b.corners() / 4);
        }
        assert!((200..3000).contains(&most), "{most} pieces");
        assert!(s.puffs.len() <= PUFFS && s.wakes[&7].knots.len() <= 280);
    }

    #[test]
    fn the_sound_barrier_leaves_one_ring_and_a_blast_burns_out() {
        let mut s = Show::default();
        let mut most = 0;
        for n in 0..40 {
            s.step(f64::from(n) * 0.5, &[jet(f64::from(n) * 8.0, 14.0 + f64::from(n) * 0.1)], &[]);
            most = most.max(s.rings.len());
        }
        assert_eq!(most, 1);
        // Slowed for a third of a second as it is held out of a dive, and on again.
        s.rings.clear();
        for n in 0..40 {
            s.step(20.0 + f64::from(n) * 0.5, &[jet(320.0 + f64::from(n) * 8.0, if n < 14 { 12.0 } else { 33.0 })], &[]);
        }
        assert!(s.rings.is_empty(), "no second bang for that");
        s.blast([0.0, 80.0, 0.0], [0.0; 3], 1.0);
        let lit = s.puffs.len();
        assert!((100..PUFFS).contains(&lit), "{lit}");
        for n in 80..800 {
            s.step(f64::from(n) * 0.5, &[], &[]);
        }
        assert!(s.puffs.is_empty() && s.rings.is_empty() && s.wakes.is_empty());
    }

    #[test]
    fn the_sr_71_lights_with_a_green_flash_and_the_others_do_not() {
        for craft in Craft::ALL {
            let mut s = Show::default();
            let mut green = 0;
            for n in 0..60 {
                let j = Seen { craft, thrust: craft.thrust([0.0; 3]), burner: n >= 20, ..jet(f64::from(n) * 3.0, 6.0) };
                s.step(f64::from(n) * 0.5, &[j], &[]);
                green = green.max(s.puffs.iter().filter(|p| p.kind == Kind::Glow && p.tint[1] > p.tint[0]).count());
                // Not again while it burns.
                assert!(n < 54 || s.puffs.iter().all(|p| p.kind != Kind::Glow));
            }
            assert_eq!(green > 0, craft == Craft::Blackbird, "{craft:?}: {green}");
        }
    }

    #[test]
    fn a_jump_in_time_clears_the_sky() {
        let mut s = Show::default();
        s.step(1.0, &[jet(0.0, 5.0)], &[]);
        s.blast([0.0; 3], [0.0; 3], 1.0);
        s.step(5000.0, &[], &[]);
        assert!(s.puffs.is_empty() && s.wakes.is_empty());
    }

    #[test]
    fn standing_still_shows_no_rushing_air() {
        let mut b = brush(0.0);
        streaks(&mut b, [0.0, 0.0, 1.0]);
        clouds(&mut b, [0.0, 0.0, 1.0]);
        assert_eq!(b.corners(), 0);
        streaks(&mut b, [0.0, 0.0, 33.0]);
        assert!((30..700).contains(&(b.corners() / 4)), "{}", b.corners() / 4);
    }
}
