---
name: remote-control
description: Plays Mobile Fighters by remote control in the real game (Minecraft Sunrise) - builds the mod, starts the game with it, flies the jet, takes pictures, hunts for bugs. Use it to try a change to the mod in the game, to look for or reproduce a bug, to take screenshots, or to judge the shape and paint of a jet, new or old.
---

# Remote control

`jet.py`, here, drives the real game through `sunrise-ctl`, Sunrise's own remote control. Its keys and
its mouse go the same way as a player's, so the mod cannot tell the difference. It only reaches a game on
this computer, and nothing of it is part of the mod or of the files that are published.

Run it from the mod's folder. `python3 .claude/skills/remote-control/jet.py help` lists every command.

## In a cloud session, or on any Linux computer

```sh
J="python3 .claude/skills/remote-control/jet.py"
$J setup --download-minecraft   # once: half a minute. It names the packages that are missing
$J start                        # builds the mod as it is now, opens the world "jettest"
$J test                         # the whole bug hunt, about five minutes. Or some: $J test eject missile
$J stop
```

- `setup` gets the game and the kit that `sunrise-mod.toml` is pinned to, and uses them only if Sunrise
  signed them. `--download-minecraft` is for people who own Minecraft: it gets the game's files from
  Mojang. Without it they come from the Minecraft that is installed here, or from `--minecraft DIR`.
- The network has to allow `github.com`, `piston-meta.mojang.com`, `piston-data.mojang.com`,
  `libraries.minecraft.net` and `resources.download.minecraft.net`. The cloud environment
  "mobile-fighters" does.
- Everything is kept in `~/.cache/mobile-fighters` (`MF_KIT`), pictures in its `shots` (`MF_SHOTS`).
- After a change to the mod: `stop`, then `start`. The game runs the code it was started with.
- There is no graphics card in the cloud. The game draws some 30 pictures a second there, and can hear
  from its own server late: it takes in about one of a mod's messages a picture. Send few, and bundle them. That finds bugs a quick computer hides, and it also fools tests.
  There is no sound either: `ctl status` counts under `heard` what would have been played.

## On your own PC

On Windows and Mac, `setup` and `start` do not work. Start Sunrise with the mod yourself, turn on
Settings > Tools > AI Agent > Agent Control, and open or make a creative world whose name begins with
`jettest`. Then `board`, `fly`, `test`, `model`, `shot`, `info` and `ctl` work as above, only that the
script cannot read which speed mode is chosen: choose Realistic and Easy before a test. (Nobody has tried
this way yet: it was all written and tested in the cloud.)

## Flying

```sh
$J board                        # a new runway with a jet on it, and into the jet
$J fly "down w; wait 6; level; steer 45 0; wait 2; info; shot turn; click right; up w"
$J fly "choose speed slow; choose camera wing; shot wing"
$J ctl looking-at               # any command of sunrise-ctl's own
```

Keys: W faster, S slower and brakes, A and D roll, left click cannon, right click missile, Space flares,
Ctrl speed mode, F5 camera, V look round, R smoke, B Easy or Stunt, E flight menu, Shift held: out.
`steer` is the mouse, in degrees. Weapons are locked while the jet stands still.

A jet that is let go of flies on by itself, 670 blocks a second or more, until somebody ends it.

## Hunting for bugs

- `--jet su57`, `--jet f16` or `--jet sr71` makes `board`, `model` and `test` take that jet in place of the F-22. After a
  change to what they share, run the hunt with all four, one after the other. The SR-71 has no weapons, so the tests
  that need one leave it out.
- `$J test list` names the tests. Each has its own runway, never used before. `BUG` is a check that
  failed, `??` a test that could not go on. The command ends with 1 if there was either.
- **A `BUG` is a suspicion.** Before it is reported, look at the picture, read the code it is about, and
  do it again. Many are the test's own fault: a missile over the wall, an old jet in the way, a message
  that came late.
- To find a cause, put `eprintln!` in a copy of the mod's folder, run `start` from in there, and read
  `$J log 200`. Never in the mod itself.
- A new test is a function `test_NAME` in `jet.py` that yields `(is it right, what was looked at)`.
- It builds and blows up only in worlds whose names begin with `jettest`. Keep it so. `connect`, `lan`,
  `friends` and `chat` of `sunrise-ctl` reach other people: only when the owner of the mod asks.

## A new jet

`$J model NAME` takes nine pictures of the parked jet: front, sides, back, above, below, nose, cockpit.
Compare them with photographs of the real one, change the shape, `stop`, `start`, and look again.

- `src/craft.rs` holds what differs between jets: a new one is a new `Craft` with its `Frame`. The compiler
  names every place that then has to know it.
- The shape and what can be hit are a file of its own (`src/f16.rs`, put together with `src/kit.rs`; the F-22's are `src/model.rs`
  and `src/hitbox.rs`), the paint a script (`tools/paint_f16.py`), how it flies `src/rules.rs`, its weapons
  `src/arms.rs`.
- It needs an item, a recipe, two pictures and two names: look for `f16` in `assets` and `data`. And a line
  in `JETS` in `jet.py`, for the tests.
- To see the shape without the game: `MF_JET=f16 MF_GEAR=1 MF_DUMP=FILE cargo test dump` writes every quad,
  and `MF_MISSILE=0` its first missile alone.
- The game leaves out every picture that is wider than 1024 or higher than 512, and what it is on is not
  drawn at all. The SR-71's paint is larger, so it comes in quarters (`Craft::painted`).
- The F-22 stays as it is, unless the owner of the mod asks.
- Afterwards run the whole of `$J test`, then `cargo test` and `cargo sunrise-mod check`.
