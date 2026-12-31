# Starling Bench

Benchmarks **Starling** on your phone. It also runs in Sunrise on a PC, so the two can be compared.
For the **Falcon** client there is [Falcon Bench](falcon/), which flies the same flights.

## Install on your phone

1. Get `starling-bench.smod` onto the phone.
2. In Starling open **Options > Mods > Installed > + Import** and pick the file.
3. Press **Compile**, wait, then **Restart now**.

It is made for Starling 0.9.3 and 0.9.4.

## Run it

1. Make a new **creative** world with the seed **1234**, used for nothing else.
2. Open the game's menu and press **Benchmark** (or write `/bench` in the chat).
3. Choose a run, then leave the phone alone until the results open.

| Run | What it does | Takes about |
| --- | --- | --- |
| **Quick** | Four flights: village, forest, ocean, mountain | 2 to 4 minutes |
| **Everything** | All of the table below | 5 to 10 minutes |
| **Heat** | The same view for ten minutes, to see what heat does | 10 minutes |

Opening the menu stops a run. In every case you, the time, the weather and the rules of the world are put
back as they were, even if the app is closed in the middle: then it happens the next time you open the world.

## What it measures

| | |
| --- | --- |
| **Frames** | Average FPS, 1% low and slowest frame of each scene. The file also has the 0.1% low and more |
| **Scenes** | Village, forest, ocean, mountain, rain at night, 200 mobs, particles, 8192 blocks that change five times a second |
| **What holds it back** | The village once more at half the resolution: it tells whether the graphics chip or the processor is the limit |
| **World** | Making new land and reading saved land (chunks a second), and how long the world's ticks take |
| **Phone** | Processor (one core, all cores), memory speed, storage speed, memory used, cores busy |
| **Heat and battery** | Android's own heat level and how near its limit is, and the battery used, where the phone tells them |

**FPS** at the top is the average over the scenes, each counting the same. **1% low** is the rate over the
slowest 1 in 100 frames: it is what stutter looks like in a number.

The first four flights go over the places, and at the speed, of Sunrise's own `--benchmark standard`.

## Compare fairly

- Compare runs with the same render distance, resolution and shaders. The **Runs** page lists them, with the change since the run before.
- Let the phone cool down, close other apps, and use the same charger, or none, each time.
- The FPS limit and VSync are switched off during a run and come back after it. Some phones still hold the game to the screen's rate; the results say so when it looks like it.

**Copy result** copies it as text. The files are in the game's folder, in `benchmarks`: one to read, and one
in the format of Sunrise's benchmark reports.

## Build it

```
cargo sunrise-mod check   # looks it over with Sunrise's kit
cargo test
python3 pack.py           # writes target/starling-bench.smod
```
