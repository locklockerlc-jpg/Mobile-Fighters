//! The rink, block for block where the pictures of the real one show it: the floor was measured from
//! above (its centre circle is nine blocks wide), the walls from the same picture's camera. It is
//! 57 by 27 with the lines. The stands
//! are in its style, and not measured.
//!
//! Places are from the middle of the ice: `x` along the rink, `z` across, `y` 0 is the ice itself.

use std::collections::{BTreeSet, HashSet};

/// Half the ice, to the middle of its last block.
pub const ICE: [i32; 2] = [22, 12];
/// A goal is the notch in the middle of each end, 5 wide and 2 deep: black at -x, red at +x. The wire
/// hangs in its second row, and this is where the middle of a pig is that touches it.
pub const GOAL: f64 = 26.05;
/// No further than this to the side.
pub const MOUTH: f64 = 2.5;
/// Where the middle of a pig stops at the glass.
pub const GLASS: [f64; 2] = [25.5, ICE[1] as f64 + 0.5];
/// Where the middle of a player stops at the walls.
pub const WALL: [f64; 2] = [30.2, ICE[1] as f64 + 4.2];
/// The highest block of the stands.
pub const TOP: i32 = 28;
/// How far out anything stands, an old one too.
pub const OUT: [i32; 2] = [50, 36];

pub type Block = ([i32; 3], &'static str);

/// Whether a player's feet can be here: the ice, its lines, and the bricks up to the wall.
fn inside(x: i32, z: i32) -> bool {
    x.abs() <= 30 && z.abs() <= ICE[1] + 4
}

/// The carpet that marks a place on the floor.
fn line(x: i32, z: i32) -> Option<&'static str> {
    const WHITE: Option<&str> = Some("minecraft:white_carpet");
    const BLACK: Option<&str> = Some("minecraft:black_carpet");
    const RED: Option<&str> = Some("minecraft:red_carpet");
    let (far, side, w) = (x.abs(), z.abs(), ICE[1]);
    if far <= 4 && side <= 4 {
        return match b"  WWWWW  \
             \x20WKKKKKW \
             WKKKKKKKW\
             WRKKKKKKW\
             WRRRWKKKW\
             WRRRRRRKW\
             WRRRRRRRW\
             \x20WRRRRRW \
             \x20 WWWWW  "[((z + 4) * 9 + x + 4) as usize]
        {
            b'W' => WHITE,
            b'K' => BLACK,
            b'R' => RED,
            _ => None,
        };
    }
    let zone = if x < 0 { BLACK } else { RED };
    match (far, side) {
        _ if side == w + 1 && far <= 26 => WHITE,
        _ if side > w => None,
        (0 | 23, _) => WHITE,
        (7 | 19, _) if side > w - 3 => WHITE,
        (13, _) if side > w - 2 => WHITE,
        (24..=25, _) | (26..=27, 0..=2) => zone,
        (26, _) | (27..=28, 3) | (28, 0..=2) => WHITE,
        _ => None,
    }
}

/// The glass hangs over the outer line, two blocks over the ice: players pass below it, the pig does not.
fn glass(x: i32, z: i32) -> bool {
    let (far, side) = (x.abs(), z.abs());
    (far <= 26 && side == ICE[1] + 1)
        || (far == 26 && (3..=ICE[1]).contains(&side))
        || (far == 27 && side == 3)
        || (far == 28 && side <= 3)
}

/// A pane that joins those beside it. It is set as it is, so it must know them.
fn pane(x: i32, z: i32) -> &'static str {
    match (glass(x + 1, z), glass(x - 1, z), glass(x, z + 1), glass(x, z - 1)) {
        (true, true, false, false) => "minecraft:glass_pane[east=true,west=true]",
        (false, false, true, true) => "minecraft:glass_pane[south=true,north=true]",
        (true, false, true, false) => "minecraft:glass_pane[east=true,south=true]",
        (true, false, false, true) => "minecraft:glass_pane[east=true,north=true]",
        (false, true, true, false) => "minecraft:glass_pane[west=true,south=true]",
        (false, true, false, true) => "minecraft:glass_pane[west=true,north=true]",
        _ => "minecraft:glass_pane[east=true,west=true,south=true,north=true]",
    }
}

/// Every place around a wall at these, and how far out it is.
fn around(wall: [i32; 2]) -> impl Iterator<Item = (i32, i32, i32)> {
    (-OUT[0]..=OUT[0]).flat_map(|x| (-OUT[1]..=OUT[1]).map(move |z| (x, z))).map(move |(x, z)| {
        let away = |v: i32, half: i32| f64::from((v.abs() - half).max(0));
        (x, z, away(x, wall[0]).hypot(away(z, wall[1])).round() as i32)
    })
}

/// Where versions 1.5 to 1.6.2 had their blocks. A rink of theirs may still be up, and must go.
fn old() -> BTreeSet<[i32; 3]> {
    let mut all = BTreeSet::new();
    // Half their ice across, and whether they had the first kind of stands.
    for (w, first) in [(12, true), (12, false), (10, false)] {
        for (x, z, d) in around([31, w + 4]) {
            let ys = match d {
                0 => 0..=7,
                1..=2 => 0..=0,
                3..=11 if first => d - 2..=d - 1,
                12..=18 if first => 11 + (d - 12) * 2..=(13 + (d - 12) * 2).min(25),
                _ if first => continue,
                3..=8 => d - 2..=d - 1,
                9 => 7..=11,
                10..=18 => d + 1..=d + 2,
                19 => 20..=25,
                _ => continue,
            };
            all.extend(ys.map(|y| [x, y, z]));
        }
    }
    // 1.6.2 was as now, but four blocks less wide.
    for (x, z, d) in around([31, 15]) {
        let ys = match d {
            0 => 0..=7,
            1..=2 => 4..=4,
            3..=8 => d + 1..=d + 2,
            9 => 10..=14,
            10..=18 => d + 4..=d + 5,
            19 => 23..=28,
            _ => continue,
        };
        all.extend(ys.map(|y| [x, y, z]));
    }
    all
}

/// Past this a pig is not on the rink any more.
pub fn out_of_play() -> [f64; 2] {
    [28.5, f64::from(ICE[1]) + 1.5]
}

/// Everything the rink is made of, and air where only an older one has something.
pub fn blocks() -> Vec<Block> {
    let mut all = Vec::new();
    let mut put = |x: i32, y: i32, z: i32, block| all.push(([x, y, z], block));
    const BRICKS: &str = "minecraft:deepslate_bricks";
    const TILES: &str = "minecraft:deepslate_tiles";
    let wall = [31, ICE[1] + 5];
    for x in -wall[0]..=wall[0] {
        for z in -wall[1]..=wall[1] {
            if !inside(x, z) {
                // One side is black, for the names of its sponsors.
                for y in 0..=5 {
                    put(x, y, z, if z == wall[1] && y > 0 { "minecraft:black_concrete" } else { BRICKS });
                }
                continue;
            }
            let mark = line(x, z);
            let ice = mark.is_some() || (x.abs() <= ICE[0] && z.abs() <= ICE[1]);
            put(x, 0, z, if ice { "minecraft:packed_ice" } else { TILES });
            if let Some(mark) = mark {
                put(x, 1, z, mark);
            }
            if glass(x, z) {
                put(x, 3, z, pane(x, z));
            }
            // Unseen lamps, so that no monster comes and the night does not matter.
            if x % 9 == 0 && z % 7 == 0 {
                put(x, 7, z, "minecraft:light[level=15]");
            }
        }
    }
    // Each goal's dispensers, a block over the glass and one to its sides, and the wire between them.
    for x in [-27, 27] {
        for z in [-4, 4] {
            put(x, 4, z, "minecraft:dispenser[facing=up]");
        }
        put(x, 4, -3, "minecraft:tripwire_hook[facing=south,attached=true]");
        put(x, 4, 3, "minecraft:tripwire_hook[facing=north,attached=true]");
        for z in -2..=2 {
            put(x, 4, z, "minecraft:tripwire[attached=true,north=true,south=true]");
        }
    }
    // The stands: two decks of seats around it all, with aisles.
    for (x, z, d) in around(wall) {
        let (far, side) = (x.abs() - wall[0], z.abs() - wall[1]);
        let seat = match (far > side, x > 0, z > 0) {
            (true, true, _) => "minecraft:deepslate_tile_stairs[facing=east]",
            (true, false, _) => "minecraft:deepslate_tile_stairs[facing=west]",
            (_, _, true) => "minecraft:deepslate_tile_stairs[facing=south]",
            _ => "minecraft:deepslate_tile_stairs[facing=north]",
        };
        let aisle = if far > side { z % 12 == 0 } else { x % 12 == 0 };
        match d {
            1..=2 => put(x, 4, z, BRICKS),
            3..=8 | 10..=18 => {
                let y = if d < 9 { d + 2 } else { d + 5 };
                // The front of a row: lamps in some, as the real one has.
                put(x, y - 1, z, if d % 4 == 2 { "minecraft:sea_lantern" } else { TILES });
                put(x, y, z, if aisle { "minecraft:polished_deepslate_slab" } else { seat });
            }
            9 => {
                for y in 10..=14 {
                    put(x, y, z, if y == 12 { "minecraft:sea_lantern" } else { "minecraft:black_concrete" });
                }
            }
            19 => {
                for y in 23..=TOP {
                    put(x, y, z, if y == 26 { "minecraft:sea_lantern" } else { TILES });
                }
            }
            _ => {}
        }
    }
    // The scoreboard that hangs over the middle.
    for x in -5..=5_i32 {
        for z in -3..=3_i32 {
            for y in 13..=18 {
                let edge = [x.abs() == 5, z.abs() == 3, y == 13 || y == 18];
                match edge.iter().filter(|e| **e).count() {
                    0 => {}
                    1 if edge[1] => put(x, y, z, "minecraft:black_concrete"),
                    1 if edge[0] => put(x, y, z, "minecraft:redstone_lamp[lit=true]"),
                    _ => put(x, y, z, TILES),
                }
            }
        }
    }
    let new: HashSet<_> = all.iter().map(|(at, _)| *at).collect();
    all.extend(old().into_iter().filter(|at| !new.contains(at)).map(|at| (at, "minecraft:air")));
    all
}

/// Whether a pig there is a goal.
pub fn goal(at: [f64; 2]) -> bool {
    at[0].abs() > GOAL && at[1].abs() < MOUTH
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn it_is_the_rink_of_the_pictures() {
        let all = blocks();
        let mut at = HashMap::new();
        for (place, block) in &all {
            assert!(at.insert(*place, *block).is_none(), "two blocks at {place:?}");
            let [x, y, z] = *place;
            assert!(x.abs() <= OUT[0] && z.abs() <= OUT[1] && (0..=TOP).contains(&y));
        }
        at.retain(|_, block| *block != "minecraft:air");
        assert!(all.len() < 70_000, "{} blocks", all.len());
        // 57 by 27 to the outside of its line, 45 by 25 of bare ice, and both halves the same but for the colours and the circle.
        let bare = (-30..=30).flat_map(|x| (-15..=15).map(move |z| (x, z))).filter(|&(x, z)| {
            at.get(&[x, 0, z]) == Some(&"minecraft:packed_ice") && !at.contains_key(&[x, 1, z])
        });
        assert!(bare.clone().all(|(x, z)| x.abs() <= 22 && z.abs() <= 12));
        assert!(bare.count() > 900);
        assert_eq!((at[&[26, 1, 13]], at.get(&[27, 1, 13]), at.get(&[26, 1, 14])), ("minecraft:white_carpet", None, None));
        assert_eq!((at[&[28, 1, 0]], at.get(&[29, 1, 0])), ("minecraft:white_carpet", None));
        // The glass is level, over the line and nothing else, with two blocks of room below it.
        for x in -30..=30 {
            for z in -16..=16 {
                let pane = at.get(&[x, 3, z]).is_some_and(|b| b.contains("glass_pane"));
                assert_eq!(pane, glass(x, z));
                assert!(!pane || at[&[x, 1, z]] == "minecraft:white_carpet" && !at.contains_key(&[x, 2, z]));
            }
        }
        for x in [-27, 27] {
            assert!([-4, 4].iter().all(|&z| at[&[x, 4, z]].contains("dispenser")));
            assert!((-2..=2).all(|z| at[&[x, 4, z]].contains("tripwire[")));
        }
        assert!(all.iter().filter(|b| b.1.contains("stairs")).count() > 2000);
        assert!(goal([26.1, 0.0]) && goal([-27.0, 2.4]) && !goal([27.0, 5.0]) && !goal([26.0, 0.0]));
        assert_eq!(at[&[0, 1, 0]], "minecraft:white_carpet");
        assert_eq!((at[&[0, 1, -3]], at[&[0, 1, 3]]), ("minecraft:black_carpet", "minecraft:red_carpet"));
        assert_eq!((at[&[-27, 1, 0]], at[&[27, 1, 0]]), ("minecraft:black_carpet", "minecraft:red_carpet"));
        // No way out: every place next to the inside has a floor, and is inside or a wall.
        for x in -31..=31_i32 {
            for z in -17..=17 {
                assert!(at.contains_key(&[x, 0, z]));
                assert!(inside(x, z) || (1..=5).all(|y| at.contains_key(&[x, y, z])), "a hole at {x} {z}");
            }
        }
    }
}
