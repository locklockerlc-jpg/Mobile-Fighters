//! The flight model: plain Rust with no game types, so `cargo test` flies it without the game.
//! Every number here is this port's own tuning, not the original mod's.

use super::{feel::Feel, turn::Turn};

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
}

/// The speed modes, in the order the button steps through them.
pub const MODES: [Tuning; 4] = [
    Tuning {
        name: "SLOW", dry: 0.9, burner: 1.3, high: None, takeoff: 0.5, stall: 0.35, accel: 0.02, gravity: 0.006,
        bleed: 0.0, turn: 10.0, corner: 9.0, roll: 26.0, least: 0.7, radar: false, shown: 72.0,
    },
    Tuning {
        name: "FAST", dry: 2.4, burner: 3.6, high: None, takeoff: 0.9, stall: 0.6, accel: 0.03, gravity: 0.015,
        bleed: 0.0, turn: 10.0, corner: 9.0, roll: 28.0, least: 0.7, radar: false, shown: 72.0,
    },
    REAL,
    Tuning { name: "REALISTIC + RADAR", least: 1.6, radar: true, ..REAL },
];
/// Heavy: slow to gather speed, climbs and turns cost it, and it turns wide when fast. With
/// the burner it reaches the real aircraft's 2,412 km/h: 670 blocks a second.
const REAL: Tuning = Tuning {
    name: "REALISTIC", dry: 2.2, burner: 4.0, high: Some([24.0, 33.5]), takeoff: 1.1, stall: 0.75, accel: 0.013, gravity: 0.028,
    bleed: 0.0015, turn: 8.0, corner: 2.6, roll: 24.0, least: 3.5, radar: false, shown: 72.0,
};
pub const DEFAULT_MODE: u8 = 1;

pub fn tuning(mode: u8) -> &'static Tuning {
    MODES.get(usize::from(mode)).unwrap_or(&MODES[DEFAULT_MODE as usize])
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
const THROTTLE_STEP: f64 = 0.025;
/// No jet goes faster than this near the ground.
pub const LOW_SPEED: f64 = 4.6;
const MAX_SPEED: f64 = 34.0;
/// Above every block of the overworld.
pub const CEILING: f64 = 330.0;
/// Speed gained and lost a tick beyond [`LOW_SPEED`]: about ten seconds to the top.
const HIGH_ACCEL: f64 = 0.16;
const HIGH_DRAG: f64 = 0.25;
const GRAVITY: f64 = 0.05;
/// How much of the way to the nose the path comes round in a tick, and at radar speeds.
const GRIP: f64 = 0.55;
const GRIP_FAST: f64 = 0.75;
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
    /// Where the pilot's own client has already turned the jet: yaw, pitch and roll. In the air it
    /// goes by this alone.
    pub held: Option<[f32; 3]>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flight {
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
    /// The afterburner: lit by a second push at full throttle, out when the stick is pulled back.
    pub burner: bool,
    /// The stick was let go at full throttle, so the next push lights it.
    pub armed: bool,
    pub mode: u8,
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
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        self.mode = c.mode;
        let t = tuning(c.mode);
        let push = f64::from(finite(c.throttle).clamp(-1.0, 1.0));
        let side = finite(c.side).clamp(-1.0, 1.0);
        self.throttle = (self.throttle + push * THROTTLE_STEP).clamp(0.0, 1.0);
        if self.throttle < 1.0 {
            (self.burner, self.armed) = (false, false);
        } else if push < 0.1 {
            self.armed = true;
        } else if self.armed && push > 0.4 {
            self.burner = true;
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
            (true, _) if target > t.burner => HIGH_ACCEL,
            (false, false) if self.speed > LOW_SPEED => HIGH_DRAG,
            (true, _) if self.burner => t.accel * 1.8,
            (true, _) => t.accel,
            (false, true) => 0.03,
            (false, false) if self.speed > burner => 0.05,
            (false, false) => 0.012,
        };
        self.speed += (target - self.speed).clamp(-rate, rate);
        if !grounded {
            self.speed -= forward(self.yaw, self.pitch)[1] * t.gravity;
            self.speed -= f64::from(self.turn.abs()) * t.bleed * self.speed;
        }
        self.speed = self.speed.clamp(0.0, (burner * 1.15).min(MAX_SPEED).max(self.speed.min(MAX_SPEED)));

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
            let steer = (self.feel.asked[1] * 0.15).clamp(-2.5, 2.5);
            self.feel.asked[1] = self.feel.asked[1] * 0.96 - steer * rolling;
            self.yaw = wrap(self.yaw + (steer - side * 2.5) * rolling);
            self.turn = 0.0;
            self.roll = wrap(self.roll) * 0.7;
            // A pull up lifts the nose as soon as there is speed to fly.
            self.feel.asked[0] = (self.feel.asked[0] + drag[1] * super::feel::PULL).clamp(-25.0, 5.0);
            let want = if self.speed >= t.takeoff { self.feel.asked[0].min(0.0) } else { 0.0 };
            self.pitch += (want - self.pitch).clamp(-2.0, 2.0);
        } else if let Some([yaw, pitch, roll]) = held {
            let was = Turn::new(self.yaw, self.pitch, self.roll);
            self.feel = Feel::default();
            (self.yaw, self.pitch, self.roll) = (wrap(yaw), pitch.clamp(-90.0, 90.0), wrap(roll));
            // Two ticks of the client's may come in one of the server's.
            let turned = was.off(Turn::new(self.yaw, self.pitch, self.roll));
            self.turn = turned.min(super::feel::limits(t, self.speed)[0]);
        } else {
            let was = Turn::new(self.yaw, self.pitch, self.roll);
            self.feel.finger(drag, t, self.speed);
            let (now, turned) = self.feel.steer(was, t, self.speed, side, 1.0);
            self.turn = turned;
            [self.yaw, self.pitch, self.roll] = now.angles(self.yaw);
        }

        // Too slow to hold height: the sink grows and the nose drops, until speed is back.
        if self.speed < t.stall && !grounded {
            self.fall = (self.fall + GRAVITY * (1.0 - self.speed / t.stall)).min(2.5);
            if held.is_none() {
                self.pitch = sag(self.pitch, 1.0);
            }
        } else {
            self.fall *= 0.8;
            if self.fall < 0.01 {
                self.fall = 0.0;
            }
        }
        // The jet slides on a little the way it was going, and bites as the wings pull it round.
        let nose = forward(self.yaw, self.pitch);
        let grip = if grounded || self.way == [0.0; 3] {
            1.0
        } else if self.speed > LOW_SPEED {
            GRIP_FAST
        } else {
            GRIP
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
        self.speed < tuning(self.mode).stall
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
        Flight { throttle: 1.0, speed: tuning(mode).dry, mode, ..Default::default() }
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
    fn a_pull_on_the_runway_carries_on_into_the_climb() {
        for mode in ALL {
            let mut f = Flight { speed: tuning(mode).takeoff * 1.1, throttle: 1.0, mode, ..Default::default() };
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
    fn the_afterburner_takes_a_second_push_and_stays_lit_until_pulled_back() {
        let push = Controls { throttle: 1.0, mode: 1, ..Default::default() };
        let let_go = Controls { throttle: 0.0, ..push };
        let mut f = Flight { speed: 2.0, ..Default::default() };
        fly(&mut f, push, false, 80);
        assert!(f.throttle == 1.0 && !f.burner, "one push stops at full: {f:?}");
        fly(&mut f, let_go, false, 3);
        fly(&mut f, push, false, 1);
        assert!(f.burner);
        fly(&mut f, let_go, false, 100);
        assert!(f.burner && (f.speed - tuning(1).burner).abs() < 0.05, "{f:?}");
        fly(&mut f, Controls { throttle: -1.0, ..push }, false, 1);
        assert!(!f.burner);
    }

    #[test]
    fn level_cruise_holds_height_at_each_modes_speed() {
        for mode in ALL {
            let mut f = cruise(mode);
            let at = fly(&mut f, Controls { mode, ..Default::default() }, false, 100);
            assert!(at[1].abs() < 0.01 && (f.speed - tuning(mode).dry).abs() < 0.01);
        }
        let mut f = cruise(2);
        f.speed = 4.0;
        fly(&mut f, Controls { mode: 0, ..Default::default() }, false, 100);
        assert!(f.speed <= tuning(0).burner + 0.01, "slow mode slows a fast jet: {f:?}");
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
            let mut f = Flight { speed: tuning(mode).stall * 1.1, ..Default::default() };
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
        fly(&mut open, Controls { throttle: 1.0, ..c }, false, 420);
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
        let c = Controls { throttle: f32::NAN, side: f32::INFINITY, mode: 200, high: true, open: true, drag: [f32::NAN, f32::NEG_INFINITY], held: Some([f32::NAN; 3]) };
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
}
