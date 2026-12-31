//! Pig Hockey: gives Starling a touch layout, once, and does nothing else. It hands `layout.json` to
//! Starling's own import folder, as if the player had opened the file, and Starling makes a preset of
//! it beside the player's other controls and puts it on.
use mod_api::{self, ClientSetupContext, ClientSetupEvent, Hooks};
use std::{fs, io, path::Path};

const LAYOUT: &str = include_str!("../layout.json");
/// Goes up when the layout changes, so that a new one is handed over too.
const EDITION: &str = "3";

#[derive(Default)]
struct Mod;

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    fn client_setup(&self, game: &mut dyn ClientSetupContext, _: &mut ClientSetupEvent) {
        // Starling names its own folder here. A PC has none, and no touch controls either.
        if let Some(app) = std::env::var_os("SUNRISE_PRIVATE").filter(|f| !f.is_empty()) {
            hand_over(Path::new(&app), game.config_dir()).expect("the Pig Hockey controls");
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
}
