# 🐷🏒 Pig Hockey controls for Starling

A touch layout for hitting a pig over the ice: dribble it softly, or W-tap and send it far.
Every button is one key. No auto-click, no aim help, and no macros unless you turn on [Auto W-tap](#auto-w-tap).

<img src="layout.png" alt="The stick and a W-TAP button on the left, HIT, W-TAP, SPRINT and JUMP on the right" width="700">

## Put it on your phone

**The quick way, with no Compile:** [download `pig-hockey.smod`](pig-hockey.smod?raw=true), tap it in your downloads, and
open it with **Starling**. It says *Touch controls imported*, and you have them.

Doesn't your phone offer Starling? Then open **H > Controls > Control Presets > Import** in the game, and pick the file.

**Or the way you add any mod:** copy the link above, paste it in the search box of **Mods**, and tap **Import .smod**.
Then **Play**, **Options > Mods > Compile**, and **Restart now**. The controls come on by themselves, once. If you turn
the mod off later, the controls stay.

Then tap **SPRINT** once, so that it lights up. Opening the chat or a menu turns the button off again,
but with the mod installed you keep sprinting.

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
- **Two thumbs are enough.** With more fingers, use the faint **W-TAP** and **HIT** at the top: they leave
  your aim alone, and your right thumb never has to leave it. Two fingers on both HIT buttons at once count as one hit.

## Aiming at players

Fair aim is your own aim, so nothing here aims for you or sticks to anyone. These make it steadier. Set them after you add
the controls, because Starling keeps the first two with each layout.

| Where | Set | Why |
|---|---|---|
| **H > Aiming** | **Gyroscope Aiming** on, **Gyroscope Sensitivity** 150% | Tilt the phone for the last few degrees. A thumb is too thick for those |
| **H > Recommended** | **Touch Look Sensitivity** 60% | At 100% a swipe over half the screen turns you 158 degrees. At 60% it is 95 |
| **Options > Accessibility Settings** | **FOV Effects** and **Damage Tilt** to 0, **View Bobbing** off | Every sprint, W-tap and hit you take moves the picture otherwise |
| **Options** | **FOV** 70 | A player looks 43% wider than at 90 |
| **Options > Video Settings** | **Attack Indicator**: **Crosshair** | With a sword, a mark shows when your hit is full and the player is in reach |

The numbers are a place to start. If you turn past players, go lower. If you can't keep up, go higher.

- **Thumb for the big turns, tilt for the small ones.** Bring the crosshair near them with a swipe, then finish with a tilt.
- **Hit with your right index finger** on the faint **HIT** at the top. It doesn't move your aim, and your thumb stays on it.
- **Start your swipes in the empty middle,** where the picture says *aim here*. A swipe that starts on **HIT** is a wasted hit.
- **Aim at the chest,** and keep the crosshair at that height when nobody is near.
- **Move with them.** When they step to a side, step the same way. Then your crosshair has less to do.
- **Wait for the bar.** One full hit on target beats three weak ones that miss.

To practise, run circles around a pig in a world of your own and keep the crosshair on it, first without hitting.

The double hit goes by Java's usual rule that a stronger hit still counts just after a weaker one. A server with its own
knockback can differ.

## Know what your next hit does

With the mod installed (the second way above), you see this under your crosshair:

- **The bar** fills after each hit. Yellow is still filling, **green is full**.
- **FAR** or **SOFT**: whether a full hit would send the pig far. **SOFT** means turn on **SPRINT**, or **W-TAP** first.

**Smart SPRINT** keeps you sprinting after you open the chat or a menu. Starling still draws the **SPRINT** button unlit
then, so trust the **FAR** light. To stop sprinting, tap **SPRINT** twice.

All three are on at first. Turn each one off in **Options > Mods > Pig Hockey > Config**. They need the mod to stay on.

## Practise: the rink

With the mod installed, open a world of your own and type **`/rink`** in the chat. It builds the rink high above you and
starts a match against **PigBot**. You shoot at the **red** end, and it shoots at the **black** one. A goal is
only the notch in the middle of the coloured zone, between the two dispensers: the pig must touch the wire. The pig
floats level with the glass all the time and slides as on ice, and only hits move it. You run below the glass, the pig
stops at it. You both get a **KB stick**, Knockback I: hold it to hit. A match lasts 240 seconds.

| Type | You get |
|---|---|
| `/rink easy`, `/rink normal`, `/rink hard` | A match. `/rink` alone is normal |
| `/rink solo` | Just you and the pig |
| `/rink stop` | The rink goes, and you are back where you were |

PigBot plays by a player's rules: the same reach, speed and hits, and it sees you a moment late. It aims where you are not,
steps into the way of your shots, remembers the side you like, and hits you off the pig.

The floor is measured from a picture of the real rink: 57 long from notch to notch. It is 23 wide, as its owner says,
both with the white lines. The stands and the board are only like it. You can't die there, and your items stay yours: only the KB stick goes
again. The rink needs open sky 262 blocks up, in the Overworld. On someone else's server there is no `/rink`.

## Auto W-tap

A setting of the mod, **off** until you turn it on: **Options > Mods > Pig Hockey > Config > Auto W-tap**. After each hit
of yours it lets go of forward for a moment, so the next hit is a far one too. You still aim and hit yourself.

**That is a macro.** Turn it on only where the owner of the server allows it, and off before you play anywhere else:
others may ban you. It works only while **SPRINT** is lit, so turn that off to dribble.

It needs the mod installed and compiled (the second way above), and the mod has to stay on. The quick way gives you
the buttons only.

## Make it smooth

The layout has only 12 buttons and no shadows. What slows a phone down is the picture: turn shader packs off, then lower
**Resolution Scale** and the render distance in the video settings. Set **Attack Indicator** to **Crosshair** to see when
a hit is full.

## Change it

`python3 make.py` makes the `.smod`, the layout in it and the picture again from the list at its top. It checks that no
buttons overlap, that nothing sits on the hotbar or the scoreboard, that one tap is never more than one hit, and that the
index fingers' taps leave the aim alone. It follows the rules of Starling 0.9.3's importer, but it does not run Starling.
After a change, raise `EDITION` in `src/lib.rs`, or phones that have the mod keep the layout they got before.
`cargo test` tests the mod itself.
