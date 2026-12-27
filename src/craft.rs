//! The kinds of jet, and all that is different about each: how it flies, what it carries, and where
//! on it things are. Whatever is the same for every jet is with what it is about. No game types.

use super::{
    arms::{self, Load},
    f16,
    hitbox::{self, AXIS, P},
    model::{self, Limb, Quad},
    rules::{self, Tuning},
    sr71, su57,
};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, mod_api::Wire)]
pub enum Craft {
    /// The F-22: faster, harder to lock on to, and the better one the faster both go.
    #[default]
    Raptor,
    /// The Su-57: slower, but it turns on the spot, sees to the side, and blinds missiles.
    Felon,
    /// The F-16: small, with one engine. The quickest to roll, and it carries the most.
    Falcon,
    /// The SR-71: the longest and by far the fastest, the widest in its turns, and without any weapon.
    Blackbird,
}

/// What is particular to one kind.
pub struct Frame {
    /// What it is called on the screen.
    pub name: &'static str,
    /// Its name after the mod's own, and both together: the entity's and the item's.
    pub key: &'static str,
    pub id: &'static str,
    pub texture: &'static str,
    /// The quarters its sheet comes in, if it is too large for one picture.
    pub quarters: Option<&'static [&'static str; 4]>,
    /// The pilot's place in the jet: up, and ahead of its middle.
    pub seat: [f64; 2],
    /// How far it reaches from its middle, and how much further off than from the F-22 it is seen.
    pub long: f64,
    pub back: f64,
    /// The radius of its main wheels.
    pub tyre: f32,
    pub boxes: &'static [[P; 2]],
    pub probes: &'static [P],
    /// The nose, the belly and the wings, which feel ahead for the land.
    pub feels: [P; 4],
    pub modes: &'static [Tuning; 4],
    pub load: Load,
    pub gun: Option<Gun>,
    pub look: Look,
    /// Its engines' pitch against the F-22's, and the cannon's.
    pub deep: [f32; 2],
    shape: fn() -> Vec<Quad>,
    gear: fn(f32, f32) -> Vec<Quad>,
    /// One of its missiles in flight, and where one that hangs in the open leaves it.
    missile: fn(u8, f32) -> Vec<Quad>,
    rail: fn(u8) -> Option<P>,
    swing: fn(Limb, [f32; 3]) -> Option<Swing>,
    /// Its brake parachutes, so far open and at such a time, if it has any.
    brakes: fn(f32, f32) -> Vec<Quad>,
}

/// The cannon.
#[derive(Clone, Copy, Debug)]
pub struct Gun {
    pub range: f64,
    pub harm: f32,
    /// A round is let off every so many ticks, so far ahead of the jet's middle and so high.
    pub every: u32,
    pub muzzle: [f64; 2],
}

/// Where on the jet its effects are.
pub struct Look {
    /// The ends of the nozzles, left and right, or of the only one, and how far ahead of the middle
    /// they swing.
    pub nozzles: &'static [P],
    pub hinge: f64,
    /// How wide their flames are, and how high for that where they come out.
    pub flame: [f64; 2],
    /// How much longer they are than the F-22's with the burner, and the bright knots in them.
    pub burn: [f64; 2],
    /// The colour it lights with, if that is another.
    pub lights: Option<[f32; 3]>,
    pub tip: P,
    /// The cannon's mouth, the ticks between its tracers, and how thick they are.
    pub gun: P,
    pub tracer: [f64; 2],
    /// Red and green on the wings, and the white ones that flash.
    pub lamps: [P; 2],
    /// Where the main wheels touch down, to either side.
    pub wheels: P,
    /// Mist over a wing in a hard turn: across, ahead, and half its size.
    pub mist: [[f64; 4]; 2],
    /// The shadow: ahead, half its width and half its length, for the body, the wings and the tail.
    pub shadow: [[f64; 3]; 3],
    /// Where it smokes when it is hurt.
    pub hurt: P,
    /// The laser that blinds missiles, if it has one.
    pub laser: Option<P>,
}

/// How a part that moves stands off its place: turned by `angle` degrees about an axis through a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    pub axis: [f32; 3],
    pub angle: f32,
    pub about: [f32; 3],
}

impl Swing {
    /// `v` turned the same way.
    pub fn turned(&self, v: P) -> P {
        let k = self.axis.map(f64::from);
        let (s, c) = f64::from(self.angle).to_radians().sin_cos();
        let dot: f64 = (0..3).map(|i| k[i] * v[i]).sum();
        let cross = [k[1] * v[2] - k[2] * v[1], k[2] * v[0] - k[0] * v[2], k[0] * v[1] - k[1] * v[0]];
        std::array::from_fn(|i| v[i] * c + cross[i] * s + k[i] * dot * (1.0 - c))
    }
}

/// How a nozzle stands: its end, which way it blows, and what is up there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Thrust {
    pub root: P,
    pub back: P,
    pub up: P,
}

impl Craft {
    pub const ALL: [Self; 4] = [Self::Raptor, Self::Felon, Self::Falcon, Self::Blackbird];

    pub fn frame(self) -> &'static Frame {
        match self {
            Self::Raptor => &RAPTOR,
            Self::Felon => &FELON,
            Self::Falcon => &FALCON,
            Self::Blackbird => &BLACKBIRD,
        }
    }

    /// The kind whose entity, or item, is called `id`.
    pub fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.frame().id == id)
    }

    /// Its shape, made once.
    pub fn shape(self) -> &'static [Quad] {
        static MADE: [OnceLock<Vec<Quad>>; Craft::ALL.len()] = [const { OnceLock::new() }; Craft::ALL.len()];
        MADE[self as usize].get_or_init(self.frame().shape)
    }

    /// Its landing gear, the wheels turned by `spin` radians and `down` from 0 to 1.
    pub fn gear(self, spin: f32, down: f32) -> Vec<Quad> {
        (self.frame().gear)(spin, down)
    }

    /// The `n`th of its missiles about its own middle, nose ahead, its motor burning.
    pub fn missile(self, n: u8, time: f32) -> Vec<Quad> {
        (self.frame().missile)(n, time)
    }

    /// Where that one hangs, on a jet that has them in the open. The last goes first.
    pub fn rail(self, n: u8) -> Option<P> {
        (self.frame().rail)(n)
    }

    /// Its brake parachutes, `open` from 0 to 1, and the time in ticks that sways them.
    pub fn brakes(self, open: f32, time: f32) -> Vec<Quad> {
        (self.frame().brakes)(open, time)
    }

    /// Whether it has anything to shoot with.
    pub fn armed(self) -> bool {
        self.frame().gun.is_some() || self.frame().load.missiles > 0
    }

    /// The picture that this part of its sheet is in, and where there.
    pub fn painted(self, uv: [f32; 4]) -> (&'static str, [f32; 4]) {
        let Some(quarters) = self.frame().quarters else { return (self.frame().texture, uv) };
        let half = [0, 1].map(|i| usize::from(uv[i] + uv[i + 2] > 16.0));
        let on = std::array::from_fn(|i| ((uv[i] - half[i % 2] as f32 * 8.0) * 2.0).clamp(0.0, 16.0));
        (quarters[half[0] + half[1] * 2], on)
    }

    /// How a part of it stands in a pull up, a roll to the right and a turn of the nose to the left.
    pub fn swung(self, limb: Limb, way: [f32; 3]) -> Option<Swing> {
        (self.frame().swing)(limb, way)
    }

    /// How its nozzles stand then: two, or one.
    pub fn thrust(self, way: [f32; 3]) -> [Option<Thrust>; 2] {
        let look = &self.frame().look;
        std::array::from_fn(|n| {
            let end = look.nozzles.get(n)?;
            let still = Swing { axis: [1.0, 0.0, 0.0], angle: 0.0, about: [0.0; 3] };
            let s = self.swung([Limb::NozzleLeft, Limb::NozzleRight][n], way).unwrap_or(still);
            let hinge = [end[0], end[1], look.hinge];
            let off = s.turned(std::array::from_fn(|i| end[i] - hinge[i]));
            Some(Thrust { root: std::array::from_fn(|i| hinge[i] + off[i]), back: s.turned([0.0, 0.0, -1.0]), up: s.turned([0.0, 1.0, 0.0]) })
        })
    }
}

static RAPTOR: Frame = Frame {
    name: "F-22 RAPTOR",
    key: "fighter",
    id: "mobile_fighters:fighter",
    texture: "mobile_fighters:entity/fighter",
    quarters: None,
    seat: [0.85, 5.2],
    long: 11.0,
    back: 1.0,
    tyre: 0.38,
    boxes: &hitbox::BOXES,
    probes: &hitbox::PROBES,
    feels: [[0.0, 1.8, 8.0], [0.0, 1.0, 0.0], [5.0, 1.65, -1.0], [-5.0, 1.65, -1.0]],
    modes: &rules::MODES,
    load: arms::RAPTOR,
    gun: Some(Gun { range: 160.0, harm: 7.0, every: 2, muzzle: [9.5, 1.75] }),
    look: Look {
        nozzles: &[[0.5, AXIS, -5.28], [-0.5, AXIS, -5.28]],
        hinge: -4.58,
        flame: [1.0, 0.62],
        burn: [1.0, 5.0],
        lights: None,
        tip: [5.7, AXIS - 0.13, -2.1],
        // Out of the right wing's root.
        gun: [-0.95, AXIS + 0.34, 5.6],
        tracer: [0.8, 0.11],
        lamps: [[5.72, AXIS - 0.1, -1.6], [2.26, AXIS + 2.55, -4.0]],
        wheels: [1.15, 0.2, -1.2],
        mist: [[2.5, -1.4, 1.9, 2.6], [4.0, -2.4, 1.7, 1.9]],
        shadow: [[0.6, 1.7, 8.6], [-2.6, 6.2, 2.7], [-6.0, 3.6, 1.6]],
        hurt: [0.0, AXIS + 0.2, -3.5],
        laser: None,
    },
    deep: [1.0, 1.0],
    shape: model::jet,
    gear: model::gear,
    missile: |_, time| model::missile(time),
    rail: |_| None,
    swing: model::swung,
    brakes: |_, _| Vec::new(),
};

static FELON: Frame = Frame {
    name: "SU-57 FELON",
    key: "su57",
    id: "mobile_fighters:su57",
    texture: "mobile_fighters:entity/su57",
    quarters: None,
    seat: [0.85, 5.7],
    long: 11.0,
    back: 1.0,
    tyre: 0.43,
    boxes: &su57::BOXES,
    probes: &su57::PROBES,
    feels: [[0.0, 1.6, 8.4], [0.0, 0.95, 0.0], [5.2, 1.65, -2.6], [-5.2, 1.65, -2.6]],
    modes: &rules::FELON,
    load: arms::FELON,
    // Fewer rounds, but of 30 millimetres.
    gun: Some(Gun { range: 180.0, harm: 16.0, every: 4, muzzle: [9.9, 1.75] }),
    look: Look {
        nozzles: &[[1.16, AXIS - 0.03, -6.13], [-1.16, AXIS - 0.03, -6.13]],
        hinge: -4.9,
        // Round, where the F-22's are flat.
        flame: [1.12, 1.0],
        burn: [1.0, 5.0],
        lights: None,
        tip: [5.95, AXIS - 0.1, -3.2],
        gun: [-0.78, AXIS + 0.12, 5.3],
        tracer: [1.6, 0.17],
        lamps: [[5.9, AXIS - 0.08, -2.5], [2.8, AXIS + 2.0, -4.6]],
        wheels: [1.9, 0.2, -1.3],
        mist: [[2.6, -1.6, 2.0, 2.8], [4.2, -3.0, 1.6, 1.8]],
        shadow: [[0.4, 1.9, 9.0], [-2.6, 6.4, 3.0], [-5.6, 4.2, 1.7]],
        hurt: [1.1, AXIS + 0.4, -3.8],
        laser: Some([0.0, AXIS + 0.98, 4.2]),
    },
    deep: [0.88, 0.72],
    shape: su57::jet,
    gear: su57::gear,
    missile: |_, time| su57::missile(time),
    rail: |_| None,
    swing: su57::swung,
    brakes: su57::brakes,
};

static FALCON: Frame = Frame {
    name: "F-16 FALCON",
    key: "f16",
    id: "mobile_fighters:f16",
    texture: "mobile_fighters:entity/f16",
    quarters: None,
    seat: [0.80, 3.55],
    long: 11.0,
    back: 1.0,
    tyre: f16::TYRE,
    boxes: &f16::BOXES,
    probes: &f16::PROBES,
    feels: [[0.0, 1.6, 6.4], [0.0, 0.85, 0.0], [3.8, 1.7, -1.0], [-3.8, 1.7, -1.0]],
    modes: &rules::FALCON,
    load: arms::FALCON,
    // The same cannon as the F-22's.
    gun: Some(Gun { range: 160.0, harm: 7.0, every: 2, muzzle: [7.7, 1.75] }),
    look: Look {
        nozzles: &[[0.0, AXIS - 0.05, -5.05]],
        hinge: -4.4,
        flame: [1.20, 1.0],
        burn: [1.0, 5.0],
        lights: None,
        tip: [4.04, AXIS, -2.35],
        // On the left, over the strake behind the cockpit.
        gun: [0.62, AXIS + 0.22, 2.9],
        tracer: [0.8, 0.11],
        lamps: [[4.10, AXIS + 0.05, -1.5], [0.12, AXIS + 2.70, -4.9]],
        wheels: [1.03, 0.2, -0.44],
        mist: [[1.7, 0.2, 1.3, 1.9], [2.9, -1.0, 1.2, 1.3]],
        shadow: [[0.6, 1.1, 6.4], [-0.9, 4.1, 1.9], [-4.1, 2.4, 1.1]],
        hurt: [0.0, AXIS + 0.45, -3.2],
        laser: None,
    },
    deep: [1.07, 1.0],
    shape: f16::jet,
    gear: f16::gear,
    missile: f16::missile,
    rail: f16::rail,
    swing: f16::swung,
    brakes: |_, _| Vec::new(),
};

static BLACKBIRD: Frame = Frame {
    name: "SR-71 BLACKBIRD",
    key: "sr71",
    id: "mobile_fighters:sr71",
    texture: sr71::QUARTERS[3],
    quarters: Some(&sr71::QUARTERS),
    seat: [0.95, 12.70],
    long: 18.5,
    back: 1.45,
    tyre: sr71::TYRE,
    boxes: &sr71::BOXES,
    probes: &sr71::PROBES,
    feels: [[0.0, 1.5, 15.2], [0.0, 1.1, 0.0], [6.4, 1.7, -5.8], [-6.4, 1.7, -5.8]],
    modes: &rules::BLACKBIRD,
    load: arms::BLACKBIRD,
    gun: None,
    look: Look {
        nozzles: &[[3.39, AXIS + 0.30, -8.36], [-3.39, AXIS + 0.30, -8.36]],
        hinge: -7.4,
        flame: [2.05, 1.0],
        burn: [1.7, 9.0],
        // What sets its hard fuel on fire burns green.
        lights: Some([0.25, 1.0, 0.35]),
        tip: [7.03, AXIS, -7.2],
        gun: [0.0; 3],
        tracer: [1.0, 0.0],
        lamps: [[6.95, AXIS + 0.04, -7.0], [2.83, AXIS + 3.24, -7.6]],
        wheels: [2.02, 0.2, -1.0],
        mist: [[2.0, -2.4, 1.9, 4.2], [5.2, -5.6, 1.6, 2.0]],
        shadow: [[2.6, 1.6, 14.0], [-3.6, 4.3, 5.6], [-6.4, 6.9, 2.0]],
        hurt: [3.39, AXIS + 1.0, -4.0],
        laser: None,
    },
    deep: [0.80, 1.0],
    shape: sr71::jet,
    gear: sr71::gear,
    missile: |_, _| Vec::new(),
    rail: |_| None,
    swing: sr71::swung,
    brakes: sr71::brakes,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_is_found_by_its_name_and_by_no_other() {
        for c in Craft::ALL {
            assert_eq!(Craft::of(c.frame().id), Some(c));
            assert_eq!(c.frame().id, format!("mobile_fighters:{}", c.frame().key));
            assert_eq!(c.shape().len(), (c.frame().shape)().len());
        }
        assert_eq!(Craft::of("mobile_fighters:missile"), None);
    }

    #[test]
    fn a_swing_turns_about_its_axis_the_way_the_game_does() {
        let s = Swing { axis: [1.0, 0.0, 0.0], angle: 90.0, about: [0.0; 3] };
        // Trailing edge up.
        let v = s.turned([0.0, 0.0, -1.0]);
        assert!(v[1] > 0.99 && v[2].abs() < 1e-6, "{v:?}");
        let v = Swing { axis: [0.0, 1.0, 0.0], ..s }.turned([0.0, 0.0, 1.0]);
        assert!(v[0] > 0.99, "{v:?}");
    }

    #[test]
    fn the_nozzles_blow_back_and_up_in_a_pull() {
        for c in Craft::ALL {
            let still = c.thrust([0.0; 3]);
            assert_eq!(still.iter().flatten().count(), c.frame().look.nozzles.len());
            for (n, t) in still.iter().flatten().enumerate() {
                assert_eq!(t.back, [0.0, 0.0, -1.0]);
                assert!((0..3).all(|i| (t.root[i] - c.frame().look.nozzles[n][i]).abs() < 1e-9));
            }
            let up = c.thrust([15.0, 0.0, 0.0]);
            // The F-16's stands still, and so do the SR-71's.
            let turns = matches!(c, Craft::Raptor | Craft::Felon);
            assert!(up.iter().flatten().zip(still.iter().flatten()).all(|(u, s)| (u.back[1] > 0.1 && u.root[1] > s.root[1]) == turns), "{up:?}");
        }
        // Only the Su-57's go apart in a roll.
        let apart = |c: Craft| {
            let [l, r] = c.thrust([0.0, 15.0, 0.0]).map(Option::unwrap);
            (l.back[1] - r.back[1]).abs()
        };
        assert!(apart(Craft::Raptor) < 1e-6 && apart(Craft::Felon) > 0.1);
    }

    #[test]
    fn only_the_sr_71_has_no_weapon_and_none_of_its_paint_lies_across_two_pictures() {
        for c in Craft::ALL {
            assert_eq!(c.armed(), c != Craft::Blackbird);
            assert_eq!(c.frame().gun.is_some(), c.frame().load.missiles > 0);
        }
        let jet = Craft::Blackbird;
        let mut seen = [0; 4];
        for q in jet.shape().iter().chain(&jet.gear(0.3, 1.0)).chain(&jet.brakes(1.0, 0.0)) {
            let [a, b] = [0, 1].map(|i| [q.uv[i].min(q.uv[i + 2]), q.uv[i].max(q.uv[i + 2])]);
            assert!([a, b].iter().all(|s| s[1] <= 8.001 || s[0] >= 7.999), "{:?}", q.uv);
            let (name, on) = jet.painted(q.uv);
            seen[sr71::QUARTERS.iter().position(|n| *n == name).unwrap()] += 1;
            assert!(on.iter().all(|v| (0.0..=16.0).contains(v)));
        }
        assert!(seen.iter().all(|n| *n > 20), "{seen:?}");
        assert_eq!(jet.painted([1.0, 2.0, 3.0, 4.0]), (sr71::QUARTERS[0], [2.0, 4.0, 6.0, 8.0]));
        assert_eq!(jet.painted([9.0, 10.0, 16.0, 16.0]), (sr71::QUARTERS[3], [2.0, 4.0, 16.0, 16.0]));
        assert_eq!(Craft::Raptor.painted([1.0, 2.0, 3.0, 4.0]), ("mobile_fighters:entity/fighter", [1.0, 2.0, 3.0, 4.0]));
    }
}
