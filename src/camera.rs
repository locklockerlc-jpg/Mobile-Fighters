//! Where the pilot looks from: outside views only. The picture turns with the finger at once; the
//! jet moves a little in it, out of a turn and away under the burner, so that its speed is felt.
//! No game types.

use super::{
    feel::part,
    hitbox::AXIS,
    pilot::{P, Pilot},
    rules,
    turn::Turn,
};

pub struct View {
    pub name: &'static str,
    /// Blocks behind the jet and above it, as the view has them.
    back: f64,
    up: f64,
    /// How the view is turned from the way the pilot looks: to the right, and down.
    aside: f32,
    down: f32,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// With the pilot, leaning into the turns.
    With,
    /// The same with the horizon always level.
    Steady,
    /// From a place on the way, as the jet goes by.
    Place,
}

pub const VIEWS: [View; 6] = [
    View { name: "CHASE", back: 15.5, up: 3.7, aside: 0.0, down: 0.0, kind: Kind::With },
    View { name: "FAR", back: 31.0, up: 6.5, aside: 0.0, down: 0.0, kind: Kind::With },
    View { name: "STEADY", back: 19.0, up: 4.6, aside: 0.0, down: 0.0, kind: Kind::Steady },
    View { name: "WING", back: 14.0, up: 1.0, aside: 58.0, down: 7.0, kind: Kind::With },
    View { name: "FRONT", back: 15.0, up: 0.8, aside: 152.0, down: 6.0, kind: Kind::With },
    View { name: "FLY-BY", back: 0.0, up: 0.0, aside: 0.0, down: 0.0, kind: Kind::Place },
];

/// Whether the camera of a view stands still while the jet goes by.
pub fn still(view: usize) -> bool {
    VIEWS.get(view).is_some_and(|v| v.kind == Kind::Place)
}

/// What the picture is taken with.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shot {
    pub at: P,
    pub turn: Turn,
    /// How much wider than the player's own field of view.
    pub wide: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Camera {
    view: usize,
    /// The jet's way with its changes smoothed out: how far it is off now moves the jet in the picture.
    smooth: P,
    /// The view of the stunt scheme, a little behind the jet's turns, and the steady one's heading.
    eased: Turn,
    heading: f32,
    lean: f32,
    /// Blocks further back, and how much of the way there is clear.
    more: f64,
    room: f64,
    wide: f32,
    /// Ticks since the burner lit and since it went through the speed of sound, and how it was.
    since: [f32; 2],
    was: [bool; 2],
    /// Ticks gone by, for the shaking of the air.
    time: f32,
    /// The place of the fly-by.
    place: Option<P>,
    begun: bool,
    /// Degrees it stands higher than it would, where a hill is behind the jet.
    lift: f32,
    /// How far the jet's nose has let go of its way, a little behind.
    loose: f32,
    /// Nothing shakes or kicks it.
    pub calm: bool,
    /// How far the pilot looks round from it: to the right, and down, in degrees.
    pub orbit: [f32; 2],
}

/// Ticks the stunt scheme's view is behind the jet, and those the jet's way is smoothed over.
const FOLLOWS: f32 = 0.7;
const SMOOTHS: f32 = 5.0;
/// How much of a change of its way, in blocks a tick, moves the jet in the picture, and at most.
const SHIFTS: f64 = 1.25;
const SHIFT: f64 = 3.6;
/// How much of the jet's bank the view takes in the easy scheme.
const LEANS: f32 = 0.24;
/// How far the view comes round to the way of a jet whose nose has let go of it: it is seen to rear
/// up, rather than from right behind.
const REARS: f64 = 0.55;
/// Kept between the camera and what is behind it.
const CLEAR: f64 = 0.45;
/// How much of its way has to be clear, and the degrees it goes up to find that.
const ENOUGH: f64 = 0.7;
const LIFTS: [f32; 5] = [14.0, 28.0, 42.0, 56.0, 72.0];
/// Blocks a tick at the speed of sound, and at the very top.
const SOUND: f64 = 17.15;
const TOP: f64 = 33.5;

/// How hard something that began so many ticks ago still kicks: up to 1 at `at`, then away.
fn kick(since: f32, at: f32) -> f32 {
    let t = (since / at).min(12.0);
    t * (1.0 - t).exp()
}

/// `base`, turned so far of the way from where it looks to `way`, the short way round.
fn rears(base: Turn, way: P, by: f64) -> Turn {
    let a = base.ahead();
    let across = [a[1] * way[2] - a[2] * way[1], a[2] * way[0] - a[0] * way[2], a[0] * way[1] - a[1] * way[0]];
    let (sin, cos) = (across.iter().map(|v| v * v).sum::<f64>().sqrt(), (0..3).map(|i| a[i] * way[i]).sum::<f64>());
    // Straight ahead, or right behind, where any way round is as short.
    if sin < 1.0e-3 { base } else { base.within(Turn::round(across.map(|v| v / sin), sin.atan2(cos).to_degrees() * by)) }
}

impl Camera {
    pub fn view(&mut self, view: usize) {
        *self = Self { view, calm: self.calm, ..Self::default() };
    }

    /// `ticks` later: the picture of the pilot's jet. `sight` gives how much of a way is clear.
    pub fn follow(&mut self, p: &Pilot, stunt: bool, ticks: f32, sight: impl Fn(P, P) -> f64) -> Shot {
        let view = &VIEWS[self.view.min(VIEWS.len() - 1)];
        let jet = p.drawn();
        let [_, _, bank] = jet.angles(p.flight.yaw);
        if !self.begun {
            (self.begun, self.smooth, self.eased, self.room) = (true, p.go, jet, 1.0);
            (self.since, self.was) = ([1000.0; 2], [p.flight.burner, p.speed() > SOUND]);
            self.heading = jet.angles(p.flight.yaw)[0];
        }
        let speed = p.speed();
        let quick = part(ticks, SMOOTHS);
        self.smooth = std::array::from_fn(|i| self.smooth[i] + (p.go[i] - self.smooth[i]) * f64::from(quick));
        let mut shift: P = std::array::from_fn(|i| (p.go[i] - self.smooth[i]) * SHIFTS);
        let long = shift.iter().map(|v| v * v).sum::<f64>().sqrt();
        if long > SHIFT {
            shift = shift.map(|v| v * SHIFT / long);
        }
        let shown = p.shown();
        let middle = [shown[0], shown[1] + AXIS, shown[2]];

        // Wider the faster it goes, and nearer: the jet stays as large and the land flies apart. The
        // burner throws the jet forward, and the camera has to catch up with it.
        let t = rules::tuning(p.flight.craft, p.flight.mode);
        let fast = (speed / t.burner).clamp(0.0, 1.0) as f32;
        let over = ((speed - t.burner) / (TOP - t.burner)).clamp(0.0, 1.0).sqrt() as f32;
        let burns = p.flight.burner && !p.grounded;
        let now = [p.flight.burner, speed > SOUND];
        for i in 0..2 {
            self.since[i] = if now[i] && !self.was[i] { 0.0 } else { self.since[i] + ticks };
        }
        self.was = now;
        self.time = (self.time + ticks) % 100_000.0;
        let stirs = if self.calm { 0.0 } else { 1.0 };
        let kicked = (kick(self.since[0], 5.0) + kick(self.since[1], 4.0) * 0.8) * stirs;
        let wide = fast * fast * 0.10 + if burns { 0.06 } else { 0.0 } + over * 0.24;
        self.wide += (wide - self.wide) * part(ticks, 6.0);
        let more = f64::from(fast) * 1.2 + if burns { 1.0 } else { 0.0 } - f64::from(over) * 3.6;
        self.more += (more - self.more) * f64::from(part(ticks, 5.0));

        if view.kind == Kind::Place {
            return self.passes(p, middle, &sight);
        }
        let base = match (view.kind, stunt) {
            (Kind::Steady, true) => {
                // Behind the jet's heading, but not through a loop, where that turns about and back.
                let nose = jet.ahead();
                if nose[0].hypot(nose[2]) > 0.3 && jet.up()[1] > 0.15 {
                    let yaw = jet.angles(self.heading)[0];
                    self.heading = rules::wrap(self.heading + rules::wrap(yaw - self.heading) * part(ticks, 3.0));
                }
                Turn::new(self.heading, 4.0, 0.0)
            }
            (_, true) => {
                self.eased = self.eased.toward(jet, part(ticks, FOLLOWS).into());
                self.eased
            }
            (kind, false) => {
                // On the ground it looks a little down on the jet.
                let lean = if kind == Kind::Steady { 0.0 } else { rules::wrap(bank).clamp(-80.0, 80.0) * LEANS };
                self.lean += (lean - self.lean) * part(ticks, 2.2);
                p.aim.look.pull(0.0, self.lean)
            }
        };
        self.loose += (p.flight.loose - self.loose) * part(ticks, 3.0);
        let base = if self.loose < 0.01 { base } else { rears(base, p.flight.way, REARS * f64::from(self.loose)) };
        // The jet stays in the picture as it moves in it: less so from the side.
        let share = if view.aside == 0.0 { 1.0 } else { 0.5 };
        // The air shakes it a little, never the jet: that stays where the finger has it.
        let shakes = f64::from((fast * 0.02 + over * 0.05) * stirs + kicked * 0.10);
        let wave = |a: f32, b: f32| f64::from((self.time * a).sin() + (self.time * b + 1.3).sin()) * shakes;
        // A longer jet is seen from further off.
        let long = p.flight.craft.frame().back;
        let back = view.back * long + (self.more + f64::from(kicked) * 3.4) * (view.back / 15.5).min(1.6);
        let off = [wave(1.9, 3.1), view.up * long - f64::from(over) * 0.5 + wave(2.3, 3.7), -back];
        // Where it stands `lift` degrees higher, how it is turned there, and how much of the way is clear.
        let [round, over] = self.orbit;
        let stand = |lift: f32| {
            let turn = base.aside(view.aside + round).pull(view.down + lift + over, 0.0);
            let eye = turn.apply(off);
            let to: P = std::array::from_fn(|i| middle[i] + eye[i] - shift[i] * share);
            let far = (0..3).map(|i| (to[i] - middle[i]).powi(2)).sum::<f64>().sqrt().max(1.0e-6);
            (turn, to, ((sight(middle, to) * far - CLEAR) / far).clamp(0.12, 1.0))
        };
        // A hill in the way: up over it, rather than into the jet.
        let level = stand(0.0);
        let high = if level.2 >= ENOUGH {
            0.0
        } else {
            LIFTS.into_iter().find(|l| stand(*l).2 >= ENOUGH).unwrap_or(LIFTS[LIFTS.len() - 1])
        };
        self.lift += (high - self.lift) * part(ticks, if high > self.lift { 2.5 } else { 8.0 });
        if self.lift < 0.05 {
            self.lift = 0.0;
        }
        let (turn, to, clear) = if self.lift > 0.0 { stand(self.lift) } else { level };
        // In at once, out again bit by bit.
        self.room = if clear < self.room { clear } else { self.room + (clear - self.room) * f64::from(part(ticks, 5.0)) };
        let at = std::array::from_fn(|i| middle[i] + (to[i] - middle[i]) * self.room);
        Shot { at, turn, wide: self.wide + kicked * 0.09 }
    }

    /// From a place ahead of the jet, until it has gone well past.
    fn passes(&mut self, p: &Pilot, middle: P, sight: &impl Fn(P, P) -> f64) -> Shot {
        let far = |a: P, b: P| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
        let speed = p.go.iter().map(|v| v * v).sum::<f64>().sqrt();
        let ahead = (speed * 24.0).clamp(26.0, 150.0);
        if self.place.is_none_or(|at| far(at, middle) > ahead * 1.25) {
            let way = if speed > 0.05 { p.go.map(|v| v / speed) } else { p.drawn().ahead() };
            let side = [-way[2], 0.0, way[0]];
            let level = side[0].hypot(side[2]).max(0.2);
            let out = 7.0 * p.flight.craft.frame().back + speed.min(4.0) * 1.5;
            let to = std::array::from_fn(|i| middle[i] + way[i] * ahead + side[i] / level * out + if i == 1 { 2.0 } else { 0.0 });
            let clear = (sight(middle, to) - 0.03).max(0.1);
            self.place = Some(std::array::from_fn(|i| middle[i] + (to[i] - middle[i]) * clear));
        }
        let at = self.place.unwrap_or(middle);
        let to: P = std::array::from_fn(|i| middle[i] - at[i]);
        let long = far(at, middle).max(1.0e-6);
        let pitch = -(to[1] / long).clamp(-1.0, 1.0).asin().to_degrees() as f32;
        let yaw = (-to[0]).atan2(to[2]).to_degrees() as f32;
        // Drawn nearer from far off.
        let wide = (18.0 / long).clamp(0.35, 1.0) as f32 - 1.0;
        Shot { at, turn: Turn::new(yaw, pitch, 0.0), wide }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        aim::angle,
        pilot::{Hands, Land},
        rules::Flight,
    };
    use super::*;

    struct Sky;
    impl Land for Sky {
        fn solids(&self, _: P, _: P) -> Vec<[P; 2]> {
            Vec::new()
        }
        fn bars(&self, _: P, _: P) -> Option<(P, bool)> {
            None
        }
        fn height(&self, _: f64, _: f64) -> Option<f64> {
            Some(0.0)
        }
        fn water(&self, _: P) -> bool {
            false
        }
        fn sky(&self, _: f64) -> bool {
            true
        }
    }
    fn cruising(mode: u8) -> Pilot {
        Pilot::new([0.0, 200.0, 0.0], Flight { throttle: 1.0, speed: rules::tuning(Default::default(), mode).dry, mode, ..Default::default() }, false)
    }
    /// Where the jet's middle is in the picture: degrees right and down of its middle, and how far.
    fn seen(s: &Shot, p: &Pilot) -> [f64; 3] {
        let m = p.shown();
        let v = s.turn.undo([m[0] - s.at[0], m[1] + AXIS - s.at[1], m[2] - s.at[2]]);
        [(-v[0]).atan2(v[2]).to_degrees(), (-v[1]).atan2(v[2]).to_degrees(), v[2]]
    }

    #[test]
    fn every_view_keeps_the_jet_in_the_picture_whatever_it_does() {
        for view in 0..VIEWS.len() {
            for stunt in [false, true] {
                for mode in [1, 2] {
                    let (mut c, mut p) = (Camera::default(), cruising(mode));
                    c.view(view);
                    let mut dice = 5u32;
                    let mut roll = || {
                        dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        (dice >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
                    };
                    let (mut drag, mut side) = ([0.0; 2], 0.0);
                    for n in 0..2400 {
                        if n % 40 == 0 {
                            (drag, side) = ([roll() * 9.0, roll() * 9.0], roll());
                        }
                        p.at[1] = p.at[1].max(100.0);
                        p.fly(&Sky, None, Hands { drag, side, push: 1.0, mode, stunt }, 1.0 / 3.0);
                        let s = c.follow(&p, stunt, 1.0 / 3.0, |_, _| 1.0);
                        let [x, y, far] = seen(&s, &p);
                        let zoom = if VIEWS[view].kind == Kind::Place { 0.5 } else { 34.0 };
                        assert!(x.abs() < zoom && y.abs() < zoom && far > 1.0, "{} {stunt}: {x} {y} {far}", VIEWS[view].name);
                    }
                }
            }
        }
    }

    #[test]
    fn the_picture_turns_with_the_finger_at_once() {
        let (mut c, mut p) = (Camera::default(), cruising(1));
        for _ in 0..60 {
            p.fly(&Sky, None, Hands { mode: 1, ..Hands::default() }, 1.0 / 3.0);
            c.follow(&p, false, 1.0 / 3.0, |_, _| 1.0);
        }
        let before = c.follow(&p, false, 0.0, |_, _| 1.0);
        p.fly(&Sky, None, Hands { drag: [20.0, 0.0], mode: 1, ..Hands::default() }, 1.0 / 3.0);
        let after = c.follow(&p, false, 1.0 / 3.0, |_, _| 1.0);
        let turned = angle(before.turn.ahead(), after.turn.ahead());
        assert!((turned - 20.0 * super::super::aim::LOOKS).abs() < 0.5, "{turned}");
        // And the jet is still seen near the middle.
        let [x, y, _] = seen(&after, &p);
        assert!(x.abs() < 3.0 && y.abs() < 25.0, "{x} {y}");
    }

    #[test]
    fn it_comes_in_front_of_a_wall_and_goes_back_smoothly() {
        let (mut c, p) = (Camera::default(), cruising(1));
        let far = |s: &Shot| seen(s, &p)[2];
        let open = far(&c.follow(&p, false, 1.0, |_, _| 1.0));
        let near = far(&c.follow(&p, false, 0.1, |_, _| 0.4));
        assert!(near < open * 0.45, "{near} {open}");
        let then = far(&c.follow(&p, false, 0.3, |_, _| 1.0));
        assert!(then > near && then < near + open * 0.2);
        for _ in 0..200 {
            c.follow(&p, false, 0.3, |_, _| 1.0);
        }
        assert!((far(&c.follow(&p, false, 0.3, |_, _| 1.0)) - open).abs() < 1.5);
    }

    #[test]
    fn a_hill_behind_the_jet_lifts_the_camera_over_it() {
        let parked = Pilot::new([0.0, 64.0, 0.0], Flight { mode: 2, down: true, ..Flight::default() }, true);
        for view in 0..5 {
            let mut c = Camera::default();
            c.view(view);
            // Blocked wherever it is not steeply over the jet.
            let hill = |a: P, b: P| if b[1] - a[1] > 0.55 * (b[0] - a[0]).hypot(b[2] - a[2]) { 1.0 } else { 0.1 };
            let mut last = c.follow(&parked, false, 1.0, hill);
            for n in 0..60 {
                let s = c.follow(&parked, false, 1.0, hill);
                let to: P = std::array::from_fn(|i| [0.0, 64.0 + AXIS, 0.0][i] - s.at[i]);
                let far = to.iter().map(|v| v * v).sum::<f64>().sqrt();
                // The jet is as near the picture's middle as from anywhere.
                let seen = (0..3).map(|i| to[i] / far * s.turn.ahead()[i]).sum::<f64>();
                assert!(seen > 0.93, "{}: {seen}", VIEWS[view].name);
                if n > 40 {
                    assert!(far > 9.0 && s.at[1] > 64.0 + AXIS + 5.0, "{}: {far} {:?}", VIEWS[view].name, s.at);
                }
                assert!(last.turn.off(s.turn) < 25.0);
                last = s;
            }
            // And down again when it is gone.
            for _ in 0..80 {
                last = c.follow(&parked, false, 1.0, |_, _| 1.0);
            }
            assert!(c.lift == 0.0 && c.room > 0.95, "{} {}", c.lift, c.room);
        }
    }

    #[test]
    fn the_burner_is_felt_and_no_view_is_wild() {
        let (mut c, mut p) = (Camera::default(), cruising(1));
        let mut last = c.follow(&p, false, 0.0, |_, _| 1.0);
        assert!(last.wide.abs() < 0.01);
        (p.flight.burner, p.flight.armed) = (true, true);
        for _ in 0..300 {
            p.fly(&Sky, None, Hands { push: 1.0, mode: 1, ..Hands::default() }, 1.0 / 3.0);
            let s = c.follow(&p, false, 1.0 / 3.0, |_, _| 1.0);
            assert!((s.wide - last.wide).abs() < 0.025);
            last = s;
        }
        assert!((0.12..0.25).contains(&last.wide), "{}", last.wide);
    }
}
