//! What a crash looks like, tick by tick, and how it shakes the view. No game types.

pub type P = [f64; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Puff {
    /// The game's biggest blast, a cluster of its own.
    Blast,
    Burst,
    Flame,
    Ember,
    Smoke,
    /// Slow smoke that rises for a long while.
    Column,
}

/// One particle: what, where from the middle of the crash, and how it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    pub puff: Puff,
    pub at: P,
    pub go: P,
}

/// Ticks a crash burns and smokes for.
pub const LASTS: u32 = 240;
const DEBRIS: u64 = 12;

/// The same numbers for the same crash on every phone.
struct Dice(u64);
impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn within(&mut self, r: f64) -> f64 {
        (self.roll() * 2.0 - 1.0) * r
    }
}

/// The particles of tick `age` of a crash that was moving by `go`, `size` 1 or more.
pub fn fireball(seed: u32, age: u32, go: P, size: f64) -> Vec<Spark> {
    let mut out = Vec::new();
    if age >= LASTS {
        return out;
    }
    let mut d = Dice(u64::from(seed) << 20 | u64::from(age));
    let mut add = |puff, at, go| out.push(Spark { puff, at, go });
    // The blast, then what is left aboard going up after it.
    let blasts = match age {
        0 => 5,
        3 | 7 | 12 | 20 => 2,
        _ => 0,
    };
    for _ in 0..blasts {
        let r = 2.5 * size;
        add(Puff::Blast, [d.within(r), d.roll() * 2.0 * size, d.within(r)], [0.0; 3]);
    }
    if age < 10 {
        // A ball of fire that swells and climbs.
        let r = (1.0 + f64::from(age) * 0.55) * size;
        for _ in 0..28 {
            let v: P = [d.within(1.0), d.within(0.7) + 0.35, d.within(1.0)];
            let long = v.iter().map(|v| v * v).sum::<f64>().sqrt().max(0.1);
            let n = v.map(|v| v / long);
            add(Puff::Flame, n.map(|v| v * r), n.map(|v| v * 0.22 * size));
        }
        for _ in 0..8 {
            add(Puff::Smoke, [d.within(r), d.roll() * r, d.within(r)], [d.within(0.12), 0.12, d.within(0.12)]);
        }
        for _ in 0..3 {
            add(Puff::Burst, [d.within(r), d.roll() * r, d.within(r)], [0.0; 3]);
        }
    }
    if age < 4 {
        for _ in 0..10 {
            add(Puff::Ember, [d.within(1.5), 0.5, d.within(1.5)], [0.0; 3]);
        }
    }
    // Burning pieces thrown out ahead, each drawing a trail until it comes down.
    for piece in 0..DEBRIS {
        let mut d = Dice(u64::from(seed) ^ (piece + 1).wrapping_mul(0xA24B_AED4_963E_E407));
        let turn = (piece as f64 + d.roll()) / DEBRIS as f64 * std::f64::consts::TAU;
        let out = 0.25 + d.roll() * 0.55;
        let v = [
            turn.cos() * out + (go[0] * 0.2).clamp(-0.9, 0.9),
            0.55 + d.roll() * 0.6,
            turn.sin() * out + (go[2] * 0.2).clamp(-0.9, 0.9),
        ];
        let t = f64::from(age);
        let y = 1.0 + v[1] * t - 0.025 * t * t;
        if y > 0.0 && age < 60 {
            let at = [v[0] * t, y, v[2] * t];
            add(Puff::Flame, at, [0.0; 3]);
            add(Puff::Smoke, at, [0.0, 0.02, 0.0]);
        }
    }
    // The wreck burns, under a tall column of smoke.
    if age > 6 {
        let left = 1.0 - f64::from(age) / f64::from(LASTS);
        for _ in 0..(1.0 + left * 4.0) as u32 {
            add(Puff::Flame, [d.within(2.5), d.roll() * 0.8, d.within(2.5)], [d.within(0.02), 0.05, d.within(0.02)]);
        }
        if age % 2 == 0 {
            add(Puff::Column, [d.within(1.2), 1.0, d.within(1.2)], [d.within(0.01), 0.09, d.within(0.01)]);
        }
        if d.roll() < 0.3 * left {
            add(Puff::Ember, [d.within(2.0), 0.4, d.within(2.0)], [0.0; 3]);
        }
    }
    out
}

/// Dust that rolls out from a building coming down, so `much` of it, 0 to 1.
pub fn dust(at: P, much: f32) -> Vec<Spark> {
    let mut d = Dice(at.iter().fold(0, |h, v| h ^ v.to_bits().rotate_left(17)));
    (0..(much.clamp(0.0, 1.0) * 14.0).ceil() as u32)
        .map(|_| Spark {
            puff: Puff::Smoke,
            at: [d.within(3.0), d.within(1.5), d.within(3.0)],
            go: [d.within(0.25), 0.03 + d.roll() * 0.08, d.within(0.25)],
        })
        .collect()
}

/// A ball of fire or smoke, or a piece of the jet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    pub at: [f32; 3],
    pub r: f32,
    pub color: u32,
}

/// The colour `u` of the way from white hot to soot.
fn heat(u: f32) -> u32 {
    const RAMP: [(f32, [f32; 3]); 6] = [
        (0.0, [255.0, 248.0, 210.0]),
        (0.12, [255.0, 205.0, 80.0]),
        (0.32, [245.0, 125.0, 28.0]),
        (0.55, [170.0, 55.0, 18.0]),
        (0.75, [66.0, 46.0, 40.0]),
        (1.0, [48.0, 46.0, 46.0]),
    ];
    let u = u.clamp(0.0, 1.0);
    let n = RAMP.windows(2).position(|w| u <= w[1].0).unwrap_or(RAMP.len() - 2);
    let ((from, a), (to, b)) = (RAMP[n], RAMP[n + 1]);
    let t = (u - from) / (to - from);
    let c = |i: usize| (a[i] + (b[i] - a[i]) * t) as u32;
    c(0) << 16 | c(1) << 8 | c(2)
}

/// The crash as solid shapes, `age` ticks in: drawn as the jet itself is, so that no particle
/// setting or distance can take it away.
pub fn balls(seed: u32, age: f32) -> Vec<Ball> {
    let mut out = Vec::new();
    if !(0.0..LASTS as f32).contains(&age) {
        return out;
    }
    if age < 5.0 {
        out.push(Ball { at: [0.0, 1.5, 0.0], r: 3.0 + age * 0.9, color: 0xFFFBE6 });
    }
    let dice = |kind: u64, n: u64| Dice(u64::from(seed) ^ (kind << 32 | n).wrapping_mul(0xD6E8_FEB8_6659_FD93));
    // The burst: balls thrown out and up, cooling as they swell.
    for n in 0..26 {
        let mut d = dice(1, n);
        let born = d.roll() * 7.0;
        let u = (f64::from(age) - born) / (22.0 + d.roll() * 18.0);
        let (turn, up) = (d.roll() * std::f64::consts::TAU, 0.1 + d.roll() * 0.9);
        let (reach, most) = (2.6 + d.roll() * 4.4, 1.1 + d.roll() * d.roll() * 2.6);
        if !(0.0..1.0).contains(&u) {
            continue;
        }
        let flat = (1.0 - up * up).sqrt();
        let go = (1.0 - (1.0 - u).powi(3)) * reach;
        let at = [turn.cos() * flat * go, up * go + u * 3.5 + 0.5, turn.sin() * flat * go];
        let r = most * (0.35 + (u * 5.0).min(1.0) * 0.65) * (1.0 - u.powi(4));
        out.push(Ball { at: at.map(|v| v as f32), r: r as f32, color: heat(u as f32) });
    }
    // The column of smoke, lit from below at first.
    for n in 0..52 {
        let mut d = dice(2, n);
        let old = f64::from(age) - 6.0 - n as f64 * 3.0;
        let u = old / 75.0;
        let (x, z, lean) = (d.within(1.4), d.within(1.4), 0.02 + d.roll() * 0.02);
        if !(0.0..1.0).contains(&u) {
            continue;
        }
        let at = [x + lean * old, 1.0 + old * 0.17, z + lean * old * 0.5];
        let r = (0.8 + u * 2.0) * (1.0 - u.powi(5));
        let color = if u < 0.12 { heat(0.3 + u as f32 * 4.0) } else { heat(1.0) + 0x01_0101 * (u * 40.0) as u32 };
        out.push(Ball { at: at.map(|v| v as f32), r: r as f32, color });
    }
    // Flames licking at the wreck until it burns out.
    let left = 1.0 - age / LASTS as f32;
    for n in 0..6 {
        let mut d = dice(3, n);
        let (x, z, beat) = (d.within(2.4), d.within(2.4), d.roll() * 6.0);
        let flick = (f64::from(age) * 0.9 + beat).sin() * 0.25 + 0.75;
        let r = (0.9 * flick) as f32 * left.sqrt();
        out.push(Ball { at: [x as f32, r * 0.8, z as f32], r, color: heat(0.12 + 0.2 * (1.0 - flick as f32)) });
    }
    // Pieces of the jet, burning as they fly and lying still where they fall.
    for n in 0..14 {
        let mut d = dice(4, n);
        let turn = (n as f64 + d.roll()) / 14.0 * std::f64::consts::TAU;
        let (away, up, size) = (0.25 + d.roll() * 0.4, 0.5 + d.roll() * 0.6, 0.18 + d.roll() * 0.22);
        let t = f64::from(age).min(up / 0.025);
        let at = [turn.cos() * away * t, (1.0 + up * t - 0.025 * t * t).max(0.2), turn.sin() * away * t];
        let color = heat((age / 45.0).min(1.0));
        out.push(Ball { at: at.map(|v| v as f32), r: size as f32 * left.min(0.5) * 2.0, color });
    }
    out
}

/// The light a crash throws, `age` ticks in: its colour and its strength, 0 to 1. White hot at
/// first, up again with each later blast, then the orange of a fire that flickers and dies.
pub fn glow(seed: u32, age: f32) -> (u32, f32) {
    if !(0.0..LASTS as f32).contains(&age) {
        return (0, 0.0);
    }
    let flash = [(0.0f32, 1.0f32), (7.0, 0.5), (12.0, 0.4), (20.0, 0.35)]
        .iter()
        .filter(|(at, _)| age >= *at)
        .map(|(at, most)| most * (1.0 - (age - at) / 14.0).max(0.0))
        .fold(0.0, f32::max);
    let t = age + (seed % 97) as f32;
    let flicker = 0.9 + 0.07 * (t * 0.31).sin() + 0.03 * (t * 0.83).sin();
    let fire = 0.75 * (1.0 - age / LASTS as f32).sqrt() * flicker;
    (heat(0.34 - 0.30 * flash), flash.max(fire).min(1.0))
}

/// Where its lights stand and how much of the glow each gives: one in the middle and a ring that
/// carries it over the land. They add up, so no more together than the ground can show: past that
/// it would be one flat patch.
pub const LIGHTS: [(P, f32); 8] = [
    ([0.0, 4.0, 0.0], 0.62),
    ([10.0, 4.5, 0.0], 0.17),
    ([6.2, 4.5, 7.8], 0.17),
    ([-2.2, 4.5, 9.7], 0.17),
    ([-9.0, 4.5, 4.3], 0.17),
    ([-9.0, 4.5, -4.3], 0.17),
    ([-2.2, 4.5, -9.7], 0.17),
    ([6.2, 4.5, -7.8], 0.17),
];
/// The game shows no light further from the player than 32 blocks. They fade out before that, and
/// stay where they are.
pub fn reaches(far: f64) -> f32 {
    ((31.0 - far) / 9.0).clamp(0.0, 1.0) as f32
}

/// How much of the view the glare takes, 0 to 1, seen from `far` blocks off: one flash, and gone
/// within half a second.
pub fn glare(age: f32, far: f64) -> f32 {
    let near = (1.0 - far / 140.0).clamp(0.0, 1.0) as f32;
    0.7 * near * (1.0 - age / 10.0).clamp(0.0, 1.0).powi(2)
}

/// How hard a crash shakes a view `far` blocks off, 0 to 1.
pub fn shake(age: f32, far: f64) -> f32 {
    let near = (1.0 - far / 120.0).clamp(0.0, 1.0) as f32;
    near * (1.0 - age / 30.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_is_big_at_once_and_smokes_long_but_never_floods_the_game() {
        for seed in 0..40 {
            let ticks: Vec<_> = (0..LASTS + 5).map(|a| fireball(seed, a, [30.0, -5.0, 3.0], 1.6)).collect();
            assert!(ticks[0].iter().filter(|s| s.puff == Puff::Blast).count() >= 5);
            assert!(ticks[200].iter().any(|s| s.puff == Puff::Column));
            assert!(ticks[LASTS as usize].is_empty());
            assert!(ticks.iter().all(|t| t.len() < 90), "{:?}", ticks.iter().map(Vec::len).max());
            assert!(ticks.iter().map(Vec::len).sum::<usize>() < 4000);
            let all = ticks.iter().flatten();
            assert!(all.clone().all(|s| s.at.iter().chain(&s.go).all(|v| v.is_finite() && v.abs() < 90.0)));
        }
    }

    #[test]
    fn the_solid_fireball_swells_burns_and_is_gone() {
        for seed in 0..20 {
            let size = |age: f32| balls(seed, age).iter().map(|b| b.r.powi(3)).sum::<f32>();
            assert!(size(0.0) > 20.0, "there at once");
            assert!(size(10.0) > size(0.0) && size(230.0) < size(10.0) * 0.4);
            assert!(balls(seed, LASTS as f32).is_empty() && balls(seed, -1.0).is_empty());
            for age in 0..LASTS * 2 {
                let b = balls(seed, age as f32 / 2.0);
                assert!(b.len() < 85, "{}", b.len());
                assert!(b.iter().all(|b| b.r >= 0.0 && b.r < 8.0 && b.at.iter().all(|v| v.abs() < 45.0)));
            }
        }
    }

    #[test]
    fn the_light_flashes_then_burns_down() {
        let (white, first) = glow(3, 0.0);
        assert!(first == 1.0 && white & 255 > 150, "{white:x}");
        let (orange, later) = glow(3, 60.0);
        assert!((0.4..0.8).contains(&later) && orange & 255 < 60, "{orange:x} {later}");
        assert!(glow(3, 236.0).1 < 0.12 && glow(3, 300.0).1 == 0.0);
        assert!((0..500).all(|a| (0.0..=1.0).contains(&glow(8, a as f32 / 2.0).1)));
        assert!(glare(0.0, 5.0) > 0.6 && glare(10.0, 5.0) == 0.0 && glare(0.0, 150.0) == 0.0);
        // One flash, never a strobe.
        assert!((0..20).all(|a| glare(a as f32 + 1.0, 5.0) <= glare(a as f32, 5.0)));
    }

    #[test]
    fn the_light_falls_off_over_the_ground_and_never_burns_out_flat() {
        let ground = |d: f64, way: f64| -> f32 {
            let p = [d * way.cos(), 0.0, d * way.sin()];
            LIGHTS.iter().map(|(at, w)| {
                let far = (0..3).map(|i| (at[i] - p[i]).powi(2)).sum::<f64>().sqrt();
                w * (1.0 - far as f32 / 16.0).max(0.0)
            }).sum()
        };
        assert!((0.55..0.95).contains(&ground(0.0, 0.0)), "{}", ground(0.0, 0.0));
        for way in 0..12 {
            let along: Vec<_> = (0..14).map(|i| ground(f64::from(i) * 2.0, f64::from(way) * 0.52)).collect();
            assert!(along.windows(2).all(|w| w[1] <= w[0] + 0.02), "no bright spots: {along:?}");
            assert!(along[6] > 0.1 && along[13] < 0.02, "{along:?}");
        }
        assert!(reaches(10.0) == 1.0 && reaches(31.5) == 0.0);
        // Nor does it jump from one tick to the next as it burns.
        assert!((30..230).all(|a| (glow(5, a as f32).1 - glow(5, a as f32 + 1.0).1).abs() < 0.04));
    }

    #[test]
    fn the_shake_fades_with_time_and_distance() {
        assert!(shake(0.0, 0.0) == 1.0 && shake(30.0, 0.0) == 0.0 && shake(0.0, 130.0) == 0.0);
        assert!(shake(5.0, 40.0) < shake(1.0, 40.0));
    }
}
