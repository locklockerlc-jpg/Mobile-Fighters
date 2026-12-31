//! Pig Hockey: gives Starling a touch layout, once. It hands `layout.json` to Starling's own import
//! folder, as if the player had opened the file, and Starling makes a preset of it beside the player's
//! other controls and puts it on.
//!
//! Then it helps with the sprint that far shots need, each a setting of its own:
//! - **Smart SPRINT**: Starling lets go of a lit SPRINT button when a menu or the chat opens. This keeps
//!   the player sprinting after it closes.
//! - **Power bar** and **Sprint light**: what the next hit will be, drawn under the crosshair. They
//!   show only what the game already tells its player.
//! - **Auto W-tap**, off unless the player turns it on: after a hit of theirs it lets go of forward for
//!   a moment, so that the next hit is a sprinting one again. That is a macro, for servers whose owner
//!   allows it.
//!
//! It never aims and never hits.
//!
//! And `/rink` builds the practice rink in a world of the player's own, with an opponent: see `game`.
//! It is the server's half, so on someone else's server there is no such command.
mod brain;
mod game;
mod rink;

use mod_api::{
    self, AttackEntityEvent, ClientAttackTargetEvent, ClientHost, ClientPlayerLoggingOutEvent, ClientSetupContext,
    ClientSetupEvent, ClientTickPostEvent, DrawContext, Flow, GuiLayerPlacement, Hooks, HudMode,
    LevelTickPreEvent, HostSide, MovementInputUpdateEvent, RegisterCommandsEvent, RegisterGuiLayersEvent, Registrar, RegistrationContext,
    ScreenOpening, ScreenOpeningEvent, ServerHost, ServerStoppedEvent, SettingKey, SettingSpec,
};
use std::{
    fs, io,
    path::Path,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, AtomicU8, Ordering::Relaxed},
    },
};

const LAYOUT: &str = include_str!("../layout.json");
/// Goes up when the layout changes, so that a new one is handed over too.
const EDITION: &str = "3";
/// How many ticks forward is let go after a hit.
const LET_GO: u8 = 2;
/// A sprinting hit sends its target far, and ends the sprint, only above this strength.
const STRONG: f32 = 0.9;

const GREEN: u32 = 0xFF_55FF55;
const YELLOW: u32 = 0xFF_FFD25A;
const GREY: u32 = 0xFF_B8B8B8;

struct Keys {
    smart: SettingKey,
    bar: SettingKey,
    light: SettingKey,
    auto: SettingKey,
}

#[derive(Default)]
struct State {
    keys: OnceLock<Keys>,
    sprint: Sprint,
    /// The ticks that forward is still let go.
    left: AtomicU8,
    /// A far hit has ended the sprint for the server, while here the player still runs.
    spent: AtomicBool,
}

impl State {
    fn on(&self, game: &dyn ClientHost, key: fn(&Keys) -> SettingKey) -> bool {
        self.keys.get().is_some_and(|keys| game.setting_bool(key(keys)).unwrap_or(false))
    }

    /// Under the crosshair, and under the game's own attack mark there.
    fn draw(&self, game: &dyn ClientHost, draw: &mut dyn DrawContext) {
        let (bar, light) = (self.on(game, |k| k.bar), self.on(game, |k| k.light));
        if !(bar || light)
            || game.hud_mode() != HudMode::AllVisible
            || game.observed_screen_id().is_some()
        {
            return;
        }
        let Some(me) = game.local_player().filter(|me| me.is_spectator(game) != Some(true)) else {
            return;
        };
        let [w, h] = draw.size();
        let (middle, mut y) = ((w / 2.0).floor(), (h / 2.0).floor() + 20.0);
        if bar {
            let power = me.attack_strength_scale(game, 0.5).unwrap_or(1.0).clamp(0.0, 1.0);
            draw.fill([middle - 21.0, y - 1.0, 42.0, 6.0], 0xB0_000000);
            let colour = if power < 1.0 { YELLOW } else { GREEN };
            draw.fill([middle - 20.0, y, (40.0 * power).round(), 4.0], colour);
            y += 8.0;
        }
        if light {
            let far = me.entity().is_sprinting(game) == Some(true) && !self.spent.load(Relaxed);
            let (word, colour) = if far { ("FAR", GREEN) } else { ("SOFT", GREY) };
            let x = (middle - draw.text_width(word) / 2.0).round();
            draw.text(word, [x, y], colour, true);
        }
    }
}

/// Keeps a lit SPRINT button's sprint over a menu.
#[derive(Default)]
struct Sprint {
    /// The key at the last look in the world.
    down: AtomicBool,
    /// It was down when a screen opened, and has not been touched since.
    kept: AtomicBool,
}

impl Sprint {
    fn screen_opens(&self) {
        if self.down.load(Relaxed) {
            self.kept.store(true, Relaxed);
        }
    }

    /// Whether to sprint, with the key as it is now. The player's next press takes over again.
    fn look(&self, down: bool) -> bool {
        self.down.store(down, Relaxed);
        if down {
            self.kept.store(false, Relaxed);
        }
        down || self.kept.load(Relaxed)
    }

    fn forget(&self) {
        self.down.store(false, Relaxed);
        self.kept.store(false, Relaxed);
    }
}

#[derive(Default)]
struct Mod(Arc<State>, Arc<game::Rink>);

/// Starling names its own folder here. A PC has none, and no touch controls either.
fn starling() -> Option<std::ffi::OsString> {
    std::env::var_os("SUNRISE_PRIVATE").filter(|f| !f.is_empty())
}

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let mut setting = |key: &str, on| {
            let label = format!("pig_hockey.{key}");
            let tooltip = format!("{label}.tooltip");
            r.register_setting(SettingSpec::toggle(key, label, on).tooltip(tooltip))
                .expect("a setting of Pig Hockey")
        };
        let _ = self.0.keys.set(Keys {
            smart: setting("smart_sprint", true),
            bar: setting("power_bar", true),
            light: setting("sprint_light", true),
            auto: setting("auto_w_tap", false),
        });
    }

    fn register_gui_layers(&self, _: &RegistrationContext, event: &mut RegisterGuiLayersEvent<'_>) {
        let state = self.0.clone();
        event.layers.register(
            "pig_hockey:next_hit".into(),
            GuiLayerPlacement::Above("minecraft:crosshair".into()),
            Box::new(move |game, draw| state.draw(game, draw)),
        );
    }

    fn client_setup(&self, game: &mut dyn ClientSetupContext, _: &mut ClientSetupEvent) {
        if let Some(app) = starling() {
            hand_over(Path::new(&app), game.config_dir()).expect("the Pig Hockey controls");
        }
    }

    fn screen_opening(
        &self,
        game: &dyn ClientHost,
        _: &mut ScreenOpeningEvent<'_>,
    ) -> Option<ScreenOpening> {
        // A PC's key is held, not lit: letting go of it in a menu means what it says.
        if starling().is_some() && self.0.on(game, |k| k.smart) {
            self.0.sprint.screen_opens();
        }
        None
    }

    fn client_player_logging_out(
        &self,
        _: &mut dyn ClientHost,
        _: &mut ClientPlayerLoggingOutEvent,
    ) {
        self.0.sprint.forget();
    }

    /// The player's own hit goes out now. It keeps its sprint: forward is let go only after it.
    fn client_attack_target(
        &self,
        game: &mut dyn ClientHost,
        hit: &mut ClientAttackTargetEvent<'_>,
    ) -> Flow {
        if hit.targets.is_empty() {
            return Flow::Continue;
        }
        if self.0.on(game, |k| k.auto) {
            self.0.left.store(LET_GO, Relaxed);
        }
        if let Some(me) = game.local_player()
            && me.entity().is_sprinting(game) == Some(true)
            && me.attack_strength_scale(game, 0.5).is_some_and(|power| power > STRONG)
        {
            self.0.spent.store(true, Relaxed);
        }
        Flow::Continue
    }

    /// The server hears of the sprint once a tick, at its end. One that stops and starts again
    /// within a tick, as after a hit on a player, is no news to it.
    fn client_tick_post(&self, game: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let runs = game.local_player().and_then(|me| me.entity().is_sprinting(game));
        if runs != Some(true) {
            self.0.spent.store(false, Relaxed);
        }
    }

    fn register_commands(&self, _: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        game::commands(&self.1, event);
    }

    fn level_tick_pre(&self, side: HostSide, event: &mut LevelTickPreEvent) {
        if let HostSide::Server(host) = side {
            self.1.tick(host, event.level);
        }
    }

    fn attack_entity(&self, host: &mut dyn ServerHost, event: &mut AttackEntityEvent<'_>) -> Flow {
        self.1.hit(host, event.entity);
        Flow::Continue
    }

    fn server_stopped(&self, _: &mut dyn ServerHost, _: &mut ServerStoppedEvent) {
        self.1.forget();
    }

    fn movement_input_update(&self, game: &dyn ClientHost, event: &mut MovementInputUpdateEvent<'_>) {
        let keys = &mut event.input.key_presses;
        let sprint = self.0.sprint.look(keys.sprint);
        if self.0.on(game, |k| k.smart) {
            keys.sprint = sprint;
        }
        let left = self.0.left.load(Relaxed);
        if left == 0 {
            return;
        }
        self.0.left.store(left - 1, Relaxed);
        // With SPRINT off the player dribbles, and nothing would start the sprint again.
        if keys.sprint {
            keys.forward = false;
            event.input.move_vector[1] = event.input.move_vector[1].min(0.0);
        }
    }
}

/// Whether the layout was handed over now: only the first time, so that the player can change it,
/// delete it or go back to their old controls for good.
fn hand_over(app: &Path, config: &Path) -> io::Result<bool> {
    let note = config.join("pig_hockey.txt");
    if fs::read_to_string(&note).is_ok_and(|had| had.trim() == EDITION) {
        return Ok(false);
    }
    // The note comes first: if it can't be written, every start would add one more preset.
    fs::create_dir_all(config)?;
    fs::write(&note, EDITION)?;
    let put = || {
        let inbox = app.join("import-inbox");
        fs::create_dir_all(&inbox)?;
        // Starling leaves a `.part` alone until it has its real name, so it never reads half a file.
        let part = inbox.join("Pig Hockey.json.part");
        fs::write(&part, LAYOUT)?;
        fs::rename(&part, inbox.join("Pig Hockey.json"))
    };
    put().inspect_err(|_| {
        let _ = fs::remove_file(&note);
    })?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("pig-hockey-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_layout_is_handed_over_once() {
        let at = folder("once");
        let (app, config) = (at.join("app"), at.join("game/config"));
        assert!(hand_over(&app, &config).unwrap());
        let file = app.join("import-inbox/Pig Hockey.json");
        assert_eq!(fs::read_to_string(&file).unwrap(), LAYOUT);
        assert_eq!(fs::read_dir(app.join("import-inbox")).unwrap().count(), 1);
        // Starling takes the file away. The next start leaves the player's controls alone.
        fs::remove_file(&file).unwrap();
        assert!(!hand_over(&app, &config).unwrap());
        assert!(!file.exists());
        // An older edition's note doesn't hold a new layout back.
        fs::write(config.join("pig_hockey.txt"), "0").unwrap();
        assert!(hand_over(&app, &config).unwrap());
        fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn after_a_failure_the_next_start_tries_again() {
        let at = folder("again");
        let (app, config) = (at.join("app"), at.join("config"));
        fs::write(&app, "a file, where the folder should be").unwrap();
        assert!(hand_over(&app, &config).is_err());
        assert!(!config.join("pig_hockey.txt").exists());
        fs::remove_file(&app).unwrap();
        assert!(hand_over(&app, &config).unwrap());
        fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn a_menu_does_not_end_the_sprint() {
        let sprint = Sprint::default();
        // Off stays off, and so does one the player turned off themselves.
        sprint.screen_opens();
        assert!(!sprint.look(false));
        assert!(sprint.look(true));
        assert!(!sprint.look(false));
        // Lit, a menu lets go of it, and it goes on, over a second menu too.
        assert!(sprint.look(true));
        sprint.screen_opens();
        assert!(sprint.look(false));
        sprint.screen_opens();
        assert!(sprint.look(false));
        // The player's next press takes over: on, then off.
        assert!(sprint.look(true));
        assert!(!sprint.look(false));
    }
}
