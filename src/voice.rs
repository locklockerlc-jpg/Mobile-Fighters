//! What a jet sounds like: loops that go with it, louder and higher as it works harder.
//! No game types.

/// What is heard of a jet this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    pub throttle: f32,
    pub burner: bool,
    /// Blocks a tick, and the same in speeds of sound.
    pub speed: f32,
    pub mach: f32,
    /// How hard it turns, in degrees a tick.
    pub pull: f32,
    pub firing: bool,
    pub grounded: bool,
    /// How far the seeker is to a lock, 0 to 1.
    pub seek: f32,
    /// How far a bang pushes the rest back, 0 to 1.
    pub hush: f32,
    /// For a jet flying by: what its speed toward the listener makes of its pitch.
    pub shift: f32,
}

/// The loops of the jet this player sits in, all round them, and those of any other jet, which
/// come from where it is.
pub const OWN: [&str; 9] = [
    "cockpit_roar",
    "cockpit_whine",
    "cockpit_burner",
    "cockpit_wind",
    "cockpit_rush",
    "cockpit_strain",
    "cockpit_roll",
    "cockpit_seek",
    "cockpit_gun",
];
pub const FAR: [&str; 3] = ["engine", "afterburner", "gun"];

/// Volume and pitch of each of [`OWN`]. Faster than sound the engines are left behind and the air
/// takes over; in a hard turn the wings are heard; a bang pushes all of it back for a moment. The
/// engines and the cannon are so `deep` against the F-22's.
pub fn own(h: Heard, [deep, gun]: [f32; 2]) -> [[f32; 2]; 9] {
    let t = h.throttle.clamp(0.0, 1.0);
    let on = (t * 12.0).min(1.0);
    let burn = f32::from(u8::from(h.burner));
    // Most of the rush comes early: 670 blocks a second is not ten times as loud as 60.
    let rush = 1.0 - (-h.speed.max(0.0) / 3.0).exp();
    let beyond = ((h.mach - 0.96) / 0.12).clamp(0.0, 1.0);
    let hard = ((h.pull - 0.8) / 7.0).clamp(0.0, 1.0) * rush;
    let rolling = if h.grounded { (h.speed / 0.9).clamp(0.0, 1.0) } else { 0.0 };
    let mut mix = [
        [on * (0.30 + 0.42 * t) * (1.0 - 0.50 * beyond), 0.70 + 0.42 * t + 0.08 * burn],
        [on * (0.24 + 0.14 * t) * (1.0 - 0.50 * burn) * (1.0 - 0.60 * beyond), 0.60 + 0.62 * t + 0.08 * burn],
        [burn * (0.92 - 0.42 * beyond), 0.92 + 0.12 * rush],
        [0.50 * rush * (1.0 - 0.45 * beyond) + 0.20 * hard, 0.76 + 0.36 * rush + 0.22 * hard],
        [beyond * 0.72, 0.84 + 0.22 * (h.mach - 1.0).clamp(0.0, 1.5) + 0.10 * hard],
        [hard * 0.95, 0.85 + 0.30 * hard],
        [rolling * 0.85, 0.70 + 0.55 * (h.speed / 1.2).min(1.0)],
        [0.0, 1.0],
        [f32::from(u8::from(h.firing)) * 0.95, gun],
    ];
    mix[..3].iter_mut().for_each(|m| m[1] *= deep);
    let back = 1.0 - 0.55 * h.hush.clamp(0.0, 1.0);
    mix[..7].iter_mut().for_each(|m| m[0] *= back);
    if h.seek > 0.0 {
        // It growls while it looks, and sings when it has a lock.
        mix[7] = if h.seek >= 1.0 { [0.30, 1.90] } else { [0.14 + 0.08 * h.seek, 0.90 + 0.45 * h.seek] };
    }
    mix
}

/// How much of a bang's push on the rest is left a tick later.
pub const FADES: f32 = 0.93;

/// How far a sound pushes the loops back.
pub fn push(cue: &str) -> f32 {
    match cue {
        "sonic_boom" | "catastrophic_explosion" => 1.0,
        "afterburner_ignite" | "missile_launch" => 0.8,
        "impact" => 0.7,
        _ if cue.starts_with("voice_") => 0.6,
        "missile_warning" | "stall_warning" | "touchdown" | "flare_dispense" => 0.35,
        _ => 0.0,
    }
}

/// Volume and pitch of each of [`FAR`].
pub fn far(h: Heard, [deep, gun]: [f32; 2]) -> [[f32; 2]; 3] {
    let t = h.throttle.clamp(0.0, 1.0);
    let on = (t * 12.0).min(1.0);
    let burn = f32::from(u8::from(h.burner));
    let shift = h.shift.clamp(0.6, 1.6);
    [
        [on * (0.45 + 0.45 * t), (0.75 + 0.35 * t) * shift * deep],
        [burn, shift * deep],
        [f32::from(u8::from(h.firing)), shift.sqrt() * gun],
    ]
}

/// What going toward the listener at `closing` blocks a tick makes of a pitch.
pub fn doppler(closing: f64) -> f32 {
    (1.0 / (1.0 - (closing / 17.15).clamp(-0.6, 0.38))) as f32
}

/// Whether a jet is heard that goes at `mach` speeds of sound, `toward` of it, from -1 to 1, toward
/// the listener. Faster than sound it comes in silence, and is heard once the edge of its sound has
/// gone by, with a boom.
pub fn reaches(mach: f32, toward: f64) -> bool {
    mach < 1.0 || toward <= -(1.0 - 1.0 / f64::from(mach).powi(2)).sqrt()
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

/// What the jet's own voice goes by.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    pub pull_up: bool,
    pub hunted: bool,
    pub stalling: bool,
    /// Of the hull, of 100.
    pub damage: f32,
    pub mach: f32,
    /// A missile has just left for what the seeker had hold of.
    pub launched: bool,
    /// One has just left for the ground.
    pub strikes: bool,
}

/// The jet's voice and its pilot's, which say one thing at a time, the most pressing first.
#[derive(Clone, Copy, Debug, Default)]
pub struct Crew {
    /// Ticks until it is said, and how pressing it was.
    busy: u8,
    rank: u8,
    /// Ticks until each warning may come again.
    rests: [u8; 3],
    warned: bool,
    /// How many speeds of sound have been reached, and the ticks until that is said.
    machs: u8,
    due: u8,
}

/// Top speed is a little short of twice the speed of sound, and the instruments round it up.
const MACH_2: f32 = 1.93;

impl Crew {
    pub fn tick(&mut self, now: Seen) -> Option<&'static str> {
        self.busy = self.busy.saturating_sub(1);
        self.rests.iter_mut().for_each(|r| *r = r.saturating_sub(1));
        if now.mach < 0.9 {
            (self.machs, self.due) = (0, 0);
        }
        let machs = u8::from(now.mach >= 1.0) + u8::from(now.mach >= MACH_2);
        if machs > self.machs {
            // The boom goes first.
            (self.machs, self.due) = (machs, 24);
        }
        self.warned &= now.damage > 50.0;

        for (i, (wanted, name, long, rest)) in
            [(now.pull_up, "voice_pull_up", 20, 30), (now.hunted, "voice_missile", 20, 50), (now.stalling, "voice_stall", 20, 70)].into_iter().enumerate()
        {
            let rank = 5 - i as u8;
            if wanted && self.rests[i] == 0 && self.may(rank) {
                self.rests[i] = rest;
                return self.say(name, long, rank);
            }
        }
        if now.damage >= 70.0 && !self.warned && self.may(2) {
            self.warned = true;
            return self.say("voice_eject", 26, 2);
        }
        if now.launched && self.may(1) {
            return self.say("voice_fox_two", 20, 1);
        }
        if now.strikes && self.may(1) {
            return self.say("voice_rifle", 16, 1);
        }
        if self.due > 0 {
            self.due -= 1;
            if self.due == 0 && self.may(0) {
                return self.say(if self.machs > 1 { "voice_mach_2" } else { "voice_mach_1" }, 16, 0);
            }
        }
        None
    }

    fn may(&self, rank: u8) -> bool {
        self.busy == 0 || rank > self.rank
    }

    fn say(&mut self, name: &'static str, long: u8, rank: u8) -> Option<&'static str> {
        (self.busy, self.rank) = (long, rank);
        Some(name)
    }

    /// Whether what the server has the pilot say may be said now.
    pub fn takes(&mut self) -> bool {
        self.may(1) && self.say("", 24, 1).is_some()
    }
}

/// Sounds of the pilot's own that happen once. They are heard in the jet, however fast it goes:
/// played at a place in the world, they would be left behind in it.
pub const CUES: [&str; 24] = [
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
    "catastrophic_explosion",
    "touchdown",
    "voice_pull_up",
    "voice_missile",
    "voice_stall",
    "voice_eject",
    "voice_mach_1",
    "voice_mach_2",
    "voice_fox_two",
    "voice_rifle",
    "voice_splash",
    "parachute_open",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jet_that_is_off_is_silent_and_one_at_work_is_loud() {
        assert!(own(Heard::default(), [1.0; 2]).iter().all(|v| v[0] == 0.0));
        assert!(far(Heard { shift: 1.0, ..Heard::default() }, [1.0; 2]).iter().all(|v| v[0] == 0.0));
        let at = |throttle, burner, speed: f32| own(Heard { throttle, burner, speed, mach: speed / 17.15, shift: 1.0, ..Heard::default() }, [1.0; 2]);
        let (idle, full, burn) = (at(0.1, false, 0.0), at(1.0, false, 2.4), at(1.0, true, 8.0));
        assert!(full[0][0] > idle[0][0] * 1.5 && full[1][1] > idle[1][1] * 1.4 && idle[2][0] == 0.0 && burn[2][0] > 0.8);
        for v in idle.into_iter().chain(full).chain(burn).chain(at(1.0, true, 33.5)) {
            assert!((0.0..=1.0).contains(&v[0]) && (0.5..=2.0).contains(&v[1]), "what the game can play: {v:?}");
        }
    }

    fn loud(h: Heard) -> f32 {
        own(h, [1.0; 2]).iter().map(|v| v[0] * v[0]).sum::<f32>().sqrt()
    }

    #[test]
    fn faster_than_sound_the_engines_fall_behind_and_the_air_takes_over() {
        let at = |speed: f32| Heard { throttle: 1.0, burner: true, speed, mach: speed / 17.15, shift: 1.0, ..Heard::default() };
        let (before, after) = (own(at(16.0), [1.0; 2]), own(at(19.0), [1.0; 2]));
        assert!(before[4][0] == 0.0 && after[4][0] > 0.6 && after[2][0] < before[2][0] * 0.65 && after[0][0] < before[0][0] * 0.6);
        assert!(own(at(33.5), [1.0; 2])[4][1] > after[4][1], "the scream goes up with the speed");
        assert!(loud(at(33.5)) < loud(at(16.0)), "it is calmer on the far side");
    }

    #[test]
    fn a_hard_turn_the_runway_and_the_seeker_are_heard() {
        let cruise = Heard { throttle: 0.8, speed: 4.0, mach: 0.23, shift: 1.0, ..Heard::default() };
        let hard = own(Heard { pull: 7.0, ..cruise }, [1.0; 2]);
        assert!(own(cruise, [1.0; 2])[5][0] == 0.0 && hard[5][0] > 0.5 && hard[3][1] > own(cruise, [1.0; 2])[3][1]);
        assert!(own(cruise, [1.0; 2])[6][0] == 0.0 && own(Heard { grounded: true, speed: 0.9, ..cruise }, [1.0; 2])[6][0] > 0.8);
        let seek = |seek| own(Heard { seek, ..cruise }, [1.0; 2])[7];
        assert!(seek(0.0)[0] == 0.0 && seek(0.5)[0] > 0.1 && seek(1.0)[1] > seek(0.9)[1] + 0.4);
    }

    #[test]
    fn a_bang_pushes_the_rest_back_but_not_the_gun() {
        let h = Heard { throttle: 1.0, burner: true, speed: 16.0, mach: 0.93, firing: true, seek: 1.0, shift: 1.0, ..Heard::default() };
        let (plain, pushed) = (own(h, [1.0; 2]), own(Heard { hush: push("sonic_boom"), ..h }, [1.0; 2]));
        assert!((0..4).all(|i| pushed[i][0] < plain[i][0] * 0.5) && pushed[7..] == plain[7..]);
        assert!(CUES.iter().all(|c| (0.0..=1.0).contains(&push(c))) && push("weapon_select") == 0.0);
        // Gone in about two seconds.
        assert!(FADES.powi(40) < 0.06);
    }

    #[test]
    fn it_says_one_thing_at_a_time_the_most_pressing_first() {
        let mut c = Crew::default();
        let run = |c: &mut Crew, s: Seen, n: usize| -> Vec<(usize, &str)> { (0..n).filter_map(|i| c.tick(s).map(|w| (i, w))).collect() };
        assert_eq!(run(&mut c, Seen { damage: 40.0, mach: 0.8, ..Seen::default() }, 200), []);
        // Low and slow with a missile behind: the ground is nearest.
        let all = Seen { pull_up: true, hunted: true, stalling: true, ..Seen::default() };
        let said = run(&mut c, all, 120);
        assert_eq!(said[0].1, "voice_pull_up");
        assert!(said.windows(2).all(|w| w[1].0 - w[0].0 >= 10), "not all at once: {said:?}");
        assert!(["voice_pull_up", "voice_missile"].iter().all(|n| said.iter().filter(|s| s.1 == *n).count() >= 2), "{said:?}");
        // Speeds of sound: each once, after the boom, until it has been slow again.
        let mut c = Crew::default();
        let at = |mach| Seen { mach, ..Seen::default() };
        assert_eq!(run(&mut c, at(1.2), 200).len(), 1);
        assert_eq!(run(&mut c, at(0.95), 50), []);
        assert_eq!(run(&mut c, at(1.95), 200), [(23, "voice_mach_2")]);
        assert_eq!(run(&mut c, at(0.5), 50), []);
        assert_eq!(run(&mut c, at(1.0), 200), [(23, "voice_mach_1")]);
        // The hull: once, until it has been mended.
        let hull = |damage| Seen { damage, ..Seen::default() };
        let mut c = Crew::default();
        assert_eq!(run(&mut c, hull(75.0), 200), [(0, "voice_eject")]);
        assert_eq!(run(&mut c, hull(10.0), 5), []);
        assert_eq!(run(&mut c, hull(75.0), 200).len(), 1);
        let shot = c.tick(Seen { launched: true, ..Seen::default() });
        assert!(shot == Some("voice_fox_two") && !c.takes(), "it does not talk over itself");
        assert!(run(&mut c, Seen::default(), 30).is_empty() && c.takes());
        assert_eq!(run(&mut Crew::default(), Seen { strikes: true, ..Seen::default() }, 1), [(0, "voice_rifle")]);
    }

    #[test]
    fn it_goes_by_with_a_drop_in_pitch() {
        assert!(doppler(4.0) > 1.2 && doppler(-4.0) < 0.85 && doppler(0.0) == 1.0);
        assert!(doppler(33.0) < 1.7 && doppler(-33.0) > 0.6);
    }

    #[test]
    fn faster_than_sound_it_comes_in_silence_and_is_heard_when_it_has_gone_by() {
        // Past someone who stands 30 blocks off its way.
        let heard = |mach: f32| -> Vec<i32> {
            (-300..300).filter(|z| {
                let (x, z) = (30.0f64, f64::from(*z));
                reaches(mach, -z / x.hypot(z))
            }).collect()
        };
        assert_eq!(heard(0.9).len(), 600);
        let from = heard(1.95)[0];
        assert!((45..56).contains(&from), "the edge of it is at 31 degrees: {from}");
        assert!(heard(1.95).len() == (300 - from) as usize && heard(1.1)[0] < from);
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
