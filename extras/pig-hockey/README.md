# 🐷🏒 Pig Hockey controls for Starling

A touch layout for hitting a pig over the ice: dribble it softly, or W-tap and send it far.
Every button is one key. No macros, no auto-click, no aim help.

<img src="layout.png" alt="The stick and a W-TAP button on the left, HIT, W-TAP, SPRINT and JUMP on the right" width="700">

## Put it on your phone

1. Open [`pig-hockey.json`](pig-hockey.json) and tap **Download raw file**.
2. In Starling, open **H > Controls > Control Presets > Import**, and pick the file.
3. Tap **SPRINT** once, so that it lights up. Opening the chat or a menu turns it off again.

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

`python3 make.py` writes the layout and the picture again from the list at its top, and checks that no buttons overlap,
that nothing sits on the hotbar or the scoreboard, and that one tap is never more than one hit. It follows the rules of
Starling 0.9.3's importer, but it does not run Starling.
