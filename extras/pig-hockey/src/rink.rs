//! The rink, block for block where the pictures of the real one show it: the floor was measured from
//! above (its centre circle is nine blocks wide), the walls from the same picture's camera. The stands
//! are in its style, and not measured.
//!
//! Places are from the middle of the ice: `x` along the rink, `z` across, `y` 0 is the ice itself.

/// Half the ice, to the middle of its last block.
pub const ICE: [i32; 2] = [22, 12];
/// Beyond this is a coloured zone, and the pig in it is a goal: black at -x, red at +x.
pub const GOAL: f64 = 23.5;
/// The highest block of the stands.
pub const TOP: i32 = 25;
/// How far out anything stands.
pub const OUT: [i32; 2] = [50, 35];

pub type Block = ([i32; 3], &'static str);

/// Whether a player's feet can be here: the ice, its lines, and the bricks up to the wall.
pub fn inside(x: i32, z: i32) -> bool {
    let (x, z) = (x.abs(), z.abs());
    (x <= 27 && z <= 14) || (x <= 29 && z <= 4)
}

/// The carpet that marks a place on the floor.
fn line(x: i32, z: i32) -> Option<&'static str> {
    const WHITE: Option<&str> = Some("minecraft:white_carpet");
    const BLACK: Option<&str> = Some("minecraft:black_carpet");
    const RED: Option<&str> = Some("minecraft:red_carpet");
    let (far, side) = (x.abs(), z.abs());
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
        (0, 5..=12) | (7 | 19, 10..=12) | (13, 11..=12) | (23, 0..=12) => WHITE,
        (24..=25, 0..=12) | (26..=27, 0..=2) => zone,
        (0..=26, 13) | (26, 3..=12) | (27..=28, 3) | (28, 0..=2) => WHITE,
        _ => None,
    }
}

/// Past this a pig is not on the rink any more.
pub fn out_of_play() -> [f64; 2] {
    [30.5, 15.5]
}

/// Everything the rink is made of.
pub fn blocks() -> Vec<Block> {
    let mut all = Vec::new();
    let mut put = |x: i32, y: i32, z: i32, block| all.push(([x, y, z], block));
    const BRICKS: &str = "minecraft:deepslate_bricks";
    const TILES: &str = "minecraft:deepslate_tiles";
    for x in -31..=31_i32 {
        for z in -16..=16_i32 {
            if inside(x, z) {
                let mark = line(x, z);
                let ice = mark.is_some() || (x.abs() <= ICE[0] && z.abs() <= ICE[1]);
                put(x, 0, z, if ice { "minecraft:packed_ice" } else { TILES });
                if let Some(mark) = mark {
                    put(x, 1, z, mark);
                }
                // Unseen lamps, so that no monster comes and the night does not matter.
                if x % 9 == 0 && z % 7 == 0 {
                    put(x, 7, z, "minecraft:light[level=15]");
                }
                continue;
            }
            put(x, 0, z, BRICKS);
            let beside = (-1..=1).any(|i| (-1..=1).any(|j| inside(x + i, z + j)));
            if beside {
                // One side is higher, for the names of its sponsors.
                let high = z == 15;
                put(x, 1, z, if high { "minecraft:black_concrete" } else { BRICKS });
                if high {
                    put(x, 2, z, "minecraft:black_concrete");
                }
                put(x, if high { 3 } else { 2 }, z, "minecraft:glass");
            }
        }
    }
    for x in [-29, 29] {
        for z in [-5, 5] {
            put(x, 3, z, "minecraft:dropper[facing=up]");
        }
    }
    // The stands: a bowl around it all.
    for x in -OUT[0]..=OUT[0] {
        for z in -OUT[1]..=OUT[1] {
            let away = |v: i32, half: i32| f64::from((v.abs() - half).max(0));
            let d = away(x, 31).hypot(away(z, 16)).round() as i32;
            match d {
                1..=2 => put(x, 0, z, BRICKS),
                3..=11 => {
                    put(x, d - 2, z, if d % 3 == 0 { TILES } else { BRICKS });
                    put(x, d - 1, z, if d % 3 == 0 { TILES } else { "minecraft:polished_deepslate" });
                }
                12..=18 => {
                    let y = 11 + (d - 12) * 2;
                    for y in y..=(y + 2).min(TOP) {
                        put(x, y, z, match y % 4 {
                            0 => "minecraft:sea_lantern",
                            1 => "minecraft:black_concrete",
                            _ => TILES,
                        });
                    }
                }
                _ => {}
            }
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
    all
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
        assert!(all.len() < 20_000, "{} blocks", all.len());
        // 45 by 25 of ice, and both halves the same but for the colours and the circle.
        let bare = (-30..=30).flat_map(|x| (-15..=15).map(move |z| (x, z))).filter(|&(x, z)| {
            at.get(&[x, 0, z]) == Some(&"minecraft:packed_ice") && !at.contains_key(&[x, 1, z])
        });
        assert!(bare.clone().all(|(x, z)| x.abs() <= 22 && z.abs() <= 12));
        assert!(bare.count() > 900);
        assert_eq!(at[&[0, 1, 0]], "minecraft:white_carpet");
        assert_eq!((at[&[0, 1, -3]], at[&[0, 1, 3]]), ("minecraft:black_carpet", "minecraft:red_carpet"));
        assert_eq!((at[&[-27, 1, 0]], at[&[27, 1, 0]]), ("minecraft:black_carpet", "minecraft:red_carpet"));
        // No way out: every place next to the inside has a floor, and is inside or a wall of two.
        for x in -31..=31 {
            for z in -16..=16 {
                assert!(at.contains_key(&[x, 0, z]));
                let near = (-1..=1).any(|i| (-1..=1).any(|j| inside(x + i, z + j)));
                if near && !inside(x, z) {
                    assert!(at.contains_key(&[x, 1, z]) && at.contains_key(&[x, 2, z]), "a hole at {x} {z}");
                }
            }
        }
    }
}
