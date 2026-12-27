//! What is different on a PC: a mouse in place of the finger, and a key for everything the phone
//! has a button or a menu for. No game types.

use super::ui::Icon;

/// Degrees of look for one the mouse turns someone on foot, set against the finger's: the same, so
/// that the sensitivity set for walking is right in the air, too.
pub const MOUSE: f32 = 1.0 / super::aim::LOOKS;
/// Ticks the key that gets the pilot out has to be held in the air. In many games it is the one for
/// more speed.
pub const LEAVES: u32 = 8;
/// The furthest up or down the pilot can look around, in degrees.
pub const STEEP: f32 = 75.0;

/// All that the keys do in the jet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Faster,
    Slower,
    Left,
    Right,
    Cannon,
    Missile,
    Flares,
    Speed,
    View,
    Smoke,
    Hands,
    Look,
    Menu,
    Eject,
}

/// This mod's own keys, by the names the game keeps them by, and where each is unless moved: they
/// are free in the game itself, and none is needed together with one that a window listens to.
pub const OWN: [(&str, &str); 3] = [("look", "key.keyboard.v"), ("smoke", "key.keyboard.r"), ("hands", "key.keyboard.b")];

/// A key of the game's, or of this mod's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Game(&'static str),
    Own(&'static str),
}

impl Does {
    pub const ALL: [Self; 14] = [
        Self::Faster,
        Self::Slower,
        Self::Left,
        Self::Right,
        Self::Cannon,
        Self::Missile,
        Self::Flares,
        Self::Speed,
        Self::View,
        Self::Smoke,
        Self::Hands,
        Self::Look,
        Self::Menu,
        Self::Eject,
    ];

    pub fn key(self) -> Key {
        match self {
            Self::Faster => Key::Game("key.forward"),
            Self::Slower => Key::Game("key.back"),
            Self::Left => Key::Game("key.left"),
            Self::Right => Key::Game("key.right"),
            Self::Cannon => Key::Game("key.attack"),
            Self::Missile => Key::Game("key.use"),
            Self::Flares => Key::Game("key.jump"),
            Self::Speed => Key::Game("key.sprint"),
            Self::View => Key::Game("key.togglePerspective"),
            Self::Menu => Key::Game("key.inventory"),
            Self::Eject => Key::Game("key.sneak"),
            Self::Look => Key::Own("look"),
            Self::Smoke => Key::Own("smoke"),
            Self::Hands => Key::Own("hands"),
        }
    }
}

/// The bar's keys, in its groups: the weapons, how it flies and looks, and out of it.
pub const BAR: [&[Does]; 3] =
    [&[Does::Cannon, Does::Missile, Does::Flares], &[Does::Speed, Does::View, Does::Look, Does::Smoke, Does::Hands], &[Does::Menu, Does::Eject]];

/// The bar of a jet, `armed` or not: one without a weapon has no keys for any.
pub fn bar(armed: bool) -> [&'static [Does]; 3] {
    let [arms, rest, out] = BAR;
    [if armed { arms } else { &[Does::Flares] }, rest, out]
}

/// A key's name, short enough for a key cap, and which of the mouse's buttons it is: 0 left, 1
/// right, 2 the wheel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cap {
    pub text: String,
    pub button: Option<u8>,
}

impl Cap {
    /// From what the key is bound to, and what the game calls that on this keyboard.
    pub fn new(binding: &str, label: &str) -> Self {
        let button = ["key.mouse.left", "key.mouse.right", "key.mouse.middle"].iter().position(|b| *b == binding);
        let short = match binding.strip_prefix("key.").unwrap_or(binding) {
            "mouse.left" => "LEFT CLICK",
            "mouse.right" => "RIGHT CLICK",
            "mouse.middle" => "WHEEL CLICK",
            "keyboard.left.shift" | "keyboard.right.shift" => "SHIFT",
            "keyboard.left.control" | "keyboard.right.control" => "CTRL",
            "keyboard.left.alt" | "keyboard.right.alt" => "ALT",
            "keyboard.caps.lock" => "CAPS",
            "keyboard.escape" => "ESC",
            "keyboard.backspace" => "BACK",
            "keyboard.page.up" => "PG UP",
            "keyboard.page.down" => "PG DN",
            "keyboard.unknown" => "NO KEY",
            _ => "",
        };
        let text = if short.is_empty() { label.trim().to_uppercase().chars().take(9).collect() } else { short.to_owned() };
        Self { text, button: button.map(|b| b as u8) }
    }
}

/// What all of them are called on this PC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Names([Cap; Does::ALL.len()]);

impl Names {
    /// `ask` tells what a key is bound to, and what the game calls that.
    pub fn new(ask: impl Fn(Key) -> Option<(String, String)>) -> Self {
        Self(Does::ALL.map(|d| ask(d.key()).map_or_else(|| Cap::new("key.keyboard.unknown", ""), |(b, l)| Cap::new(&b, &l))))
    }
    pub fn of(&self, does: Does) -> &Cap {
        &self.0[does as usize]
    }
    pub fn text(&self, does: Does) -> &str {
        &self.of(does).text
    }
}

/// What the bar shows of the jet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shows {
    pub mode: u8,
    pub view: u8,
    pub smoke: u8,
    pub stunt: bool,
}

impl Does {
    pub fn icon(self, s: Shows) -> Icon {
        match self {
            Self::Cannon => Icon::Cannon,
            Self::Missile => Icon::Missile,
            Self::Flares => Icon::Flares,
            Self::Speed => Icon::Speed(s.mode),
            Self::View => Icon::View(s.view),
            Self::Smoke => Icon::Smoke(s.smoke),
            Self::Hands => Icon::Hands(s.stunt),
            Self::Look => Icon::Look,
            Self::Menu => Icon::Menu,
            Self::Eject => Icon::Eject,
            _ => Icon::Key,
        }
    }
}

/// The keys a press of which does something once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Missile,
    Flares,
    Speed,
    Smoke,
    Hands,
}

impl Press {
    pub const ALL: [Self; 5] = [Self::Missile, Self::Flares, Self::Speed, Self::Smoke, Self::Hands];

    pub fn does(self) -> Does {
        match self {
            Self::Missile => Does::Missile,
            Self::Flares => Does::Flares,
            Self::Speed => Does::Speed,
            Self::Smoke => Does::Smoke,
            Self::Hands => Does::Hands,
        }
    }
}

/// One of each [`Press`], in that order.
pub type Presses = [bool; Press::ALL.len()];

/// The mouse and the keyboard as the jet has them. Looked at in every frame, for a quick press
/// falls between two ticks, and told by the game of the ones that are over before the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Desk {
    down: Presses,
    went: Presses,
    /// The cannon is held now, and was at some time since the last tick.
    pub holds: bool,
    fired: bool,
    /// The mouse looks around, in place of steering.
    pub looks: bool,
}

impl Desk {
    /// As they are in this frame.
    pub fn see(&mut self, down: Presses, cannon: bool, looks: bool) {
        for i in 0..down.len() {
            self.went[i] |= down[i] && !self.down[i];
        }
        (self.down, self.holds, self.looks) = (down, cannon, looks);
        self.fired |= cannon;
    }
    /// One went down.
    pub fn press(&mut self, which: Press) {
        (self.went[which as usize], self.down[which as usize]) = (true, true);
    }
    /// The mouse clicked, and may be up again before the next frame.
    pub fn click(&mut self, missile: bool) {
        if !missile {
            self.fired = true;
        } else if !self.is_down(Press::Missile) {
            self.press(Press::Missile);
        }
    }
    pub fn is_down(&self, which: Press) -> bool {
        self.down[which as usize]
    }
    /// What went down since the last tick, and whether the cannon fired.
    pub fn take(&mut self) -> (Presses, bool) {
        (std::mem::take(&mut self.went), std::mem::take(&mut self.fired))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_a_short_name() {
        let names = Names::new(|k| match k {
            Key::Game("key.attack") => Some(("key.mouse.left".into(), "Left Button".into())),
            Key::Game("key.use") => Some(("key.mouse.right".into(), "Right Button".into())),
            Key::Game("key.sneak") => Some(("key.keyboard.left.shift".into(), "Left Shift".into())),
            Key::Game("key.jump") => Some(("key.keyboard.space".into(), "Space".into())),
            // Where a French keyboard has its Z.
            Key::Game("key.forward") => Some(("key.keyboard.w".into(), "z".into())),
            Key::Game("key.left") => Some(("key.keyboard.unknown".into(), "Not Bound".into())),
            Key::Own(id) => OWN.iter().find(|o| o.0 == id).map(|o| (o.1.into(), o.1.rsplit('.').next().unwrap().into())),
            Key::Game(_) => None,
        });
        for (does, text, button) in [
            (Does::Cannon, "LEFT CLICK", Some(0)),
            (Does::Missile, "RIGHT CLICK", Some(1)),
            (Does::Eject, "SHIFT", None),
            (Does::Flares, "SPACE", None),
            (Does::Faster, "Z", None),
            (Does::Left, "NO KEY", None),
            (Does::Slower, "NO KEY", None),
            (Does::Look, "V", None),
            (Does::Smoke, "R", None),
            (Does::Hands, "B", None),
        ] {
            assert_eq!((names.text(does), names.of(does).button), (text, button), "{does:?}");
        }
        assert_eq!(Cap::new("key.keyboard.keypad.enter", "Keypad Enter").text.chars().count(), 9);
        for (i, does) in Does::ALL.into_iter().enumerate() {
            assert_eq!(does as usize, i);
        }
    }

    #[test]
    fn a_press_counts_once_however_short_it_was() {
        let only = |which: Press| Press::ALL.map(|p| p == which);
        let (mut d, up) = (Desk::default(), Presses::default());
        for (i, p) in Press::ALL.into_iter().enumerate() {
            assert_eq!(p as usize, i);
            d.see(only(p), false, false);
            d.see(only(p), false, false);
            assert_eq!(d.take(), (only(p), false));
            d.see(only(p), false, false);
            assert_eq!(d.take(), (up, false), "held on, it is no second press");
            // Down and up again between two ticks.
            d.see(up, false, false);
            d.see(only(p), true, false);
            d.see(up, false, false);
            assert_eq!(d.take(), (only(p), true));
            // Told of, and over before the next frame, or not.
            for next in [up, only(p)] {
                d.press(p);
                d.see(next, false, false);
                assert_eq!(d.take(), (only(p), false));
                d.see(next, false, false);
                assert_eq!(d.take(), (up, false));
            }
            d.see(up, false, false);
        }
        // The game tells of a click in the tick, when a frame may have seen it.
        d.see(only(Press::Missile), false, false);
        d.click(true);
        assert_eq!(d.take(), (only(Press::Missile), false));
        d.click(true);
        assert_eq!(d.take(), (up, false), "and of one held on again and again");
        d.click(false);
        assert_eq!(d.take(), (up, true));
    }

    #[test]
    fn the_bar_has_every_key_but_the_four_that_fly() {
        let on: Vec<_> = BAR.into_iter().flatten().copied().collect();
        for d in Does::ALL {
            let flying = matches!(d, Does::Faster | Does::Slower | Does::Left | Does::Right);
            assert_eq!(on.iter().filter(|o| **o == d).count(), usize::from(!flying), "{d:?}");
            assert_eq!(d.icon(Shows::default()) == Icon::Key, flying, "{d:?}");
        }
    }
}
