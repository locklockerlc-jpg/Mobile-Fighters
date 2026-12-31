# 🐷🏒 Pig Hockey controls for Starling

A touch layout for hitting a pig over the ice: dribble it softly, or W-tap and send it far.
Every button is one key. No macros, no auto-click, no aim help.

<img src="layout.png" alt="The stick and a W-TAP button on the left, HIT, W-TAP, SPRINT and JUMP on the right" width="700">

## Put it on your phone

**The quick way, with no Compile:** [download `pig-hockey.smod`](pig-hockey.smod?raw=true), tap it in your downloads, and
open it with **Starling**. It says *Touch controls imported*, and you have them.

Doesn't your phone offer Starling? Then open **H > Controls > Control Presets > Import** in the game, and pick the file.

**Or the way you add any mod:** copy the link above, paste it in the search box of **Mods**, and tap **Import .smod**.
Then **Play**, **Options > Mods > Compile**, and **Restart now**. The controls come on by themselves, once. After that you
can turn the mod off: the controls stay.

Then tap **SPRINT** once, so that it lights up. Opening the chat or a menu turns it off again.

Is turning too fast or too slow? Change **Touch Look Sensitivity** in the same H menu. To go back to your old
controls, pick **MCPE (Default)** under **H > Controls**.

## How to play

| You want | Do this |
|---|---|
| **A far shot** | Run at the pig, wait for the attack bar to fill, **HIT** |
| **Another far shot** | Quick tap on **W-TAP**, then **HIT**. Every time |
| **To dribble** | Just **HIT**, without W-TAP. Or turn **SPRINT** off: then every touch is soft |
| **A double hit** | A quick weak **HIT**, then **W-TAP**, then a full **HIT** within half a second |

- **Why W-TAP?** A sprinting hit sends the pig far, but it also ends your sprint, and your phone doesn't notice. Until
  you stop running forward for a moment, all your next hits are soft.
- **W-TAP presses S,** the walk-back key, so keep it short. A flick of the stick back to its middle does the same.
- **Aim while you hit:** slide your thumb on **HIT**, **W-TAP** or **JUMP** and the view turns with it.
- **Two thumbs are enough.** With more fingers, use the faint **W-TAP** and **HIT** at the top, and your right thumb
  never has to leave the aim. Two fingers on both HIT buttons at once count as one hit.

The double hit goes by Java's usual rule that a stronger hit still counts just after a weaker one. A server with its own
knockback can differ.

## Make it smooth

The layout has only 12 buttons and no shadows. What slows a phone down is the picture: turn shader packs off, then lower
**Resolution Scale** and the render distance in the video settings. Set **Attack Indicator** to **Crosshair** to see when
a hit is full.

## Change it

`python3 make.py` makes the `.smod`, the layout in it and the picture again from the list at its top. It checks that no
buttons overlap, that nothing sits on the hotbar or the scoreboard, and that one tap is never more than one hit. It follows
the rules of Starling 0.9.3's importer, but it does not run Starling. After a change, raise `EDITION` in `src/lib.rs`, or
phones that have the mod keep the layout they got before. `cargo test` tests the mod itself.
