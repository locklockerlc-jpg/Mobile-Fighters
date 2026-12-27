# Helping with Mobile Fighters

Thanks for wanting to help! You don't have to write code for it.

## Without code

- **Found a bug?** [Fill in the bug form](https://github.com/locklockerlc-jpg/Mobile-Fighters/issues/new?template=bug.yml). A screenshot or a screen recording helps a lot.
- **Got an idea?** [Tell me about it](https://github.com/locklockerlc-jpg/Mobile-Fighters/issues/new?template=idea.yml).
- **Took a cool picture?** Share it in an issue. It may end up on the front page.

## With code

You need [Rust](https://rustup.rs) 1.95 or newer and [Sunrise's mod tool](https://github.com/sunrise-org/sunrise/blob/main/docs/modding/src/start/install-tool.md). Then:

```sh
git clone https://github.com/locklockerlc-jpg/Mobile-Fighters
cd Mobile-Fighters
cargo sunrise-mod check   # gets the game's kit, compiles the mod, looks over its files
cargo test                # flies the jet without the game: over 150 small tests
```

### Where things are

| File | What is in it |
|---|---|
| `src/rules.rs` | How the jet flies: speeds, turning, stalls, crashes |
| `src/aim.rs`, `src/feel.rs` | The two ways to steer: Easy and Stunt |
| `src/pilot.rs` | The pilot's own jet, as their phone or PC flies it at every frame |
| `src/camera.rs` | The six cameras |
| `src/ui.rs` | The jet buttons, the flight menu and the radar scope |
| `src/desk.rs` | What is different on a PC: the mouse, the keys and their names |
| `src/arms.rs` | Missiles on their way, flares and the laser |
| `src/warhead.rs`, `src/strike.rs` | What a missile breaks, and how a building comes down |
| `src/show.rs`, `src/brush.rs`, `src/effects.rs` | Flames, trails, clouds and explosions |
| `src/land.rs`, `src/radar.rs` | The land ahead of the loaded world, and the terrain radar |
| `src/voice.rs` | What the jet sounds like |
| `src/craft.rs` | What differs between the jets. A new one starts here |
| `src/model.rs`, `src/su57.rs`, `src/f16.rs`, `src/sr71.rs` | The shapes of the F-22, the Su-57, the F-16 and the SR-71 |
| `src/kit.rs` | What the shapes of the newer jets are put together from |
| `src/lib.rs` | Everything that touches the game |
| `tools/paint.py`, `tools/paint_su57.py`, `tools/paint_f16.py`, `tools/paint_sr71.py`, `tools/sounds.py` | Paint the jets and make every sound |

### Please keep to these

- **Only your own work.** No code, models, pictures or sounds from SKY ACES, from other mods, or from Minecraft itself.
- **Phones first.** Every button must work with a thumb, and nothing may make the game stutter. On a PC every button needs a key.
- **A test for every fix,** if it can be tested without the game.
- **One thing at a time.** Small pull requests are easier to check.

By sending a change you agree that it is shared under the [MIT license](LICENSE).
