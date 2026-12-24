//! What a jet sounds like: loops that go with it, louder and higher as it works harder.
//! No game types.

/// What is heard of a jet this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    pub throttle: f32,
    pub burner: bool,
    /// Blocks a tick.
    pub speed: f32,
    /// How hard it turns, in degrees a tick.
    pub pull: f32,
    pub firing: bool,
    /// For a jet flying by: what its speed toward the listener makes of its pitch.
    pub shift: f32,
}

/// The loops of the jet this player sits in, all round them, and those of any other jet, which
/// come from where it is.
pub const OWN: [&str; 5] = ["cockpit_roar", "cockpit_whine", "cockpit_burner", "cockpit_wind", "cockpit_gun"];
pub const FAR: [&str; 3] = ["engine", "afterburner", "gun"];

/// Volume and pitch of each of [`OWN`].
pub fn own(h: Heard) -> [[f32; 2]; 5] {
    let t = h.throttle.clamp(0.0, 1.0);
    let on = (t * 12.0).min(1.0);
    let burn = f32::from(u8::from(h.burner));
    // Most of the rush comes early: 670 blocks a second is not ten times as loud as 60.
    let rush = 1.0 - (-h.speed.max(0.0) / 3.0).exp();
    let hard = (h.pull / 9.0).clamp(0.0, 1.0) * rush;
    [
        [on * (0.34 + 0.40 * t), 0.72 + 0.42 * t + 0.08 * burn],
        [on * (0.20 + 0.10 * t) * (1.0 - 0.45 * burn), 0.62 + 0.62 * t + 0.06 * burn],
        [burn * 0.80, 0.94 + 0.10 * rush],
        [0.42 * rush + 0.30 * hard, 0.80 + 0.35 * rush + 0.25 * hard],
        [f32::from(u8::from(h.firing)) * 0.85, 1.0],
    ]
}

/// Volume and pitch of each of [`FAR`].
pub fn far(h: Heard) -> [[f32; 2]; 3] {
    let t = h.throttle.clamp(0.0, 1.0);
    let on = (t * 12.0).min(1.0);
    let burn = f32::from(u8::from(h.burner));
    let shift = h.shift.clamp(0.6, 1.6);
    [
        [on * (0.45 + 0.45 * t), (0.75 + 0.35 * t) * shift],
        [burn, shift],
        [f32::from(u8::from(h.firing)), shift.sqrt()],
    ]
}

/// What going toward the listener at `closing` blocks a tick makes of a pitch.
pub fn doppler(closing: f64) -> f32 {
    (1.0 / (1.0 - (closing / 17.15).clamp(-0.6, 0.38))) as f32
}

/// One loop as it plays: it goes after what it should be, so that nothing jumps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Level {
    pub volume: f32,
    pub pitch: f32,
}

impl Level {
    pub fn follow(&mut self, [volume, pitch]: [f32; 2], quick: bool) {
        if self.volume < QUIET {
            self.pitch = pitch;
        }
        self.volume += (volume - self.volume) * if quick { 0.8 } else { 0.35 };
        self.pitch += (pitch - self.pitch) * 0.25;
        if volume <= 0.0 && self.volume < QUIET {
            self.volume = 0.0;
        }
    }
}
/// Quieter than this a loop is as good as over.
pub const QUIET: f32 = 0.012;

/// Sounds of the pilot's own that happen once. They are heard in the jet, however fast it goes:
/// played at a place in the world, they would be left behind in it.
pub const CUES: [&str; 12] = [
    "engine_start",
    "afterburner_ignite",
    "landing_gear",
    "sonic_boom",
    "missile_warning",
    "stall_warning",
    "flare_dispense",
    "cannon_empty",
    "weapon_select",
    "weapon_bay_open",
    "missile_launch",
    "impact",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jet_that_is_off_is_silent_and_one_at_work_is_loud() {
        assert!(own(Heard::default()).iter().all(|v| v[0] == 0.0));
        assert!(far(Heard { shift: 1.0, ..Heard::default() }).iter().all(|v| v[0] == 0.0));
        let at = |throttle, burner, speed| own(Heard { throttle, burner, speed, shift: 1.0, ..Heard::default() });
        let (idle, full, burn) = (at(0.1, false, 0.0), at(1.0, false, 2.4), at(1.0, true, 33.5));
        assert!(full[0][0] > idle[0][0] * 1.5 && full[1][1] > idle[1][1] * 1.4 && idle[2][0] == 0.0 && burn[2][0] > 0.5);
        for v in idle.into_iter().chain(full).chain(burn) {
            assert!((0.0..=1.0).contains(&v[0]) && (0.5..=2.0).contains(&v[1]), "what the game can play: {v:?}");
        }
    }

    #[test]
    fn it_goes_by_with_a_drop_in_pitch() {
        assert!(doppler(4.0) > 1.2 && doppler(-4.0) < 0.85 && doppler(0.0) == 1.0);
        assert!(doppler(33.0) < 1.7 && doppler(-33.0) > 0.6);
    }

    #[test]
    fn a_level_goes_there_smoothly_and_ends() {
        let mut l = Level::default();
        let mut last = 0.0;
        for _ in 0..20 {
            l.follow([0.8, 1.2], false);
            assert!(l.volume >= last && l.volume - last < 0.3 && l.pitch == 1.2);
            last = l.volume;
        }
        assert!(last > 0.79);
        (0..20).for_each(|_| l.follow([0.0, 1.0], false));
        assert_eq!(l.volume, 0.0);
    }
}
