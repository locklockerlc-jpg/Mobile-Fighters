//! What the pilot's hands do to a jet in the air. The pilot's own client runs this at every frame,
//! so that the jet moves under the finger and waits for no tick and no server; the server runs it
//! for a jet nobody steers. The same time in many small steps or in one comes to the same.

use super::{rules::Tuning, turn::Turn};

/// Degrees of pull and of roll for one of the finger's.
pub const PULL: f32 = 1.6;
pub const TWIST: f32 = 2.4;
/// Ticks for the jet to make most of what is asked good: 25 thousandths of a second. Just enough
/// to round off the steps a finger comes in.
const EASE: f32 = 0.5;
/// The same for a stick pushed over and let go, and how much of the full roll it asks for.
const STICK_EASE: f32 = 0.7;
const STICK: f32 = 0.75;
/// Ticks of turning a finger can ask for ahead, pull and roll: more would be lag.
const AHEAD: [f32; 2] = [5.0, 8.0];
/// How much of the hardest pull a jet on its side turns with by itself.
const BANKED: f32 = 0.42;
/// Banked less than this with nobody rolling it, the jet brings its wings level.
pub const SETTLES: f32 = 6.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feel {
    /// What is still to do of the finger's pull and roll, in degrees.
    pub asked: [f32; 2],
    /// The roll the stick holds, and the pull and roll last made, in degrees a tick.
    pub stick: f32,
    pub rate: [f32; 2],
}

/// How much of the way something that takes `ease` ticks goes in `ticks`.
pub fn part(ticks: f32, ease: f32) -> f32 {
    1.0 - (-ticks / ease).exp()
}

/// The most it pulls and rolls at `speed`, in degrees a tick.
pub fn limits(t: &Tuning, speed: f64) -> [f32; 2] {
    let most = t.turn * (t.corner / speed.max(0.1)).min(1.0) as f32;
    [most.max(t.least), t.roll]
}

impl Feel {
    /// Takes in how far the finger went, in degrees: right and down.
    pub fn finger(&mut self, drag: [f32; 2], t: &Tuning, speed: f64) {
        let by = [drag[1] * PULL, drag[0] * TWIST];
        let most = limits(t, speed);
        for i in 0..2 {
            let far = most[i] * AHEAD[i];
            self.asked[i] = (self.asked[i] + by[i]).clamp(-far, far);
        }
    }

    /// Turns the jet for `ticks`, with the stick held over to `side`. All of it as the pilot sees
    /// it, whichever way up: a pull held on is a loop. Gives where it points then, and how hard it
    /// turned, in degrees a tick.
    pub fn steer(&mut self, mut at: Turn, t: &Tuning, speed: f64, side: f32, ticks: f32) -> (Turn, f32) {
        if ticks <= 0.0 {
            return (at, 0.0);
        }
        let authority = (speed / t.takeoff).clamp(0.0, 1.0) as f32;
        let most = limits(t, speed);
        let steps = (ticks * 4.0).ceil().clamp(1.0, 32.0);
        let dt = ticks / steps;
        let (mut made, mut turned) = ([0.0f32; 2], 0.0);
        for _ in 0..steps as u32 {
            self.stick += (-side * most[1] * STICK * authority - self.stick) * part(dt, STICK_EASE);
            let held = [0.0, self.stick * dt];
            let by: [f32; 2] = std::array::from_fn(|i| {
                let far = most[i] * dt;
                let by = (self.asked[i] * part(dt, EASE)).clamp(-far, far) * authority;
                self.asked[i] -= by;
                (by + held[i]).clamp(-far, far)
            });
            (made[0], made[1]) = (made[0] + by[0], made[1] + by[1]);
            let (mut nose, mut roll) = (by[0], by[1]);
            let idle = side.abs() < 0.05 && self.stick.abs() < 0.5;
            let [_, pitch, bank] = at.angles(0.0);
            if idle && self.asked[1].abs() < 0.5 && bank.abs() < SETTLES && pitch.abs() < 60.0 {
                roll -= bank * part(dt, 12.0);
            }
            // As good as level is meant level, which counts at 670 blocks a second.
            if self.asked[0].abs() < 0.3 && by[0].abs() < 0.1 * dt && pitch.abs() < 3.0 && bank.abs() < 60.0 {
                nose -= pitch * part(dt, 20.0);
            }
            // A banked wing pulls the jet round, the more the steeper.
            let round = at.apply([1.0, 0.0, 0.0])[1] as f32 * most[0] * BANKED * authority * dt;
            turned += by[0].hypot(round);
            at = at.pull(nose, roll).head(round);
        }
        self.rate = made.map(|v| v / ticks);
        (at, turned / ticks)
    }
}
