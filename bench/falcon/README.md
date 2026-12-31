# Falcon Bench

Benchmarks the **Falcon** client. There are two tools, because Falcon's phone app has no way to add mods yet:

| You play on | Use |
| --- | --- |
| A PC (Windows, Linux, Mac) | `falcon-bench.wasm`, a mod |
| An Android phone | `falcon-phone.sh`, a script that starts the benchmark hidden in Falcon itself |

## On a PC: the mod

It needs Falcon 1.5.0 or newer.

1. In Falcon open **Mods** and press **Open Mods Folder**. Put `falcon-bench.wasm` in there and start Falcon again.
2. In Video Settings turn **VSync** off and set **Max Framerate** to Unlimited. A mod can't do that for you.
3. Make a new world with the seed **1234**, used for nothing else, and open it.
4. Press **F9**, then leave it alone until the results are there.

| Command | |
| --- | --- |
| `/bench:run` or F9 | All of it, about 3 minutes |
| `/bench:quick` | Only the four flights, about 1 minute |
| `/bench:stop` or F9 | Stops it, and puts you back |
| `/bench:show`, `/bench:close` | The last results again |

Run it twice and take the second result: during the first one Falcon is still making the far land of these places.

The results are also in the log: the **Logs** page of Falcon's launcher has a Copy button.

**What it measures:** average FPS, 1% low and slowest frame over a village, a forest, an ocean and a mountain, with 200 mobs,
with particles, and with 8192 blocks that change five times a second. Then how fast new land is made, how fast land comes
back, and how smooth it is meanwhile.

**Next to Starling Bench:** the four flights are the same ones, over the same land, at the same speed. Compare those, with the
same render distance and window size. The scenes with mobs, particles and blocks are built alike but not the same.

New land is counted from the moment the loading screen goes, because Falcon tells a mod nothing before that. If all of it is there
by then, it says "too fast to measure"; a larger render distance helps.

What Falcon keeps from a mod, so it is not here: processor, memory and storage tests, the time of a tick, rain, night, and
half resolution. A frame longer than 200 ms shows as `200+ ms`, and the average is a little kind when there are many of those.

## On a phone: the script

It needs Falcon 1.5.2 or newer, signed in, with a world made in it.

**From a PC:** switch on USB debugging on the phone, plug it in, and run this where `adb` is (on Windows in Git Bash):

```
sh falcon-phone.sh "New World"
```

**On the phone alone** (Android 11 or newer, on Wi-Fi), in [Termux](https://github.com/termux/termux-app):

```
curl -LO https://raw.githubusercontent.com/locklockerlc-jpg/Mobile-Fighters/claude/admiring-edison-bigxo1/bench/falcon/falcon-phone.sh
sh falcon-phone.sh "New World"
```

It installs `adb`, finds the phone, and asks for one thing: the 6 digits of the pairing code. Before that, switch on Android's **Developer options** (tap Settings > About phone >
Build number seven times), and in them **Wireless debugging**. Keep Settings next to Termux in split screen: Android closes the window
with the pairing code when you leave it.

It starts Falcon three times: standing, walking and flying for 40 seconds each. Press **Play** each time. It prints FPS, the worst 1%, the slowest frame,
the milliseconds of the processor and of the graphics chip, memory, and the battery's heat. Nothing in the world is saved.

## Build it

```
rustup target add wasm32-unknown-unknown
cargo test
python3 pack.py    # writes target/falcon-bench.wasm
```
