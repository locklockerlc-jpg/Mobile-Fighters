//! Easy flying: the pilot looks where they want to go, and the look goes with the finger at once,
//! as it does on foot. The jet banks and comes round after it by itself, levels its wings, and
//! rolls upright at the top of a loop. No game types.

use super::{
    feel::{limits, part},
    rules::Tuning,
    turn::Turn,
};

/// Degrees of look for one of the finger's.
pub const LOOKS: f32 = 1.35;
/// Ticks for the nose to come most of the way, and for its turn to build up. The nose gives weight,
/// the look does not wait for it.
const COMES: f32 = 2.3;
const BUILDS: f32 = 0.7;
/// Degrees of bank for one the nose has to go aside, the most of it, and ticks to roll into it.
const BANKS: f64 = 2.9;
const STEEP: f64 = 78.0;
const ROLLS: f32 = 1.3;
/// The look never gets further from the nose than this.
const ASTERN: f64 = 125.0;
/// The stick rolls with so much of the hardest roll. Let go past [`GOES_ON`] degrees, the roll is
/// finished; before that it is taken back.
const TWISTS: f32 = 0.85;
const GOES_ON: f32 = 50.0;
/// Ticks without a pull before a jet on its back is rolled upright.
const CALM: f32 = 5.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aim {
    /// Where the pilot looks, and which way up.
    pub look: Turn,
    /// Where the nose is, as if the wings were level.
    pub nose: Turn,
    /// How the nose is turning, in degrees a tick.
    rate: [f64; 3],
    bank: f64,
    /// The stick's roll, on top of the bank, and how fast it goes.
    pub twist: f32,
    spin: f32,
    calm: f32,
}

impl Aim {
    /// A jet that points so, with the pilot looking ahead.
    pub fn from(jet: Turn, yaw: f32) -> Self {
        let [yaw, pitch, roll] = jet.angles(yaw);
        let nose = Turn::new(yaw, pitch, 0.0);
        // From its back it rolls the short way.
        Self { look: nose, nose, bank: f64::from(roll), calm: CALM, ..Self::default() }
    }

    /// How the jet itself points.
    pub fn jet(&self) -> Turn {
        self.nose.pull(0.0, self.bank as f32 + self.twist)
    }

    /// Takes in how far the finger went, in degrees: right and down.
    pub fn finger(&mut self, [right, down]: [f32; 2]) {
        if right == 0.0 && down == 0.0 {
            return;
        }
        // Near level it turns about the world's upright, so that the horizon stays level, and on
        // the way over the top about the pilot's own.
        let up = self.look.up();
        let world = ((up[1] - 0.25) / 0.35).clamp(0.0, 1.0);
        let axis = [up[0] * (1.0 - world), up[1] * (1.0 - world) + world, up[2] * (1.0 - world)];
        let long = axis.iter().map(|v| v * v).sum::<f64>().sqrt().max(1.0e-6);
        let about = Turn::round(axis.map(|v| v / long), f64::from(-right * LOOKS));
        self.look = self.look.within(about).pull(down * LOOKS, 0.0);
        if down.abs() > right.abs() * 0.3 {
            self.calm = 0.0;
        }
        let back = self.look.to(self.nose);
        let far = f64::from(angle(self.look.ahead(), self.nose.ahead()));
        if far > ASTERN {
            self.look = self.look.by(back.map(|v| v * (far - ASTERN) / far));
        }
    }

    /// Brings the jet round for `ticks` with the stick held over to `side`: where it points then,
    /// and how hard it turned, in degrees a tick.
    pub fn steer(&mut self, t: &Tuning, speed: f64, side: f32, ticks: f32) -> (Turn, f32) {
        if ticks <= 0.0 {
            return (self.jet(), 0.0);
        }
        let authority = (speed / t.takeoff).clamp(0.15, 1.0) as f32;
        let [most, roll] = limits(t, speed);
        let most = f64::from(most * authority);
        let steps = (ticks * 4.0).ceil().clamp(1.0, 32.0);
        let dt = ticks / steps;
        let mut turned = 0.0;
        for _ in 0..steps as u32 {
            self.level(dt);
            let off = self.nose.to(self.look);
            let want = off.map(|v| v / f64::from(COMES / authority));
            let long = want.iter().map(|v| v * v).sum::<f64>().sqrt();
            let within = if long > most { most / long } else { 1.0 };
            let builds = f64::from(part(dt, BUILDS));
            self.rate = std::array::from_fn(|i| self.rate[i] + (want[i] * within - self.rate[i]) * builds);
            self.nose = self.nose.by(self.rate.map(|v| v * f64::from(dt)));
            turned += self.rate[0].hypot(self.rate[1]) as f32 * dt;
            // The wing goes down on the side it has to go to, before the nose has got far.
            let bank = (-off[1] * BANKS).clamp(-STEEP, STEEP);
            let far = f64::from(roll * authority * dt);
            self.bank += ((bank - self.bank) * f64::from(part(dt, ROLLS))).clamp(-far, far);
            self.twist(side * authority, roll * TWISTS, dt);
        }
        (self.jet(), turned / ticks)
    }

    /// Brings the horizon level again. On its back it waits until the pilot has stopped pulling, so
    /// that a pull held on is a loop, and one let go at the top comes out the right way up.
    fn level(&mut self, dt: f32) {
        self.calm += dt;
        let ahead = self.look.ahead();
        let flat = ahead[0].hypot(ahead[2]) as f32;
        let bank = self.look.angles(0.0)[2];
        if bank.abs() < 0.01 || flat < 0.02 {
            return;
        }
        let strong = if self.look.up()[1] > 0.0 { 1.0 } else { ((self.calm - CALM) / 6.0).clamp(0.0, 1.0) };
        let by = (bank * part(dt, 5.0)).clamp(-9.0 * dt, 9.0 * dt) * strong * (flat * 3.0).min(1.0);
        self.look = self.look.pull(0.0, -by);
    }

    /// The stick's own roll: round and round while it is held, and tidily to the end after.
    fn twist(&mut self, side: f32, most: f32, dt: f32) {
        let want = if side.abs() > 0.05 {
            -side * most
        } else if self.twist != 0.0 {
            let on = |by: f32| (by / 360.0).ceil() * 360.0;
            let to = if self.spin >= 0.0 { on(self.twist - GOES_ON) } else { -on(-self.twist - GOES_ON) };
            let left = to - self.twist;
            if left.abs() < 0.6 && self.spin.abs() < 3.0 {
                (self.twist, self.spin) = (0.0, 0.0);
                return;
            }
            (left / 1.6).clamp(-most, most)
        } else {
            0.0
        };
        self.spin += (want - self.spin) * part(dt, 0.6);
        self.twist += self.spin * dt;
        // Whole turns done while the stick is held need no undoing.
        if self.twist.abs() >= 720.0 {
            self.twist -= 360.0_f32.copysign(self.twist);
        }
    }

    /// The nose falls by so many degrees: too slow to hold it up.
    pub fn droop(&mut self, by: f32) {
        let [yaw, pitch, _] = self.nose.angles(0.0);
        self.nose = Turn::new(yaw, super::rules::sag(pitch, by), 0.0);
    }

    /// On its wheels the jet points as they have it, and the look stays the pilot's.
    pub fn rests(&mut self, jet: Turn) {
        let [yaw, pitch, _] = jet.angles(0.0);
        *self = Self { look: self.look, nose: Turn::new(yaw, pitch, 0.0), calm: self.calm, ..Self::default() };
    }

    /// How hard the stick rolls it, -1 to 1, right wing down positive.
    pub fn spinning(&self, t: &Tuning) -> f32 {
        (self.spin / (t.roll * TWISTS)).clamp(-1.0, 1.0)
    }
}

/// Degrees between two unit vectors.
pub fn angle(a: [f64; 3], b: [f64; 3]) -> f32 {
    (0..3).map(|i| a[i] * b[i]).sum::<f64>().clamp(-1.0, 1.0).acos().to_degrees() as f32
}

#[cfg(test)]
mod tests {
    use super::super::{craft::Craft, rules::{self, MODES}};
    use super::*;

    fn tuning(mode: u8) -> &'static Tuning {
        rules::tuning(Craft::Raptor, mode)
    }
    fn start() -> Aim {
        Aim::from(Turn::new(20.0, 0.0, 0.0), 0.0)
    }
    /// Flies for `ticks` at sixty frames a second, dragging by `drag` a tick.
    fn fly(a: &mut Aim, mode: u8, drag: [f32; 2], side: f32, ticks: u32) -> Turn {
        let t = tuning(mode);
        let mut jet = a.jet();
        for _ in 0..ticks * 3 {
            a.finger(drag.map(|v| v / 3.0));
            jet = a.steer(t, t.dry, side, 1.0 / 3.0).0;
        }
        jet
    }

    #[test]
    fn the_look_goes_with_the_finger_at_once_and_the_jet_is_soon_there() {
        for mode in 0..MODES.len() as u8 {
            let mut a = start();
            a.finger([30.0 / LOOKS, 0.0]);
            let look = a.look.angles(0.0);
            assert!((look[0] - 50.0).abs() < 0.1 && look[2].abs() < 0.1, "{look:?}");
            let jet = fly(&mut a, mode, [0.0; 2], 0.0, 2).angles(0.0);
            assert!(jet[2] > 25.0, "it banks right in a tenth of a second: {jet:?}");
            let jet = fly(&mut a, mode, [0.0; 2], 0.0, 7).angles(0.0);
            assert!((jet[0] - 50.0).abs() < 5.0, "and points there in half of one: {jet:?}");
            let jet = fly(&mut a, mode, [0.0; 2], 0.0, 20).angles(0.0);
            assert!((jet[0] - 50.0).abs() < 0.3 && jet[1].abs() < 0.3 && jet[2].abs() < 1.0, "{jet:?}");
        }
    }

    #[test]
    fn a_pull_held_on_is_a_loop_and_let_go_at_the_top_it_rolls_upright() {
        let mut a = start();
        let (mut over, mut round, mut last) = (false, 0.0, a.jet());
        for _ in 0..60 {
            let jet = fly(&mut a, 1, [0.0, -6.0], 0.0, 1);
            round += angle(last.ahead(), jet.ahead());
            over |= jet.up()[1] < -0.9;
            last = jet;
        }
        assert!(over && round > 360.0, "{round}");
        let mut a = start();
        while a.look.up()[1] > -0.97 {
            fly(&mut a, 1, [0.0, -6.0], 0.0, 1);
        }
        let back = a.look.angles(0.0)[0];
        let jet = fly(&mut a, 1, [0.0; 2], 0.0, 60);
        let [yaw, _, roll] = jet.angles(0.0);
        assert!(roll.abs() < 2.0 && jet.up()[1] > 0.9, "upright again: {:?}", jet.angles(0.0));
        assert!((yaw - back + 180.0).rem_euclid(360.0) - 180.0 < 12.0, "and on its way back: {yaw} {back}");
    }

    #[test]
    fn a_push_of_the_stick_is_a_whole_roll_and_the_way_stays() {
        for (side, sign) in [(1.0, -1.0), (-1.0, 1.0)] {
            let mut a = start();
            let (mut turned, mut last) = (0.0f32, 0.0f32);
            for i in 0..40 {
                let jet = fly(&mut a, 1, [0.0; 2], if i < 6 { side } else { 0.0 }, 1);
                let [yaw, pitch, roll] = jet.angles(0.0);
                turned += (roll - last + 180.0).rem_euclid(360.0) - 180.0;
                last = roll;
                assert!((yaw - 20.0).abs() < 0.1 && pitch.abs() < 0.1);
            }
            assert!((turned - sign * 360.0).abs() < 2.0, "{turned}");
        }
        let mut a = start();
        fly(&mut a, 1, [0.0; 2], 1.0, 1);
        fly(&mut a, 1, [0.0; 2], 0.0, 20);
        assert!(a.twist == 0.0, "a touch is taken back: {a:?}");
    }

    #[test]
    fn it_leans_into_a_turn_held_on_and_the_horizon_stays_level() {
        let mut a = start();
        for _ in 0..30 {
            let jet = fly(&mut a, 1, [4.0, 0.0], 0.0, 1);
            assert!(a.look.angles(0.0)[2].abs() < 0.5, "{jet:?}");
        }
        let jet = a.jet().angles(0.0);
        assert!((30.0..80.0).contains(&jet[2]), "{jet:?}");
        // Looking steeply down too, as on foot.
        let mut a = start();
        a.finger([0.0, 30.0]);
        a.finger([40.0, 0.0]);
        assert!(a.look.angles(0.0)[2].abs() < 0.5);
    }

    #[test]
    fn a_wild_finger_does_no_harm() {
        let mut a = start();
        let mut dice = 7u32;
        for _ in 0..4000 {
            let mut roll = || {
                dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (dice >> 8) as f32 / (1 << 24) as f32 * 120.0 - 60.0
            };
            a.finger([roll(), roll()]);
            let side = roll() / 60.0;
            let (jet, turned) = a.steer(tuning(2), 2.0, side, 0.4);
            assert!(jet.0.iter().all(|v| v.is_finite()) && turned < 9.0);
            assert!(angle(a.look.ahead(), a.nose.ahead()) < 160.0);
        }
        fly(&mut a, 1, [0.0; 2], 0.0, 120);
        assert!(a.jet().angles(0.0)[2].abs() < 1.0 || a.look.ahead()[1].abs() > 0.99, "{:?}", a.jet().angles(0.0));
    }

    /// How soon a flick is seen: the look, then the bank, then the nose.
    #[test]
    fn feel_of_a_flick() {
        for mode in 0..MODES.len() as u8 {
            let t = tuning(mode);
            let mut a = start();
            a.finger([45.0 / LOOKS, 0.0]);
            let (mut bank, mut half, mut most) = (0, 0, 0);
            for f in 1..200 {
                let jet = a.steer(t, t.dry, 0.0, 1.0 / 3.0).0.angles(0.0);
                let ms = f * 50 / 3;
                if bank == 0 && jet[2] > 45.0 { bank = ms }
                if half == 0 && jet[0] > 42.5 { half = ms }
                if most == 0 && jet[0] > 60.0 { most = ms }
            }
            println!("FEEL mode {mode}: look 0 ms, banked 45 in {bank} ms, half round in {half} ms, nose there in {most} ms");
            assert!(bank <= 120 && half <= 250 && most <= 600, "{bank} {half} {most}");
        }
    }
}
