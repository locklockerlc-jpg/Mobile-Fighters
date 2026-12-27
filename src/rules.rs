//! The flight model: plain Rust with no game types, so `cargo test` flies it without the game.
//! Every number here is this port's own tuning, not the original mod's.

use super::{
    craft::Craft,
    feel::{Feel, part},
    turn::Turn,
};

/// How the jet flies. Speeds are in blocks per tick: 1.0 is 20 blocks a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub name: &'static str,
    /// Top speed at full throttle, and with the afterburner.
    pub dry: f64,
    pub burner: f64,
    /// The same two at full stretch, if the mode has it: the burner's anywhere in the open, the
    /// other in the thin air above [`CEILING`].
    pub high: Option<[f64; 2]>,
    pub takeoff: f64,
    pub stall: f64,
    accel: f64,
    /// Speed traded for height, and lost in hard turns.
    gravity: f64,
    bleed: f64,
    /// Degrees a tick the nose turns at most, and the speed past which it turns less.
    pub turn: f32,
    pub corner: f64,
    /// Degrees a tick of a stick-held roll.
    pub roll: f32,
    /// However fast it goes, the nose still turns this much a tick.
    pub least: f32,
    /// The terrain radar flies the height at speeds the world does not load at. Without it the
    /// pilot does, and pays for mistakes.
    pub radar: bool,
    /// What the speed readout shows for 1.0.
    pub shown: f32,
    /// Its nose can leave its way far behind.
    pub loose: Option<Loose>,
    /// Speed its brake parachutes take in a tick, on top of the wheels' brakes.
    pub chutes: Option<f64>,
    /// Speed gained a tick with the burner beyond what it reaches down low: as that begins, and at
    /// the very top.
    rush: [f64; 2],
}

/// A jet whose nozzles point its nose where no wing could: with the stick held back and a hard pull
/// the nose comes round at once, while the jet itself goes on the way it went, broadside to the air
/// and braked by it. Up and back again that is a cobra; let go of on the way round, a turn on the spot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loose {
    /// Degrees a tick the nose turns then.
    turn: f32,
    /// How much of the way to the nose its path still comes round in a tick.
    grip: f64,
    /// How much of its speed the air takes in a tick, broadside.
    drag: f64,
}

/// The F-22's speed modes, in the order the button steps through them.
pub const MODES: [Tuning; 4] = [
    Tuning {
        name: "SLOW", dry: 0.9, burner: 1.3, high: None, takeoff: 0.5, stall: 0.35, accel: 0.02, gravity: 0.006,
        bleed: 0.0, turn: 10.0, corner: 9.0, roll: 26.0, least: 0.7, radar: false, shown: 72.0, loose: None, chutes: None, rush: EVEN,
    },
    Tuning {
        name: "FAST", dry: 2.4, burner: 3.6, high: None, takeoff: 0.9, stall: 0.6, accel: 0.03, gravity: 0.015,
        bleed: 0.0, turn: 10.0, corner: 9.0, roll: 28.0, least: 0.7, radar: false, shown: 72.0, loose: None, chutes: None, rush: EVEN,
    },
    REAL,
    Tuning { name: "REALISTIC + RADAR", least: 1.6, radar: true, ..REAL },
];
/// Heavy: climbs and turns cost it, and it turns wide when fast. With the burner it has more thrust
/// than weight, as the real one, and reaches that one's 2,412 km/h: 670 blocks a second.
const REAL: Tuning = Tuning {
    name: "REALISTIC", dry: 2.2, burner: 4.0, high: Some([24.0, 33.5]), takeoff: 1.1, stall: 0.75, accel: 0.022, gravity: 0.028,
    bleed: 0.0021, turn: 8.0, corner: 2.6, roll: 24.0, least: 3.5, radar: false, shown: 72.0, loose: None, chutes: None, rush: EVEN,
};

/// The Su-57's. A little slower everywhere, 2,135 km/h at the most, which is 593 blocks a second. It
/// lifts off and lands slower too, and turns harder, until it goes so fast that the F-22 turns inside
/// it. It pays more speed for its turns.
pub const FELON: [Tuning; 4] = [
    Tuning {
        name: "SLOW", dry: 0.85, burner: 1.25, high: None, takeoff: 0.44, stall: 0.28, accel: 0.02, gravity: 0.006,
        bleed: 0.0, turn: 12.0, corner: 9.0, roll: 29.0, least: 0.7, radar: false, shown: 72.0, loose: LOOSE, chutes: CHUTES, rush: EVEN,
    },
    Tuning {
        name: "FAST", dry: 2.25, burner: 3.4, high: None, takeoff: 0.8, stall: 0.5, accel: 0.028, gravity: 0.015,
        bleed: 0.0, turn: 12.5, corner: 9.0, roll: 31.0, least: 0.7, radar: false, shown: 72.0, loose: LOOSE, chutes: CHUTES, rush: EVEN,
    },
    HEAVY,
    Tuning { name: "REALISTIC + RADAR", least: 1.5, radar: true, ..HEAVY },
];
const HEAVY: Tuning = Tuning {
    name: "REALISTIC", dry: 2.1, burner: 3.8, high: Some([19.4, 29.65]), takeoff: 0.95, stall: 0.55, accel: 0.021, gravity: 0.028,
    bleed: 0.0027, turn: 10.5, corner: 2.2, roll: 27.0, least: 3.0, radar: false, shown: 72.0, loose: LOOSE, chutes: CHUTES, rush: EVEN,
};

/// The F-16's. The lightest: it gains speed the soonest and rolls the quickest, and with the burner
/// it goes 2,120 km/h at the most, 589 blocks a second. Without it, it is the slowest of the three up
/// high, with its one engine. It turns harder than the F-22 while it is slow, and loses less by it.
pub const FALCON: [Tuning; 4] = [
    Tuning {
        name: "SLOW", dry: 0.88, burner: 1.3, high: None, takeoff: 0.48, stall: 0.32, accel: 0.024, gravity: 0.006,
        bleed: 0.0, turn: 11.0, corner: 9.0, roll: 36.0, least: 0.7, radar: false, shown: 72.0, loose: None, chutes: None, rush: EVEN,
    },
    Tuning {
        name: "FAST", dry: 2.3, burner: 3.5, high: None, takeoff: 0.85, stall: 0.55, accel: 0.034, gravity: 0.015,
        bleed: 0.0, turn: 11.0, corner: 9.0, roll: 38.0, least: 0.7, radar: false, shown: 72.0, loose: None, chutes: None, rush: EVEN,
    },
    LIGHT,
    Tuning { name: "REALISTIC + RADAR", least: 1.6, radar: true, ..LIGHT },
];
const LIGHT: Tuning = Tuning {
    name: "REALISTIC", dry: 2.05, burner: 3.9, high: Some([14.0, 29.45]), takeoff: 1.0, stall: 0.68, accel: 0.026, gravity: 0.028,
    bleed: 0.0017, turn: 9.2, corner: 2.4, roll: 34.0, least: 3.2, radar: false, shown: 72.0, loose: None, chutes: None, rush: EVEN,
};

/// The SR-71's. By far the fastest, with the burner: 3,530 km/h, which is 980 blocks a second and more
/// than three times the speed of sound. It is long and heavy, so it needs the longest run, rolls the
/// slowest and turns the widest, and a turn costs it the most. Its engines draw the more air the
/// faster it goes: it gathers speed slowly at first and then harder and harder.
pub const BLACKBIRD: [Tuning; 4] = [
    Tuning {
        name: "SLOW", dry: 0.95, burner: 1.4, high: None, takeoff: 0.6, stall: 0.42, accel: 0.016, gravity: 0.006,
        bleed: 0.0, turn: 5.5, corner: 9.0, roll: 14.0, least: 0.5, radar: false, shown: 72.0, loose: None, chutes: CHUTES, rush: RAM,
    },
    Tuning {
        name: "FAST", dry: 2.6, burner: 4.4, high: None, takeoff: 1.05, stall: 0.72, accel: 0.026, gravity: 0.015,
        bleed: 0.0, turn: 5.5, corner: 9.0, roll: 15.0, least: 0.5, radar: false, shown: 72.0, loose: None, chutes: CHUTES, rush: RAM,
    },
    SWIFT,
    Tuning { name: "REALISTIC + RADAR", least: 1.0, radar: true, ..SWIFT },
];
const SWIFT: Tuning = Tuning {
    name: "REALISTIC", dry: 2.3, burner: 4.4, high: Some([15.3, 49.02]), takeoff: 1.3, stall: 0.9, accel: 0.017, gravity: 0.028,
    bleed: 0.0034, turn: 4.6, corner: 2.6, roll: 13.0, least: 1.8, radar: false, shown: 72.0, loose: None, chutes: CHUTES, rush: RAM,
};
const LOOSE: Option<Loose> = Some(Loose { turn: 17.0, grip: 0.02, drag: 0.05 });
const CHUTES: Option<f64> = Some(0.03);
/// Eight seconds to the top, and the ramjets', which take twelve, but to half as much again.
const EVEN: [f64; 2] = [0.19, 0.19];
const RAM: [f64; 2] = [0.08, 0.36];
/// Degrees the nose has to have come round in the last third of a second for the jet to begin to let
/// go and to do so altogether, so that a gentle turn on the way in to land is none; and the angle
/// to its way past which it does not take hold again by itself.
const WHIPS: [f32; 2] = [12.0, 30.0];
const HOLDS: f32 = 35.0;
/// Neither the air nor its climb brakes it further than to this much above the speed it takes off at.
const BRAKED: f64 = 1.05;
/// Of the speed it takes off at: slower on the ground than this it needs no parachutes.
const OPENS: f64 = 0.42;

/// The one the pilot starts in: the fastest.
pub const DEFAULT_MODE: u8 = 2;

pub fn tuning(craft: Craft, mode: u8) -> &'static Tuning {
    let modes = craft.frame().modes;
    modes.get(usize::from(mode)).unwrap_or(&modes[DEFAULT_MODE as usize])
}

impl Tuning {
    /// The same jet when it has let go of the air so far, from 0 to 1.
    fn freed(&self, by: f32) -> Self {
        let Some(l) = self.loose.filter(|_| by > 0.0) else { return *self };
        let turn = self.turn.max(l.turn);
        // It is the engines that turn it now, at any speed.
        let slow = self.takeoff * (1.0 - 0.6 * f64::from(by));
        Self { turn: self.turn + (turn - self.turn) * by, corner: self.corner.max(LOW_SPEED * f64::from(by)), takeoff: slow, ..*self }
    }

    /// The most it ever does, at full stretch if the mode has that.
    pub fn top(&self) -> f64 {
        self.high.map_or(self.burner, |h| h[1])
    }

    /// Nothing drives it faster than this, not even a dive.
    fn most(&self) -> f64 {
        self.top().max(33.5) + 0.5
    }
}

/// The stick as the jet reads it: `[side, forward]`. The way it is pushed most wins, so that a
/// thumb pushing up does not also roll, and one pushing sideways does not touch the throttle.
pub fn shape([side, forward]: [f32; 2]) -> [f32; 2] {
    let axis = |v: f32, other: f32| {
        let dead = 0.12 + 0.28 * other.abs().min(1.0);
        ((v.abs().min(1.0) - dead) / (1.0 - dead)).max(0.0).copysign(v)
    };
    [axis(side, forward), axis(forward, side)]
}

/// Sink the gear swallows whole, in blocks per tick.
pub const SAFE_SINK: f64 = 0.45;
/// A blow this hard, in blocks per tick lost at once, destroys the jet by itself.
pub const WRECK: f64 = 1.4;
/// Slower than this, a wing brushing a block is nothing.
pub const CRASH_SPEED: f64 = 0.8;
/// Full throttle in a second, and with the stick held up for so many ticks more, the afterburner.
const THROTTLE_STEP: f64 = 0.05;
const LIGHTS: f32 = 12.0;
/// How much more the burner gives than the dry engine, down low.
const BURNS: f64 = 2.0;
/// No jet goes faster than this near the ground.
pub const LOW_SPEED: f64 = 4.6;
/// Above every block of the overworld.
pub const CEILING: f64 = 330.0;
/// Speed lost a tick beyond [`LOW_SPEED`].
const HIGH_DRAG: f64 = 0.25;
const GRAVITY: f64 = 0.05;
/// How much of the way to the nose the path comes round in a tick, and at radar speeds.
const GRIP: f64 = 0.55;
const GRIP_FAST: f64 = 0.75;
/// Degrees a tick the nose wheel steers at most.
const STEERS: f32 = 3.6;
/// At full throttle, and so many times the speed it needs, the nose comes up by itself this far.
pub const ROTATES: f64 = 1.08;
pub const LIFTS: f32 = 9.0;
/// What the pilot asks for this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// The stick's forward and back: throttle up and down.
    pub throttle: f32,
    /// The stick's left (positive) and right: a roll in the air, steering on the ground.
    pub side: f32,
    pub mode: u8,
    /// Above [`CEILING`].
    pub high: bool,
    /// Nothing but sky above, so that the terrain radar can be trusted with top speed.
    pub open: bool,
    /// How far the finger has gone since the last tick, in degrees: right (positive) and down.
    /// Up pulls the nose up as the pilot sees it, sideways rolls.
    pub drag: [f32; 2],
    /// Where the pilot's hands have already turned the jet: yaw, pitch and roll. In the air it goes
    /// by this alone.
    pub held: Option<[f32; 3]>,
    /// The heading to steer to on the ground, in place of the drag.
    pub toward: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flight {
    pub craft: Craft,
    pub throttle: f64,
    pub speed: f64,
    pub yaw: f32,
    /// Positive looks down, as the game has it.
    pub pitch: f32,
    pub roll: f32,
    /// Sink built up while too slow to fly.
    pub fall: f64,
    /// The turn under way, in degrees a tick.
    pub turn: f32,
    pub feel: Feel,
    /// Where it is really going, a unit vector: the nose leads and the jet's weight follows.
    pub way: [f64; 3],
    /// On its wheels last tick.
    pub down: bool,
    /// The afterburner: lit by a push held on at full throttle, out when the stick is pulled back.
    pub burner: bool,
    /// The stick was let go at full throttle, so the next push lights it at once.
    pub armed: bool,
    /// Ticks of such a push so far.
    pub held_up: f32,
    pub mode: u8,
    /// It has let go of the air, how far, from 0 to 1, and how far the nose has just come round.
    pub free: bool,
    pub loose: f32,
    pub whip: f32,
    /// The brake parachutes are out.
    pub chutes: bool,
}

/// `degrees` brought to -180..180.
pub fn wrap(degrees: f32) -> f32 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

/// Unit vector the nose points along: yaw 0 is south (+z), positive pitch is down.
pub fn forward(yaw: f32, pitch: f32) -> [f64; 3] {
    let (y, p) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()]
}

impl Flight {
    /// One tick. Returns the displacement the jet wants, before collision.
    pub fn step(&mut self, c: Controls, grounded: bool) -> [f64; 3] {
        self.fly(c, grounded, 1.0)
    }

    /// `ticks` of flight, a part of one or a few. Returns how fast it wants to go then, in blocks
    /// a tick, before collision. The same time in many small steps or in one comes to much the same.
    pub fn fly(&mut self, c: Controls, grounded: bool, ticks: f32) -> [f64; 3] {
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        let dt = f64::from(ticks);
        // What goes a part `by` of its way in a tick goes this much in `ticks`.
        let some = |by: f64| 1.0 - (1.0 - by).powf(dt);
        self.mode = c.mode;
        let push = f64::from(finite(c.throttle).clamp(-1.0, 1.0));
        let side = finite(c.side).clamp(-1.0, 1.0);
        self.let_go(push, grounded, ticks);
        let t = &self.tuned(c.mode);
        // The engines stay up while they alone hold the nose.
        let least = if self.free { self.throttle.min(0.7) } else { 0.0 };
        self.throttle = (self.throttle + push * THROTTLE_STEP * dt).clamp(least, 1.0);
        if self.throttle < 1.0 {
            (self.burner, self.armed, self.held_up) = (false, false, 0.0);
        } else if push < 0.1 {
            (self.armed, self.held_up) = (true, 0.0);
        } else if push > 0.4 {
            self.held_up += ticks;
            self.burner |= self.armed || self.held_up >= LIGHTS;
        }
        let [dry, burner] = match t.high {
            Some(fast) if c.high => fast,
            Some([_, fast]) if c.open && !grounded => [t.dry, fast],
            _ => [t.dry, t.burner],
        };
        let target = if self.burner { burner } else { dry * self.throttle };
        // Speeding up is thrust, slowing down is drag; wheel brakes bite on the ground. A jet
        // faster than its mode allows (just switched to a slower one) is held back harder.
        let rate = match (target > self.speed, grounded) {
            (true, _) if target > t.burner => {
                let on = ((self.speed - t.burner) / (target - t.burner)).clamp(0.0, 1.0);
                t.rush[0] + (t.rush[1] - t.rush[0]) * on
            }
            (false, false) if self.speed > LOW_SPEED => HIGH_DRAG,
            (true, _) if self.burner => t.accel * BURNS,
            (true, _) => t.accel,
            (false, true) => 0.03,
            (false, false) if self.speed > burner => 0.05,
            (false, false) => 0.012,
        } * dt;
        // Broadside it is not pushed on the way it goes.
        let was = self.speed;
        let along = if self.loose > 0.0 { f64::from(self.astray()).to_radians().cos() } else { 1.0 };
        let rate = if target > self.speed { rate * along.max(0.0) } else { rate };
        self.speed += (target - self.speed).clamp(-rate, rate);
        self.chutes = t.chutes.is_some() && grounded && push < 0.1 && self.speed > 0.06 && (self.chutes || push < -0.4 && self.speed > t.takeoff * OPENS);
        if let Some(by) = t.chutes.filter(|_| self.chutes) {
            self.speed -= by * dt;
        }
        if !grounded {
            let climbs = if self.loose > 0.0 { self.way[1] } else { forward(self.yaw, self.pitch)[1] };
            self.speed -= climbs * t.gravity * dt;
            self.speed -= f64::from(self.turn.abs()) * t.bleed * self.speed * dt * f64::from(1.0 - self.loose);
        }
        if let Some(l) = t.loose.filter(|_| self.loose > 0.0) {
            let least = tuning(self.craft, self.mode).takeoff * BRAKED;
            let brakes = l.drag * (1.0 - along) * f64::from(self.loose) * self.speed * dt;
            self.speed = (self.speed - brakes).max(was.min(least));
        }
        self.speed = self.speed.clamp(0.0, (burner * 1.15).min(t.most()).max(self.speed.min(t.most())));

        let held = c.held.filter(|h| !grounded && h.iter().all(|v| v.is_finite()));
        let drag = c.drag.map(|v| finite(v).clamp(-180.0, 180.0));
        if grounded != self.down {
            // Off the ground, what is left of the pull goes on.
            let left = if grounded { 0.0 } else { (self.feel.asked[0] - self.pitch).min(0.0) };
            (self.feel, self.down) = (Feel { asked: [left, 0.0], ..Feel::default() }, grounded);
        }
        if grounded {
            // Nose wheel: the stick steers, and so does the finger, but only while rolling.
            let rolling = (self.speed * 4.0).min(1.0) as f32;
            self.feel.asked[1] = (self.feel.asked[1] + drag[0]).clamp(-60.0, 60.0);
            let mut steer = (self.feel.asked[1] * 0.15).clamp(-2.5, 2.5) * ticks;
            self.feel.asked[1] = self.feel.asked[1] * 0.96f32.powf(ticks) - steer * rolling;
            if let Some(to) = c.toward.filter(|v| v.is_finite()) {
                steer = (wrap(to - self.yaw) * some(0.3) as f32).clamp(-STEERS * ticks, STEERS * ticks);
            }
            self.yaw = wrap(self.yaw + (steer - side * 2.5 * ticks) * rolling);
            self.turn = 0.0;
            self.roll = wrap(self.roll) * 0.7f32.powf(ticks);
            // A pull up lifts the nose as soon as there is speed to fly, and at full throttle it
            // comes up by itself.
            self.feel.asked[0] = (self.feel.asked[0] + drag[1] * super::feel::PULL).clamp(-25.0, 5.0);
            let mut want = 0.0;
            if self.speed >= t.takeoff {
                want = self.feel.asked[0].min(0.0);
                if self.throttle > 0.55 && self.speed >= t.takeoff * ROTATES {
                    want = want.min(-LIFTS);
                    self.feel.asked[0] = self.feel.asked[0].min(want);
                }
            }
            self.pitch += (want - self.pitch).clamp(-2.0 * ticks, 2.0 * ticks);
        } else if let Some([yaw, pitch, roll]) = held {
            let was = Turn::new(self.yaw, self.pitch, self.roll);
            self.feel = Feel::default();
            (self.yaw, self.pitch, self.roll) = (wrap(yaw), pitch.clamp(-90.0, 90.0), wrap(roll));
            let turned = was.off(Turn::new(self.yaw, self.pitch, self.roll)) / ticks.max(0.05);
            self.turn = turned.min(super::feel::limits(t, self.speed)[0]);
        } else {
            let was = Turn::new(self.yaw, self.pitch, self.roll);
            self.feel.finger(drag, t, self.speed);
            let (now, turned) = self.feel.steer(was, t, self.speed, side, ticks);
            self.turn = turned;
            [self.yaw, self.pitch, self.roll] = now.angles(self.yaw);
        }

        // Too slow to hold height: the sink grows and the nose drops, until speed is back.
        if self.speed < t.stall && !grounded {
            self.fall = (self.fall + GRAVITY * (1.0 - self.speed / t.stall) * dt).min(2.5);
            if held.is_none() {
                self.pitch = sag(self.pitch, ticks);
            }
        } else {
            self.fall *= 0.8f64.powf(dt);
            if self.fall < 0.01 {
                self.fall = 0.0;
            }
        }
        // The jet slides on a little the way it was going, and bites as the wings pull it round.
        let nose = forward(self.yaw, self.pitch);
        let grip = if grounded || self.way == [0.0; 3] {
            1.0
        } else {
            let holds = if self.speed > LOW_SPEED { GRIP_FAST } else { GRIP };
            some(t.loose.map_or(holds, |l| holds + (l.grip - holds) * f64::from(self.loose)))
        };
        let f: [f64; 3] = std::array::from_fn(|i| self.way[i] + (nose[i] - self.way[i]) * grip);
        let long = f.iter().map(|v| v * v).sum::<f64>().sqrt();
        let f = if long > 1.0e-3 { f.map(|v| v / long) } else { nose };
        self.way = f;
        let mut v = [f[0] * self.speed, f[1] * self.speed - self.fall, f[2] * self.speed];
        if grounded && v[1] <= 0.0 {
            // Weight on wheels, so that it follows the ground.
            v[1] = -0.08;
            self.fall = 0.0;
        }
        v
    }

    pub fn stalling(&self) -> bool {
        self.speed < tuning(self.craft, self.mode).stall
    }

    /// How it flies in `mode` as it is now.
    pub fn tuned(&self, mode: u8) -> Tuning {
        tuning(self.craft, mode).freed(self.loose)
    }

    /// Degrees between its nose and the way it goes.
    pub fn astray(&self) -> f32 {
        if self.way == [0.0; 3] { 0.0 } else { super::aim::angle(self.way, forward(self.yaw, self.pitch)) }
    }

    /// Whether the nose leaves its way behind now: a hard pull with the stick held back starts it,
    /// and the stick let go of ends it.
    fn let_go(&mut self, push: f64, grounded: bool, ticks: f32) {
        self.whip += self.turn.abs() * ticks - self.whip * part(ticks, 6.0);
        let can = tuning(self.craft, self.mode).loose.is_some() && !grounded && push < -0.5 && self.speed < LOW_SPEED;
        self.free = can && if self.free { self.turn.abs() > 1.5 || self.astray() > HOLDS } else { self.whip > WHIPS[1] };
        let to = match can {
            true if self.free => 1.0,
            true => ((self.whip - WHIPS[0]) / (WHIPS[1] - WHIPS[0])).clamp(0.0, 1.0),
            false => 0.0,
        };
        self.loose = if to > self.loose { self.loose + (to - self.loose) * part(ticks, 1.2) } else { (self.loose - 0.14 * ticks).max(to) };
    }
}

/// The nose of a stalling jet, `ticks` later.
pub fn sag(pitch: f32, ticks: f32) -> f32 {
    (pitch + ticks).min(pitch.max(35.0))
}

/// How hard the jet struck something: its speed (`want`) along each axis that collision cut short
/// (`got`), however little of the tick was left by then. A landing's is softened by the gear.
pub fn impact(want: [f64; 3], got: [f64; 3]) -> f64 {
    let blocked = |axis: usize| if (want[axis] - got[axis]).abs() > 0.05 { want[axis].abs() } else { 0.0 };
    let wall = blocked(0).hypot(blocked(2));
    let floor = if want[1] < 0.0 { blocked(1) - SAFE_SINK } else { 0.0 };
    wall.max(floor)
}

/// How hard going into water by `want` is: only the way down counts, and the hull takes some.
pub fn splash(want: [f64; 3]) -> f64 {
    (-want[1] - SAFE_SINK).max(0.0)
}

/// What a blow costs of the hull's 100. Small ones cost nothing.
pub fn harm(impact: f64) -> f64 {
    if impact >= WRECK { 100.0 } else { (impact - 0.4).max(0.0) * 30.0 }
}

/// What a wing pays for catching on something at `speed`.
pub fn scrape(speed: f64) -> f64 {
    (speed * 9.0).min(40.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::feel::{PULL, SETTLES, TWIST};

    fn fly(f: &mut Flight, c: Controls, grounded: bool, ticks: u32) -> [f64; 3] {
        let mut at = [0.0; 3];
        for _ in 0..ticks {
            let v = f.step(c, grounded);
            (0..3).for_each(|i| at[i] += v[i]);
        }
        at
    }
    fn cruise(mode: u8) -> Flight {
        Flight { throttle: 1.0, speed: tuning(Craft::Raptor, mode).dry, mode, ..Default::default() }
    }
    const ALL: [u8; 4] = [0, 1, 2, 3];

    #[test]
    fn a_parked_jet_stays_put() {
        let mut f = Flight::default();
        let at = fly(&mut f, Controls { drag: [9.0, -4.0], ..Default::default() }, true, 200);
        assert_eq!((at[0], at[2], f.yaw, f.speed), (0.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn full_throttle_lifts_off_within_a_runway_in_every_mode() {
        for mode in ALL {
            let mut f = Flight::default();
            let up = Controls { throttle: 1.0, drag: [0.0, -1.0], mode, ..Default::default() };
            let mut run = 0.0;
            let lifted = (0..400).find(|_| {
                let v = f.step(up, true);
                run += v[2];
                v[1] > 0.0
            });
            println!("mode {mode}: {lifted:?} ticks, {run:.0} blocks");
            assert!(lifted.is_some_and(|t| t < 140) && run < 80.0, "{mode}: {lifted:?} {run}");
        }
    }

    #[test]
    fn many_small_steps_come_to_the_same_as_one() {
        for mode in ALL {
            for grounded in [true, false] {
                let c = Controls { throttle: 0.3, side: 0.4, mode, ..Default::default() };
                let start = Flight { throttle: 0.6, speed: tuning(Craft::Raptor, mode).takeoff * 0.9, mode, down: grounded, ..Default::default() };
                let (mut a, mut b) = (start, start);
                let (mut pa, mut pb) = ([0.0f64; 3], [0.0f64; 3]);
                for _ in 0..40 {
                    let v = a.fly(c, grounded, 1.0);
                    (0..3).for_each(|i| pa[i] += v[i]);
                    for _ in 0..6 {
                        let v = b.fly(c, grounded, 1.0 / 6.0);
                        (0..3).for_each(|i| pb[i] += v[i] / 6.0);
                    }
                }
                let long = pa.iter().map(|v| v * v).sum::<f64>().sqrt();
                let off = (0..3).map(|i| (pa[i] - pb[i]).powi(2)).sum::<f64>().sqrt();
                assert!((a.speed - b.speed).abs() < 0.03 && (a.throttle - b.throttle).abs() < 0.01, "{a:?} {b:?}");
                assert!(off < 1.0 + long * 0.12, "mode {mode} {grounded}: {off} of {long}");
            }
        }
    }

    #[test]
    fn at_full_throttle_it_takes_off_by_itself_and_at_low_throttle_it_stays_down() {
        for mode in ALL {
            let mut f = Flight::default();
            let c = Controls { throttle: 1.0, mode, ..Default::default() };
            let lifted = (0..400).find(|_| f.step(c, true)[1] > 0.0);
            assert!(lifted.is_some_and(|t| t < 140), "{mode} {lifted:?}");
            // Landing: the throttle is back, and it rolls out.
            let mut f = Flight { speed: tuning(Craft::Raptor, mode).takeoff * 1.4, throttle: 0.3, mode, down: true, ..Default::default() };
            let c = Controls { throttle: -1.0, mode, ..Default::default() };
            assert!((0..200).all(|_| f.step(c, true)[1] <= 0.0) && f.speed < 0.01, "{f:?}");
        }
    }

    #[test]
    fn on_the_ground_it_comes_round_to_a_heading() {
        for (from, to) in [(0.0, 60.0), (170.0, -170.0), (-20.0, -110.0)] {
            let mut f = Flight { yaw: from, speed: 0.3, throttle: 0.35, down: true, ..Default::default() };
            for _ in 0..60 {
                f.fly(Controls { toward: Some(to), ..Default::default() }, true, 1.0);
            }
            assert!(wrap(f.yaw - to).abs() < 1.0, "{from} {to}: {}", f.yaw);
            let mut still = Flight { yaw: from, down: true, ..Default::default() };
            still.fly(Controls { toward: Some(to), ..Default::default() }, true, 1.0);
            assert_eq!(still.yaw, from, "not while it stands");
        }
    }

    #[test]
    fn a_pull_on_the_runway_carries_on_into_the_climb() {
        for mode in ALL {
            let mut f = Flight { speed: tuning(Craft::Raptor, mode).takeoff * 1.1, throttle: 1.0, mode, ..Default::default() };
            let c = Controls { mode, ..Default::default() };
            f.step(Controls { drag: [0.0, -15.0], ..c }, true);
            fly(&mut f, c, false, 40);
            assert!((f.pitch + 15.0 * PULL).abs() < 3.0, "{f:?}");
        }
    }

    #[test]
    fn it_has_weight_the_path_follows_the_nose_and_catches_up() {
        for mode in ALL {
            let mut f = cruise(mode);
            fly(&mut f, Controls { mode, ..Default::default() }, false, 2);
            let c = Controls { drag: [0.0, -8.0], mode, ..Default::default() };
            let mut most = 0.0f64;
            for _ in 0..6 {
                let v = f.step(c, false);
                let nose = forward(f.yaw, f.pitch);
                let long = v.iter().map(|v| v * v).sum::<f64>().sqrt().max(1.0e-6);
                let near = (0..3).map(|i| nose[i] * v[i] / long).sum::<f64>().min(1.0);
                most = most.max(near.acos().to_degrees());
            }
            assert!((3.0..25.0).contains(&most), "mode {mode}: nose {most} degrees above the path");
            f.feel.asked = [0.0; 2];
            let v = fly(&mut f, Controls { mode, ..Default::default() }, false, 40);
            assert!(v[1] > 5.0);
            let nose = forward(f.yaw, f.pitch);
            assert!((0..3).all(|i| (nose[i] - f.way[i]).abs() < 0.03), "{f:?}");
        }
    }

    #[test]
    fn at_top_speed_it_still_loops_without_the_radar_and_turns_gently_with_it() {
        let round = |mode| {
            let mut f = Flight { speed: 33.0, burner: true, armed: true, ..cruise(mode) };
            let c = Controls { drag: [0.0, -8.0], mode, open: true, ..Default::default() };
            fly(&mut f, c, false, 20);
            f.turn
        };
        assert!(round(2) > 1.6 && round(3) < round(2) * 0.6, "{} {}", round(2), round(3));
    }

    #[test]
    fn nearly_level_becomes_level() {
        let mut f = Flight { pitch: -2.0, roll: 5.0, speed: 33.0, burner: true, armed: true, ..cruise(2) };
        fly(&mut f, Controls { mode: 2, high: true, ..Default::default() }, false, 100);
        assert!(f.pitch.abs() < 0.1 && f.roll.abs() < 0.1, "{f:?}");
    }

    /// Drags the finger once, then lets the jet do it.
    fn drag(f: &mut Flight, by: [f32; 2], ticks: u32) -> [f64; 3] {
        let c = Controls { mode: f.mode, ..Default::default() };
        fly(f, Controls { drag: by, ..c }, false, 1);
        fly(f, c, false, ticks)
    }

    #[test]
    fn a_drag_up_pulls_up_that_far_and_stays_there() {
        for mode in ALL {
            let mut f = cruise(mode);
            drag(&mut f, [0.0, -20.0], 60);
            let at = f.pitch;
            assert!((at + 20.0 * PULL).abs() < 2.0 && f.yaw.abs() < 0.1 && f.roll.abs() < 0.1, "{f:?}");
            drag(&mut f, [0.0, 0.0], 60);
            assert!((f.pitch - at).abs() < 0.1 || f.stalling(), "{f:?}");
        }
    }

    #[test]
    fn pulling_on_loops_all_the_way_round_in_every_mode() {
        for mode in ALL {
            let mut f = cruise(mode);
            (f.burner, f.armed) = (true, true);
            let (mut round, mut over, mut last) = (0.0, false, Turn::default());
            let (mut top, mut y) = (0.0f64, 0.0);
            let ticks = (1..400).find(|_| {
                y += f.step(Controls { drag: [0.0, -8.0], mode, ..Default::default() }, false)[1];
                top = top.max(y);
                let now = Turn::new(f.yaw, f.pitch, f.roll);
                let nose = last.undo(now.apply([0.0, 0.0, 1.0]));
                round += nose[1].atan2(nose[2]).to_degrees();
                assert!(nose[0].abs() < 0.01, "straight over, no twist: {nose:?}");
                over |= now.apply([0.0, 1.0, 0.0])[1] < -0.95;
                last = now;
                round >= 360.0
            });
            println!("mode {mode}: a loop in {ticks:?} ticks, {top:.0} high");
            assert!(over && ticks.is_some_and(|t| t < 260), "{mode} {round}");
        }
    }

    #[test]
    fn a_drag_aside_banks_and_the_bank_brings_it_round() {
        for mode in ALL {
            let mut f = cruise(mode);
            drag(&mut f, [35.0, 0.0], 15);
            assert!((60.0..90.0).contains(&f.roll) && f.yaw > 5.0, "right: {f:?}");
            let (bank, yaw) = (f.roll, f.yaw);
            drag(&mut f, [0.0, 0.0], 20);
            assert!((f.roll - bank).abs() < 6.0 && f.yaw > yaw + 10.0 && f.pitch.abs() < 1.0, "it holds the bank: {f:?}");
            drag(&mut f, [-35.0, 0.0], 60);
            assert!(f.roll.abs() < 2.0, "and back level: {f:?}");
        }
    }

    #[test]
    fn it_flies_on_its_back_for_as_long_as_the_pilot_likes() {
        let mut f = cruise(1);
        drag(&mut f, [180.0 / TWIST, 0.0], 40);
        assert!(f.roll.abs() > 170.0, "{f:?}");
        let at = drag(&mut f, [0.0, 0.0], 100);
        assert!(f.roll.abs() > 165.0 && at[1].abs() < 5.0, "{f:?} {at:?}");
        let at = drag(&mut f, [0.0, -15.0], 20);
        assert!(at[1] < -2.0, "up to a pilot on their head is down: {at:?}");
    }

    #[test]
    fn the_stick_twists_round_and_round_and_stops_where_it_is_let_go() {
        for mode in ALL {
            let mut f = cruise(mode);
            let (mut last, mut turned) = (0.0, 0.0);
            for _ in 0..42 {
                f.step(Controls { side: 1.0, mode, ..Default::default() }, false);
                turned += wrap(f.roll - last);
                last = f.roll;
            }
            assert!(turned < -360.0, "left stick rolls left all round: {turned}");
            assert!(f.pitch.abs() < 1.0);
            fly(&mut f, Controls { mode, ..Default::default() }, false, 12);
            let at = f.roll;
            fly(&mut f, Controls { mode, ..Default::default() }, false, 10);
            assert!((f.roll - at).abs() < 1.5 || at.abs() < SETTLES, "{at} {f:?}");
        }
    }

    #[test]
    fn it_answers_at_once_and_does_not_lag_behind_the_finger() {
        let mut f = cruise(1);
        f.step(Controls { drag: [0.0, -10.0], mode: 1, ..Default::default() }, false);
        assert!(f.pitch < -4.0, "in the first tick: {f:?}");
        fly(&mut f, Controls { mode: 1, ..Default::default() }, false, 3);
        assert!(f.pitch < -10.0 * PULL * 0.85, "and all but there in a fifth of a second: {f:?}");
        for speed in [2.4, 33.0] {
            let mut f = Flight { speed, burner: true, armed: true, ..cruise(2) };
            let c = Controls { mode: 2, high: true, ..Default::default() };
            fly(&mut f, Controls { drag: [0.0, -40.0], ..c }, false, 20);
            fly(&mut f, c, false, 25);
            assert!(f.feel.rate[0].abs() < 0.2, "{f:?}");
        }
    }

    #[test]
    fn a_thumb_pushing_one_way_does_only_that() {
        assert_eq!(shape([0.0, 0.0]), [0.0, 0.0]);
        assert_eq!(shape([0.3, 0.95])[0], 0.0);
        assert_eq!(shape([-0.95, 0.3])[1], 0.0);
        assert_eq!(shape([0.0, 1.0]), [0.0, 1.0]);
        assert_eq!(shape([-1.0, 0.0]), [-1.0, 0.0]);
        let both = shape([0.7, -0.7]);
        assert!(both[0] > 0.3 && both[1] < -0.3);
    }

    #[test]
    fn the_afterburner_lights_when_the_stick_is_held_up_and_stays_lit_until_pulled_back() {
        let push = Controls { throttle: 1.0, mode: 1, ..Default::default() };
        let let_go = Controls { throttle: 0.0, ..push };
        let mut f = Flight { speed: 2.0, ..Default::default() };
        fly(&mut f, push, false, 24);
        assert!(f.throttle == 1.0 && !f.burner, "full throttle first: {f:?}");
        let mut brief = f;
        fly(&mut f, push, false, 12);
        assert!(f.burner, "and half a second later the rest: {f:?}");
        // Let go before that it cruises, and the next push lights it at once.
        fly(&mut brief, let_go, false, 100);
        assert!(!brief.burner && brief.throttle == 1.0);
        fly(&mut brief, push, false, 1);
        assert!(brief.burner);
        fly(&mut f, let_go, false, 100);
        assert!(f.burner && (f.speed - tuning(Craft::Raptor, 1).burner).abs() < 0.05, "{f:?}");
        fly(&mut f, Controls { throttle: -1.0, ..push }, false, 1);
        assert!(!f.burner);
    }

    #[test]
    fn realistic_leaps_off_the_runway_and_climbs_straight_up() {
        let mut f = Flight::default();
        let up = Controls { throttle: 1.0, mode: 2, open: true, ..Default::default() };
        let mut run = 0.0;
        let lifted = (0..200).find(|_| {
            let v = f.step(up, true);
            run += v[2];
            v[1] > 0.0
        });
        println!("off after {lifted:?} ticks and {run:.0} blocks");
        assert!(lifted.is_some_and(|t| t < 60) && f.burner);
        // Nose straight up, and it still gathers speed.
        let mut f = Flight { speed: 1.4, throttle: 1.0, burner: true, armed: true, mode: 2, ..Default::default() };
        let c = Controls { held: Some([0.0, -89.0, 0.0]), ..up };
        let from = f.speed;
        let at = fly(&mut f, c, false, 60);
        assert!(f.speed > from + 0.6 && at[1] > 90.0, "{f:?} {at:?}");
    }

    #[test]
    fn level_cruise_holds_height_at_each_modes_speed() {
        for mode in ALL {
            let mut f = cruise(mode);
            let at = fly(&mut f, Controls { mode, ..Default::default() }, false, 100);
            assert!(at[1].abs() < 0.01 && (f.speed - tuning(Craft::Raptor, mode).dry).abs() < 0.01);
        }
        let mut f = cruise(2);
        f.speed = 4.0;
        fly(&mut f, Controls { mode: 0, ..Default::default() }, false, 100);
        assert!(f.speed <= tuning(Craft::Raptor, 0).burner + 0.01, "slow mode slows a fast jet: {f:?}");
    }

    #[test]
    fn only_realistic_loses_speed_in_a_hard_turn_and_turns_wide_when_fast() {
        let turn = |mode, speed| {
            let mut f = Flight { speed, burner: true, armed: true, ..cruise(mode) };
            let c = Controls { drag: [0.0, -20.0], mode, ..Default::default() };
            f.roll = 85.0;
            for _ in 0..40 {
                f.step(c, false);
            }
            (f.turn, f.speed)
        };
        let (fast, real) = (turn(1, 3.6), turn(2, 4.0));
        assert!((fast.1 - 3.6).abs() < 0.05, "{fast:?}");
        assert!(real.1 < 3.95 && real.0 < fast.0 * 0.75 && fast.0 > 6.0, "{real:?} {fast:?}");
    }

    #[test]
    fn an_idle_jet_stalls_sinks_and_recovers_with_power() {
        for mode in ALL {
            let mut f = Flight { speed: tuning(Craft::Raptor, mode).stall * 1.1, ..Default::default() };
            let at = fly(&mut f, Controls { mode, ..Default::default() }, false, 120);
            assert!(at[1] < -4.0, "sank {}", at[1]);
            fly(&mut f, Controls { throttle: 1.0, mode, ..Default::default() }, false, 200);
            assert!(!f.stalling() && f.fall == 0.0 && f.pitch < 36.0, "{f:?}");
            drag(&mut f, [0.0, -30.0], 60);
            assert!(f.pitch < 10.0, "and pulls out: {f:?}");
        }
    }

    #[test]
    fn realistic_reaches_670_blocks_a_second_and_slows_again() {
        let mut f = cruise(2);
        (f.burner, f.armed) = (true, true);
        let up = Controls { mode: 2, high: true, ..Default::default() };
        let ticks = (0..600).find(|_| f.step(up, false)[2] >= 33.4).expect("gets there");
        println!("{ticks} ticks");
        assert!(ticks < 260);
        let at = fly(&mut f, up, false, 20);
        assert!((at[2] - 670.0).abs() < 2.0, "blocks in a second: {at:?}");
        fly(&mut f, Controls { throttle: -1.0, ..up }, false, 200);
        assert!(f.speed < LOW_SPEED, "{f:?}");
        let mut open = Flight { burner: true, armed: true, ..cruise(2) };
        let c = Controls { mode: 2, open: true, ..Default::default() };
        fly(&mut open, c, false, 260);
        assert!((open.speed - 33.5).abs() < 0.1, "at any height: {open:?}");
        fly(&mut open, Controls { throttle: -1.0, ..c }, false, 10);
        fly(&mut open, Controls { throttle: 1.0, ..c }, false, 10);
        fly(&mut open, c, false, 420);
        assert!(open.speed < 2.3 && !open.burner, "without the burner it is slow down low: {open:?}");
        assert!(open.step(Controls { open: true, ..c }, true)[2] < 3.0);
        let mut low = Flight { burner: true, armed: true, ..cruise(2) };
        fly(&mut low, Controls { mode: 2, ..Default::default() }, false, 400);
        assert!(low.speed <= 4.01, "{low:?}");
        for mode in [0, 1] {
            let mut f = Flight { burner: true, armed: true, ..cruise(mode) };
            fly(&mut f, Controls { mode, high: true, ..Default::default() }, false, 400);
            assert!(f.speed <= LOW_SPEED);
        }
    }

    #[test]
    fn in_the_air_it_goes_where_the_pilots_client_turned_it_and_on_the_ground_it_does_not() {
        for mode in ALL {
            let mut f = cruise(mode);
            // A drag that came with it is in it already.
            let c = Controls { mode, held: Some([40.0, -20.0, 30.0]), drag: [50.0, 50.0], ..Default::default() };
            f.step(c, false);
            assert_eq!([f.yaw, f.pitch, f.roll], [40.0, -20.0, 30.0]);
            fly(&mut f, c, false, 12);
            let nose = forward(40.0, -20.0);
            assert!((0..3).all(|i| (f.way[i] - nose[i]).abs() < 0.03) && f.turn < 0.1, "{f:?}");
            fly(&mut f, Controls { held: None, drag: [0.0; 2], ..c }, false, 1);
            assert!((f.pitch + 20.0).abs() < 0.5, "and carries on when word of it stops: {f:?}");
            let mut f = Flight { speed: 0.4, mode, ..Default::default() };
            fly(&mut f, Controls { drag: [0.0; 2], ..c }, true, 3);
            assert!(f.yaw == 0.0 && f.roll == 0.0, "{f:?}");
        }
    }

    #[test]
    fn hostile_input_stays_finite() {
        let mut f = Flight { throttle: 1.0, speed: 2.0, ..Default::default() };
        let c = Controls { throttle: f32::NAN, side: f32::INFINITY, mode: 200, high: true, open: true, drag: [f32::NAN, f32::NEG_INFINITY], held: Some([f32::NAN; 3]), toward: Some(f32::NAN) };
        let at = fly(&mut f, c, false, 50);
        assert!(at.iter().all(|v| v.is_finite()) && f.yaw.is_finite() && f.pitch.is_finite() && f.roll.is_finite());
    }

    #[test]
    fn bumps_dent_and_only_real_crashes_destroy() {
        let harm = |want, got| harm(impact(want, got));
        assert_eq!(harm([0.0, -0.8, 1.2], [0.0, 0.0, 1.2]), 0.0, "a firm landing");
        assert_eq!(harm([0.0, -0.08, 0.4], [0.0; 3]), 0.0, "taxiing into a wall");
        let bump = harm([0.0, -1.3, 2.0], [0.0, 0.0, 2.0]);
        assert!(bump > 5.0 && bump < 30.0, "a belly flop: {bump}");
        assert!(harm([0.0, 0.0, 1.3], [0.0; 3]) < 35.0, "the slow mode flat into a wall");
        for part in [0.0, 0.7, 1.4, 2.3] {
            assert_eq!(harm([0.0, 0.0, 2.4], [0.0, 0.0, part]), 100.0, "wherever in the tick it was: {part}");
        }
        assert_eq!(harm([0.3, 0.0, 2.38], [0.0, 0.0, 2.38]), 0.0, "along a wall");
        assert_eq!(harm([0.0, -2.0, 1.2], [0.0, 0.0, 1.2]), 100.0, "a nosedive");
        assert!(scrape(2.4) < 25.0);
    }

    /// How many ticks from the finger to what is seen: the jet's own turn, then as it is drawn.
    #[test]
    fn a_flick_is_seen_within_a_few_ticks() {
        for mode in ALL {
            for (name, by, i) in [("pull", [0.0f32, -20.0f32], 0), ("roll", [30.0, 0.0], 1)] {
                let mut f = cruise(mode);
                let full = [20.0 * PULL, 30.0 * TWIST][i];
                let (mut seen, mut half, mut most) = (0.0f32, 0, 0);
                for t in 1..80 {
                    let d = if t == 1 { by } else { [0.0; 2] };
                    f.step(Controls { drag: d, mode, ..Default::default() }, false);
                    let is = [-f.pitch, f.roll][i];
                    seen += (is - seen) * 0.62;
                    if half == 0 && seen > full * 0.5 { half = t }
                    if most == 0 && seen > full * 0.85 { most = t }
                }
                assert!(half <= 5 && most <= 8, "mode {mode} {name}: {half} {most}");
                println!("FEEL mode {mode} {name}: half in {half}, most in {most} ticks");
            }
        }
    }

    #[test]
    fn brake_parachutes_halve_the_run_and_only_the_su_57_has_them() {
        let runs = |craft: Craft, mode: u8| -> (f64, bool) {
            let mut f = Flight { craft, speed: tuning(craft, mode).takeoff, mode, down: true, ..Default::default() };
            let (mut far, mut open) = (0.0, false);
            for _ in 0..400 {
                f.step(Controls { throttle: -1.0, mode, ..Default::default() }, true);
                far += f.speed;
                open |= f.chutes;
            }
            assert!(f.speed < 0.01 && !f.chutes, "let go of when it stands: {f:?}");
            (far, open)
        };
        for mode in 0..4 {
            let ((us, off), (them, out)) = (runs(Craft::Raptor, mode), runs(Craft::Felon, mode));
            println!("{mode}: F-22 {us:.1} blocks, Su-57 {them:.1}");
            assert!(!off && out && them < us * 0.65, "{mode}: {us} {them}");
        }
        // Gone with the stick forward again, and never out in the air.
        let mut f = Flight { craft: Craft::Felon, speed: 0.8, mode: 1, down: true, ..Default::default() };
        f.step(Controls { throttle: -1.0, mode: 1, ..Default::default() }, true);
        assert!(f.chutes);
        f.step(Controls { throttle: 1.0, mode: 1, ..Default::default() }, true);
        assert!(!f.chutes);
        f.step(Controls { throttle: -1.0, mode: 1, ..Default::default() }, false);
        assert!(!f.chutes);
    }

    #[test]
    fn the_su_57_is_slower_and_turns_harder_until_it_is_very_fast() {
        for mode in 0..4 {
            let (us, them) = (tuning(Craft::Raptor, mode), tuning(Craft::Felon, mode));
            assert!(them.dry < us.dry && them.burner < us.burner && them.takeoff < us.takeoff && them.turn > us.turn && them.roll > us.roll);
            assert_eq!(us.radar, them.radar);
        }
        let top = |c| tuning(c, 2).high.unwrap()[1] * 20.0 * 3.6;
        println!("{:.0} and {:.0} km/h", top(Craft::Raptor), top(Craft::Felon));
        assert!((top(Craft::Felon) - 2135.0).abs() < 5.0);
    }

    #[test]
    fn the_sr_71_goes_the_fastest_by_far_and_turns_the_widest() {
        let top = tuning(Craft::Blackbird, 2).top() * 20.0 * 3.6;
        println!("{top:.0} km/h, {:.0} blocks a second", top / 3.6);
        assert!((top - 3530.0).abs() < 5.0);
        for mode in 0..4 {
            let us = tuning(Craft::Blackbird, mode);
            for other in [Craft::Raptor, Craft::Felon, Craft::Falcon] {
                let them = tuning(other, mode);
                assert!(us.top() > them.top() && us.takeoff > them.takeoff && us.stall > them.stall && us.roll < them.roll && us.accel < them.accel);
                assert!(us.turn < them.turn * 0.65 && us.least < them.least && us.bleed >= them.bleed);
                assert_eq!(us.radar, them.radar);
            }
        }
        // It gathers speed slowly at first, and is ahead of the F-22 in the end.
        let runs = |craft| {
            let mut f = Flight { craft, throttle: 1.0, speed: 2.2, burner: true, armed: true, mode: 2, ..Default::default() };
            let c = Controls { mode: 2, open: true, ..Default::default() };
            (0..400).map(|_| f.step(c, false)[2]).collect::<Vec<_>>()
        };
        let (us, them) = (runs(Craft::Raptor), runs(Craft::Blackbird));
        let passes = (0..400).find(|n| them[*n] > us[*n]).unwrap();
        let there = them.iter().position(|v| *v > 48.9).unwrap();
        println!("as fast as the F-22 after {passes} ticks, at the top after {there}");
        assert!(them[40] < us[40] * 0.7 && (120..220).contains(&passes) && (220..300).contains(&there));
        assert!(them.iter().all(|v| *v <= 49.03));
        // From there it comes down to a speed to land at.
        let mut f = Flight { craft: Craft::Blackbird, throttle: 1.0, speed: 49.0, burner: true, armed: true, mode: 2, ..Default::default() };
        fly(&mut f, Controls { throttle: -1.0, mode: 2, open: true, ..Default::default() }, false, 260);
        assert!(f.speed < LOW_SPEED, "{f:?}");
    }

    #[test]
    fn every_jet_lifts_off_within_a_runway_and_stands_again_on_one() {
        for craft in Craft::ALL {
            for mode in 0..4 {
                let c = |throttle| Controls { throttle, mode, ..Default::default() };
                let mut f = Flight { craft, mode, down: true, ..Default::default() };
                let mut run = 0.0;
                while f.speed < f.tuned(mode).takeoff * ROTATES {
                    run += f.step(c(1.0), true)[2];
                    assert!(run < 120.0, "{craft:?} {mode}: {f:?}");
                }
                let mut f = Flight { craft, mode, down: true, speed: f.speed, ..Default::default() };
                let mut stops = 0.0;
                while f.speed > 0.01 {
                    stops += f.step(c(-1.0), true)[2];
                    assert!(stops < 120.0, "{craft:?} {mode}: {f:?}");
                }
                println!("{craft:?} {mode}: up after {run:.0} blocks, stands after {stops:.0}");
            }
        }
    }
}
