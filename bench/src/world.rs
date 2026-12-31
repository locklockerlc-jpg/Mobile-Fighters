//! The world's side of a run: it brings the player to the places, sets the scenes, and puts back
//! everything as it was.
use crate::plan::{Act, FLOOR, HALF, Pose};
use mod_api::*;

/// On every mob this mod makes, so that it takes away those and no others.
const TAG: &str = "starling_bench";
/// What the floor and what the walls are made of.
const STONE: &str = "minecraft:smooth_quartz";
const WALL: &str = "minecraft:glass";
/// The two kinds of block that the scene with block changes goes back and forth between.
const LEAVES: &str = "minecraft:oak_leaves[persistent=true]";
const LIGHT: &str = "minecraft:glowstone";
/// They are quiet, and none of them eats another.
const MOBS: [&str; 8] = ["cow", "sheep", "pig", "chicken", "horse", "donkey", "llama", "villager"];
/// 200 of them, some each tick so that the world does not stop for it.
const CROWD: i32 = 200;
const EACH: i32 = 20;
/// The rules a run sets, so that every run has the same.
const RULES: [(&str, &str); 6] = [
    ("advance_time", "false"),
    ("advance_weather", "false"),
    ("spawn_mobs", "false"),
    ("mob_drops", "false"),
    ("mob_griefing", "false"),
    ("spectators_generate_chunks", "true"),
];
/// The one player there is, wherever they are.
const PLAYER: &str = "@a[limit=1]";

/// How it was before the run.
#[derive(Clone, Debug, PartialEq)]
pub struct Before {
    dimension: String,
    at: [f64; 3],
    turn: [f32; 2],
    mode: &'static str,
    time: Option<i64>,
    rain: bool,
    thunder: bool,
    rules: Vec<(&'static str, String)>,
}

fn run(host: &mut dyn ServerHost, line: &str) -> bool {
    host.commands().run_command(line)
}

/// The player, if they are alone. With others there the run would be theirs too.
pub fn alone(host: &dyn ServerHost) -> Option<PlayerRef> {
    match host.players().server_players()[..] {
        [player] => Some(player),
        _ => None,
    }
}

pub fn seed(host: &mut dyn ServerHost) -> Option<i64> {
    let said = host.commands().run_command_with_output("seed").feedback.join(" ");
    said.split(|c: char| c != '-' && !c.is_ascii_digit()).rfind(|w| !w.is_empty())?.parse().ok()
}

/// Remembers how it is.
pub fn remember(host: &mut dyn ServerHost) -> Result<Before, &'static str> {
    let player = alone(host).ok_or("Play alone for a benchmark.")?;
    let body = player.entity();
    if body.vehicle(host).is_some() {
        return Err("Get out of what you ride first.");
    }
    if host.living(body).is_some_and(|l| l.health(host).is_none_or(|h| h <= 0.0)) {
        return Err("You need to be alive for a benchmark.");
    }
    let (Some(level), Some(at), Some(turn)) = (body.level(host), body.position(host), body.rotation(host)) else {
        return Err("The world is not ready yet.");
    };
    let mode = match player.game_mode(host) {
        Some(GameMode::Survival) => "survival",
        Some(GameMode::Creative) => "creative",
        Some(GameMode::Adventure) => "adventure",
        Some(GameMode::Spectator) => "spectator",
        _ => return Err("The world is not ready yet."),
    };
    let mut over = level;
    let _ = host.levels().visit_levels(&mut |l| {
        if l.dimension() == DimensionKey::OVERWORLD {
            over = l;
        }
        std::ops::ControlFlow::Continue(())
    });
    let rules = RULES
        .iter()
        .filter_map(|(rule, _)| Some((*rule, host.game_rule(&format!("minecraft:{rule}")).ok()?.to_string())))
        .collect();
    Ok(Before {
        dimension: level.dimension().id(host).map(str::to_owned).unwrap_or_else(|| "minecraft:overworld".into()),
        at,
        turn,
        mode,
        time: over.day_time(host),
        rain: over.is_raining(host) == Some(true),
        thunder: over.is_thundering(host) == Some(true),
        rules,
    })
}

/// Makes the world the same for every run: a clear noon that stays, and a player who is not in the way.
pub fn prepare(host: &mut dyn ServerHost) {
    for (rule, value) in RULES {
        run(host, &format!("gamerule {rule} {value}"));
    }
    run(host, &format!("gamemode spectator {PLAYER}"));
    night(host, false);
}

pub fn night(host: &mut dyn ServerHost, on: bool) {
    let (time, weather) = if on { (18_000, "rain") } else { (6000, "clear") };
    // The commands work on the level they are run in, and the console is in the overworld.
    run(host, &format!("time set {time}"));
    run(host, &format!("weather {weather}"));
}

pub fn go(host: &mut dyn ServerHost, to: Pose) {
    let [x, y, z] = to.at;
    let (yaw, pitch) = (to.yaw, to.pitch);
    run(host, &format!("execute in minecraft:overworld run tp {PLAYER} {x:.3} {y:.3} {z:.3} {yaw:.2} {pitch:.2}"));
}

/// The corners of a box over the floor, `edge` in from its edge, from `low` to `high` above it.
fn space(edge: i32, low: i32, high: i32) -> String {
    let ([x, y, z], far) = (FLOOR, HALF - edge);
    format!("{} {} {} {} {} {}", x - far, y + low, z - far, x + far - 1, y + high, z + far - 1)
}

/// The box in which the blocks change: 32 by 8 by 32.
fn changing() -> String {
    space(HALF - 16, 2, 9)
}

/// Ticks after which a scene over the floor has all it needs.
pub const SET: u32 = 60;

/// Builds the floor. False while the land is not there yet.
pub fn build(host: &mut dyn ServerHost, act: Act) -> bool {
    // Only where there is air: nothing that somebody built up here is lost.
    if !run(host, &format!("fill {} {STONE} keep", space(0, 0, 0))) {
        return false;
    }
    if act == Act::Crowd {
        for wall in walls() {
            run(host, &format!("fill {wall} {WALL} keep"));
        }
    }
    true
}

/// One tick of what goes on over the floor, `n` ticks after it was built.
pub fn act(host: &mut dyn ServerHost, act: Act, n: u32) {
    let ([x, y, z], n) = (FLOOR, n as i32);
    match act {
        Act::Crowd => {
            for i in ((n - 20) * EACH..(n - 19) * EACH).filter(|i| (0..CROWD).contains(i)) {
                // 20 by 10, two blocks apart.
                let (px, pz) = (x - 20 + i % 20 * 2, z - 18 + i / 20 * 4);
                let mob = MOBS[i as usize % MOBS.len()];
                let nbt = format!("{{Tags:[\"{TAG}\"],Silent:1b,Invulnerable:1b,PersistenceRequired:1b}}");
                run(host, &format!("summon minecraft:{mob} {px} {} {pz} {nbt}", y + 1));
            }
        }
        Act::Particles => {
            for (kind, count) in [("end_rod", 80), ("flame", 160), ("happy_villager", 80)] {
                run(host, &format!("particle minecraft:{kind} {x} {} {z} 9 3 9 0.02 {count} force", y + 7));
            }
        }
        Act::Blocks => {
            let all = changing();
            match n {
                1 => run(host, &format!("fill {all} {LIGHT} keep")),
                n if n % 8 == 0 => run(host, &format!("fill {all} {LEAVES} replace {LIGHT}")),
                n if n % 8 == 4 => run(host, &format!("fill {all} {LIGHT} replace {LEAVES}")),
                _ => true,
            };
        }
    }
}

/// The four walls that keep the crowd in, one block outside of where it walks.
fn walls() -> [String; 4] {
    let ([x, y, z], far) = (FLOOR, HALF);
    let (low, high) = (y + 1, y + 3);
    let (x0, x1, z0, z1) = (x - far, x + far - 1, z - far, z + far - 1);
    [
        format!("{x0} {low} {z0} {x1} {high} {z0}"),
        format!("{x0} {low} {z1} {x1} {high} {z1}"),
        format!("{x0} {low} {z0} {x0} {high} {z1}"),
        format!("{x1} {low} {z0} {x1} {high} {z1}"),
    ]
}

/// Takes away the mobs, the blocks and what they left. The land there has to be loaded.
fn clearing() -> Vec<String> {
    let ([x, y, z], far) = (FLOOR, HALF);
    let (w, all) = (far * 2, changing());
    let mut lines = vec![
        format!("kill @e[tag={TAG}]"),
        format!("kill @e[type=minecraft:item,x={},y={y},z={},dx={w},dy=20,dz={w}]", x - far, z - far),
        format!("fill {all} minecraft:air replace {LIGHT}"),
        format!("fill {all} minecraft:air replace {LEAVES}"),
    ];
    lines.extend(walls().map(|wall| format!("fill {wall} minecraft:air replace {WALL}")));
    lines.push(format!("fill {} minecraft:air replace {STONE}", space(0, 0, 0)));
    lines
}

pub fn clear(host: &mut dyn ServerHost) {
    for line in clearing() {
        run(host, &line);
    }
}

/// Keeps the land of the floor loaded, or lets it go: to clear it when the player may be elsewhere.
pub fn hold(host: &mut dyn ServerHost, on: bool) {
    let ([x, _, z], what) = (FLOOR, if on { "add" } else { "remove" });
    let (x0, x1, z0, z1) = (x - HALF, x + HALF - 1, z - HALF, z + HALF - 1);
    run(host, &format!("execute in minecraft:overworld run forceload {what} {x0} {z0} {x1} {z1}"));
}

impl Before {
    /// The commands that put it all back.
    pub fn undo(&self) -> Vec<String> {
        let ([x, y, z], [yaw, pitch]) = (self.at, self.turn);
        let mut lines = vec![
            format!("execute in {} run tp {PLAYER} {x} {y} {z} {yaw} {pitch}", self.dimension),
            format!("gamemode {} {PLAYER}", self.mode),
        ];
        lines.extend(self.time.map(|t| format!("time set {t}")));
        let weather = if self.thunder { "thunder" } else if self.rain { "rain" } else { "clear" };
        lines.push(format!("weather {weather}"));
        lines.extend(self.rules.iter().map(|(rule, value)| format!("gamerule {rule} {value}")));
        lines
    }
}

/// Runs what `Before::undo` gave, now or in a later game. Whether the player was there to be put back.
pub fn undo(host: &mut dyn ServerHost, lines: &[String]) -> bool {
    lines.iter().map(|line| run(host, line)).fold(None, |first, ran| first.or(Some(ran))).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers of a box, as blocks.
    fn size(space: &str) -> i32 {
        let n: Vec<i32> = space.split(' ').map(|n| n.parse().unwrap()).collect();
        (0..3).map(|i| n[i + 3] - n[i] + 1).product()
    }

    #[test]
    fn the_boxes_are_what_they_should_be_and_not_too_big() {
        assert_eq!(size(&space(0, 0, 0)), 48 * 48);
        assert_eq!(size(&changing()), 32 * 8 * 32);
        for wall in walls() {
            assert_eq!(size(&wall), 48 * 3);
        }
        // A fill of more than 32768 blocks is refused.
        assert!(size(&changing()) < 32_768);
        // The world ends at 320.
        assert!(changing().split(' ').nth(4).unwrap().parse::<i32>().unwrap() < 320);
    }

    #[test]
    fn it_is_put_back_as_it_was() {
        let before = Before {
            dimension: "minecraft:the_nether".into(),
            at: [1.5, 70.0, -8.25],
            turn: [90.0, -10.0],
            mode: "survival",
            time: Some(123_456),
            rain: true,
            thunder: false,
            rules: vec![("advance_time", "true".into())],
        };
        assert_eq!(before.undo(), [
            "execute in minecraft:the_nether run tp @a[limit=1] 1.5 70 -8.25 90 -10",
            "gamemode survival @a[limit=1]",
            "time set 123456",
            "weather rain",
            "gamerule advance_time true",
        ]);
    }
}
