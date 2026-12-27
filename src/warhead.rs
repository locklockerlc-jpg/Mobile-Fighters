//! What a missile's warhead does to what is built. It goes through a wall before it goes off, its
//! blast breaks what is weak and spares what is behind something strong, and what is left without
//! anything to stand on comes down. Blocks are cells of a grid here. No game types.

pub type P = [f64; 3];
pub type Cell = [i32; 3];

/// What is in a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stuff {
    #[default]
    Air,
    /// It breaks, but holds nothing up: leaves, torches, panes.
    Light(f32),
    /// It stands, and holds up what is on it. How tough it is.
    Solid(f32),
    /// Water, which swallows a blast.
    Water,
    /// What no missile breaks, or nobody knows: bedrock, obsidian, land that is not there yet.
    Rock,
}

impl Stuff {
    /// By how well the game's own blasts are resisted, and whether it stands in one's way. Those
    /// numbers are for sticks of dynamite: masonry would hardly be scratched, and a wall of planks
    /// is as good as one of sandstone. A warhead tells brick from wood, but it breaks both.
    pub fn of(resistance: f32, stands: bool, fluid: bool) -> Self {
        let tough = match resistance {
            r if r >= 30.0 && !fluid => return Self::Rock,
            _ if fluid => return Self::Water,
            r if r < 0.45 => r,
            // Earth, which takes the blast up like nothing else for its weight.
            r if r < 0.75 => 1.7,
            r if r < 1.25 => 0.9,
            r => 1.0 + 0.17 * r.min(9.0),
        };
        if stands { Self::Solid(tough) } else { Self::Light(tough) }
    }

    fn stands(self) -> bool {
        matches!(self, Self::Solid(_) | Self::Rock)
    }
}

/// The blocks about the place where a missile strikes: so many to each side of it, below and above.
pub const WIDE: i32 = 12;
pub const DEEP: i32 = 9;
pub const HIGH: i32 = 20;
const SIDE: i32 = WIDE * 2 + 1;
const TALL: i32 = DEEP + HIGH + 1;

#[derive(Clone, Debug)]
pub struct Site {
    /// Its lowest corner.
    pub from: Cell,
    cells: Vec<Stuff>,
}

impl Site {
    /// The blocks about `at`, as `read` finds them.
    pub fn read(at: Cell, mut read: impl FnMut(Cell) -> Stuff) -> Self {
        let from = [at[0] - WIDE, at[1] - DEEP, at[2] - WIDE];
        let cells = (0..SIDE * TALL * SIDE).map(|n| read(place(from, n as usize))).collect();
        Self { from, cells }
    }

    fn index(&self, c: Cell) -> Option<usize> {
        let [x, y, z] = std::array::from_fn(|i| c[i] - self.from[i]);
        ((0..SIDE).contains(&x) && (0..TALL).contains(&y) && (0..SIDE).contains(&z)).then(|| ((y * SIDE + z) * SIDE + x) as usize)
    }

    pub fn at(&self, c: Cell) -> Stuff {
        self.index(c).map_or(Stuff::Rock, |n| self.cells[n])
    }

    pub fn clear(&mut self, c: Cell) {
        if let Some(n) = self.index(c) {
            self.cells[n] = Stuff::Air;
        }
    }

    fn edge(&self, n: usize) -> bool {
        let [x, _, z] = place([0; 3], n);
        x == 0 || z == 0 || x == SIDE - 1 || z == SIDE - 1
    }

    /// The highest row of it.
    pub fn top(&self) -> i32 {
        self.from[1] + TALL - 1
    }
}

fn place(from: Cell, n: usize) -> Cell {
    let n = n as i32;
    [from[0] + n % SIDE, from[1] + n / (SIDE * SIDE), from[2] + n / SIDE % SIDE]
}

pub fn cell(p: P) -> Cell {
    p.map(|v| v.floor() as i32)
}

/// How far a warhead goes on through what it strikes, and through how many blocks of it at most.
const PIERCES: f64 = 9.0;
const WALLS: usize = 2;
/// How far on into a room it goes off, in tenths of a block.
const MIDDLE: usize = 30;
/// How far to the side of its way there may be a room, where it strikes the edge of a floor, or a wall
/// from high above.
const BESIDE: f64 = 2.6;

/// Where a warhead goes off that strikes at `at` on its way along `go`: in the room behind the wall, if
/// there is one, or in the lowest it gets to through roof and floors. Or else just this side of it,
/// where its blast opens out. And what it goes through.
pub fn fuse(site: &Site, at: P, go: P) -> (P, Vec<Cell>) {
    let long = go.iter().map(|v| v * v).sum::<f64>().sqrt().max(1.0e-6);
    let on = |far: f64| -> P { std::array::from_fn(|i| at[i] + go[i] / long * far) };
    let mut holed: Vec<Cell> = Vec::new();
    let mut inside = None;
    let (mut last, mut high) = (cell(on(-0.1)), at[1]);
    for step in 1..=(PIERCES / 0.1) as usize {
        let p = on(step as f64 * 0.1);
        let c = cell(p);
        let from = std::mem::replace(&mut last, c);
        match site.at(c) {
            Stuff::Rock | Stuff::Water => break,
            Stuff::Air => {
                if inside.is_none_or(|(_, n, _)| n < holed.len()) && !holed.is_empty() {
                    inside = Some((p, holed.len(), step));
                    high = p[1];
                } else if let Some((at, _, since)) = &mut inside
                    && step - *since <= MIDDLE
                    && high - p[1] < 1.0
                {
                    // On to the middle, but not out again through a window.
                    *at = p;
                }
            }
            _ if holed.contains(&c) => {}
            // Too thick a one, or the far wall of the room. Through its floor it goes.
            _ if holed.len() >= WALLS || inside.is_some() && [from[0], from[1] - 1, from[2]] != c => break,
            _ => holed.push(c),
        }
    }
    if let Some((p, n, _)) = inside {
        holed.truncate(n);
        return (p, holed);
    }
    // The nearest room to where it sticks, on the far side of what it struck.
    let into = on(1.2);
    let mut beside: Option<(f64, P)> = None;
    if site.at(cell(on(0.1))).stands() {
        let middle = cell(into);
        for n in 0..125 {
            let c: Cell = [middle[0] + n % 5 - 2, middle[1] + n / 25 - 2, middle[2] + n / 5 % 5 - 2];
            let p = c.map(|v| f64::from(v) + 0.5);
            let far = (0..3).map(|i| (p[i] - into[i]).powi(2)).sum::<f64>().sqrt();
            let behind = (0..3).map(|i| (p[i] - at[i]) * go[i] / long).sum::<f64>();
            if far < BESIDE && behind > 0.9 && site.at(c) == Stuff::Air && roofed(site, c) && beside.is_none_or(|b| far < b.0) {
                beside = Some((far, p));
            }
        }
    }
    beside.map_or_else(|| (on(-0.4), Vec::new()), |(_, p)| (p, holed))
}

/// Whether there is something over it, as in a room.
fn roofed(site: &Site, [x, y, z]: Cell) -> bool {
    (y + 1..=site.top()).any(|y| site.at([x, y, z]).stands())
}

/// The same numbers for the same place.
#[derive(Clone, Debug)]
pub struct Dice(u64);

impl Dice {
    pub fn new(at: Cell) -> Self {
        Self(at.iter().fold(0x9E37_79B9_7F4A_7C15, |h, v| (h ^ *v as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9).rotate_left(23)))
    }

    /// From 0 to 1.
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// What a blast of so much `power` breaks: it goes out in rays that lose some of it with the way, as
/// the game's own do, and more in what they meet.
pub fn blast(site: &Site, at: P, power: f32, dice: &mut Dice) -> Vec<Cell> {
    const RAYS: i32 = 16;
    const STEP: f64 = 0.3;
    let mut broken = vec![false; site.cells.len()];
    let mut out = Vec::new();
    for n in 0..RAYS * RAYS * RAYS {
        let way = [n % RAYS, n / RAYS % RAYS, n / (RAYS * RAYS)];
        // Only through the skin of the cube.
        if !way.iter().any(|v| *v == 0 || *v == RAYS - 1) {
            continue;
        }
        let way = way.map(|v| f64::from(v) / f64::from(RAYS - 1) * 2.0 - 1.0);
        let long = way.iter().map(|v| v * v).sum::<f64>().sqrt();
        let mut left = f64::from(power) * (0.80 + dice.roll() * 0.35);
        let mut p = at;
        while left > 0.0 {
            let c = cell(p);
            let Some(n) = site.index(c) else { break };
            match site.cells[n] {
                Stuff::Air => {}
                Stuff::Light(tough) | Stuff::Solid(tough) => {
                    left -= f64::from(tough + 0.3) * STEP;
                    // Not by the last breath of it.
                    if left > f64::from(tough) * 0.9 && !std::mem::replace(&mut broken[n], true) {
                        out.push(c);
                    }
                }
                Stuff::Water | Stuff::Rock => break,
            }
            p = std::array::from_fn(|i| p[i] + way[i] / long * STEP);
            left -= 0.225;
        }
    }
    out
}

/// How far what stands may reach out to the side of what carries it.
const REACHES: u8 = 5;
/// A storey of which less than this is left can no longer carry what is above.
const LEFT: f32 = 0.45;
const NEVER: u8 = u8::MAX;

/// How far each block is from what carries it, to the side: 0 for one with ground under it all the way
/// down. What goes on beyond the edges of the site is taken to stand there. Of the lowest row, those
/// in `loose` have nothing under them.
fn carried(site: &Site, loose: &[Cell]) -> Vec<u8> {
    let mut far = vec![NEVER; site.cells.len()];
    let mut next: Vec<usize> = Vec::new();
    let row = (SIDE * SIDE) as usize;
    let mut held = vec![true; row];
    for n in loose.iter().filter_map(|c| site.index(*c)).filter(|n| *n < row) {
        held[n] = false;
    }
    for (n, stuff) in site.cells.iter().enumerate() {
        let low = n < row && held[n];
        if stuff.stands() && (*stuff == Stuff::Rock || low || site.edge(n) && loose.is_empty()) {
            far[n] = 0;
            next.push(n);
        }
    }
    // Up costs nothing, out to a side and down a block each.
    for reach in 0..NEVER - 1 {
        let mut same = std::mem::take(&mut next);
        while let Some(n) = same.pop() {
            if far[n] != reach {
                continue;
            }
            let [x, _, z] = place([0; 3], n);
            let mut step = |to: Option<usize>, cost: u8| {
                if let Some(to) = to.filter(|to| *to < far.len() && site.cells[*to].stands() && far[*to] > reach + cost) {
                    far[to] = reach + cost;
                    if cost == 0 { same.push(to) } else { next.push(to) }
                }
            };
            step(Some(n + row), 0);
            step(n.checked_sub(row), 1);
            step((x > 0).then(|| n - 1), 1);
            step((x < SIDE - 1).then(|| n + 1), 1);
            step((z > 0).then(|| n - SIDE as usize), 1);
            step((z < SIDE - 1).then(|| n + SIDE as usize), 1);
        }
        if next.is_empty() {
            break;
        }
    }
    far
}

/// Of each island in the sky, which hung there `before` with nothing under it, the piece that holds on
/// to its lowest block: that goes on hanging there.
fn afloat(site: &Site, after: &Site, before: &[u8]) -> Vec<bool> {
    let hung = |of: &Site, n: usize| before[n] == NEVER && of.cells[n].stands();
    let flood = |of: &Site, first: usize, seen: &mut Vec<bool>| {
        let mut open = vec![first];
        while let Some(n) = open.pop() {
            if !hung(of, n) || std::mem::replace(&mut seen[n], true) {
                continue;
            }
            let c = place(of.from, n);
            for i in 0..3 {
                for d in [-1, 1] {
                    let mut to = c;
                    to[i] += d;
                    open.extend(of.index(to));
                }
            }
        }
    };
    let (mut stays, mut island) = (vec![false; before.len()], vec![false; before.len()]);
    // From the bottom up: the first block found of each is its lowest.
    for n in 0..before.len() {
        if hung(after, n) && !island[n] {
            flood(after, n, &mut stays);
            flood(site, n, &mut island);
        }
    }
    stays
}

/// What comes down once the `broken` blocks are gone from the site, from the bottom up: what has lost
/// its hold, and storeys of which too little is left, with all that they carried.
pub fn falls(site: &Site, broken: &[Cell]) -> Vec<Cell> {
    let before = carried(site, &[]);
    let mut after = site.clone();
    broken.iter().for_each(|c| after.clear(*c));
    let mut crushed = vec![false; site.cells.len()];
    // Each storey's walls and floors, as far as they hang together, that have lost some of themselves.
    let mut seen = vec![false; site.cells.len()];
    for c in broken {
        let Some(first) = site.index(*c).filter(|n| site.cells[*n].stands() && !seen[*n]) else { continue };
        let (mut part, mut open, mut wide) = (Vec::new(), vec![first], false);
        seen[first] = true;
        while let Some(n) = open.pop() {
            part.push(n);
            wide |= site.edge(n);
            let [x, _, z] = place([0; 3], n);
            // Corner to corner too: walls are often built so.
            for (i, k) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (-1, 1), (1, -1), (1, 1)] {
                if (0..SIDE).contains(&(x + i)) && (0..SIDE).contains(&(z + k)) {
                    let to = (n as i32 + i + k * SIDE) as usize;
                    if site.cells[to].stands() && !seen[to] {
                        seen[to] = true;
                        open.push(to);
                    }
                }
            }
        }
        let left: Vec<usize> = part.iter().copied().filter(|n| after.cells[*n].stands()).collect();
        let rock = left.iter().any(|n| site.cells[*n] == Stuff::Rock);
        // The land itself goes on past the edges, and so does what is that big.
        if !wide && !rock && (left.len() as f32) < part.len() as f32 * LEFT {
            for n in left {
                (crushed[n], after.cells[n]) = (true, Stuff::Air);
            }
        }
    }
    let now = carried(&after, &[]);
    let afloat = afloat(site, &after, &before);
    (0..site.cells.len())
        .filter(|n| {
            crushed[*n]
                || matches!(after.cells[*n], Stuff::Solid(_))
                    && match before[*n] {
                        NEVER => !afloat[*n],
                        // What hung out further than it could has to come off altogether.
                        was => now[*n] > REACHES && (was <= REACHES || now[*n] == NEVER),
                    }
        })
        .map(|n| place(site.from, n))
        .collect()
}

/// The same for a site on top of one from which the blocks under `loose`, its lowest ones, have fallen.
pub fn follows(site: &Site, loose: &[Cell]) -> Vec<Cell> {
    let now = carried(site, loose);
    let mut seen = vec![false; site.cells.len()];
    let mut open: Vec<usize> = loose.iter().filter_map(|c| site.index(*c)).collect();
    let mut out = Vec::new();
    while let Some(n) = open.pop() {
        if std::mem::replace(&mut seen[n], true) || !matches!(site.cells[n], Stuff::Solid(_)) || now[n] <= REACHES {
            continue;
        }
        out.push(n);
        let c = place(site.from, n);
        for i in 0..3 {
            for d in [-1, 1] {
                let mut to = c;
                to[i] += d;
                open.extend(site.index(to));
            }
        }
    }
    out.sort_unstable();
    out.into_iter().map(|n| place(site.from, n)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WOOD: Stuff = Stuff::Solid(1.51);
    const STONE: Stuff = Stuff::Solid(2.02);

    /// Flat land up to 63, with something built on it.
    fn land(built: impl Fn(Cell) -> Option<Stuff>) -> Site {
        Site::read([0, 66, 0], |c| built(c).unwrap_or(if c[1] < 64 { Stuff::of(0.5, true, false) } else { Stuff::Air }))
    }

    /// A house with walls all round, from -4 to 4, and a flat roof at 69.
    fn house(of: Stuff) -> Site {
        land(move |[x, y, z]| {
            let (side, on) = (x.abs().max(z.abs()), (64..=69).contains(&y));
            (on && (side == 4 || y == 69 && side < 4)).then_some(of)
        })
    }

    fn strike(site: &Site, at: P, go: P, power: f32) -> (P, Vec<Cell>, Vec<Cell>) {
        let (at, mut broken) = fuse(site, at, go);
        broken.extend(blast(site, at, power, &mut Dice::new(cell(at))));
        broken.sort_unstable();
        broken.dedup();
        let falls = falls(site, &broken);
        (at, broken, falls)
    }

    fn built(site: &Site) -> usize {
        (0..site.cells.len()).filter(|n| site.cells[*n].stands() && place(site.from, *n)[1] >= 64).count()
    }

    #[test]
    fn a_warhead_goes_off_in_the_room_behind_the_wall() {
        let site = house(STONE);
        let (at, holed) = fuse(&site, [-4.0, 66.5, 0.5], [4.5, 0.0, 0.0]);
        assert_eq!(holed, [[-4, 66, 0]]);
        assert!(at[0] > -3.0 && at[0] < 1.0, "{at:?}");
        // On open ground it does so just above it, and on bedrock too.
        let (at, holed) = fuse(&site, [9.5, 64.0, 0.5], [0.0, -4.0, 1.0]);
        assert!(holed.is_empty() && at[1] > 64.0 && at[1] < 64.5, "{at:?}");
        let rock = land(|[x, ..]| (x > 2).then_some(Stuff::Rock));
        let (at, holed) = fuse(&rock, [3.0, 66.0, 0.0], [4.0, 0.0, 0.0]);
        assert!(holed.is_empty() && at[0] < 3.0, "{at:?}");
    }

    #[test]
    fn one_missile_brings_a_house_down_and_the_land_stays() {
        for (of, power) in [(WOOD, 6.0), (STONE, 6.0), (WOOD, 7.0), (STONE, 7.0), (WOOD, 8.0), (STONE, 8.0), (STONE, 9.0)] {
            let site = house(of);
            let all = built(&site);
            let (_, broken, falls) = strike(&site, [-4.0, 66.5, 0.5], [4.5, -0.4, 0.0], power);
            let of_it = |c: &&Cell| c[1] >= 64;
            let gone = broken.iter().filter(of_it).count() + falls.iter().filter(of_it).count();
            println!("{of:?} {power}: {gone} of {all}, {} of them fell, and {} of the ground", falls.len(), broken.iter().filter(|c| c[1] < 64).count());
            assert!(gone * 10 >= all * 8, "{gone} of {all}");
            assert!(falls.iter().all(|c| c[1] >= 64), "the land does not fall");
        }
    }

    #[test]
    fn a_tower_hit_at_its_foot_comes_down_all_the_way_up() {
        let tower = |[x, y, z]: Cell| ((64..140).contains(&y) && x.abs().max(z.abs()) == 3).then_some(STONE);
        let site = land(tower);
        let (_, broken, first) = strike(&site, [-3.0, 66.5, 0.5], [4.5, 0.0, 0.0], 9.0);
        let top: Vec<Cell> = first.iter().filter(|c| c[1] == site.top()).map(|c| [c[0], c[1] + 1, c[2]]).collect();
        assert_eq!(top.len(), 24, "{} broke and {} fell", broken.len(), first.len());
        let (mut loose, mut fell) = (top, first.len());
        for _ in 0..8 {
            let next = Site::read([0, loose[0][1] + DEEP, 0], |c| tower(c).unwrap_or_default());
            let more = follows(&next, &loose);
            fell += more.len();
            loose = more.iter().filter(|c| c[1] == next.top()).map(|c| [c[0], c[1] + 1, c[2]]).collect();
            if loose.is_empty() {
                break;
            }
        }
        assert!(fell + broken.len() >= 24 * 76, "{fell}");
    }

    #[test]
    fn what_still_has_a_hold_stays_up() {
        // A long hall, hit at one end: the other end goes on standing.
        let hall = land(|[x, y, z]| {
            let wall = z.abs() == 4 || x == -10 || x == 10;
            ((64..=69).contains(&y) && x.abs() <= 10 && z.abs() <= 4 && (wall || y == 69)).then_some(STONE)
        });
        let (_, broken, falls) = strike(&hall, [-10.0, 66.5, 0.5], [4.5, 0.0, 0.0], 9.0);
        assert!(!broken.is_empty());
        for c in broken.iter().chain(&falls) {
            assert!(c[0] < 6, "{c:?}");
        }
        // A bridge from edge to edge of what is known, too, but for what is cut out of it.
        let bridge = land(|[_, y, z]| (y == 72 && z.abs() <= 1).then_some(STONE));
        assert!(super::falls(&bridge, &[[0, 72, 0]]).is_empty());
        // On an island in the sky the tower falls and the island stays, and so on one that goes on past
        // the edges.
        for wide in [6, 40] {
            let isle = |[x, y, z]: Cell| {
                let on = y == 63 && x.abs() <= wide && z.abs() <= wide;
                let tower = (64..76).contains(&y) && x.abs().max(z.abs()) == 2;
                Some(if on { Stuff::Rock } else if tower { STONE } else { Stuff::Air })
            };
            let site = land(|c| isle(c).map(|s| if s == Stuff::Rock { Stuff::Solid(6.0) } else { s }));
            let foot: Vec<Cell> = (0..625).map(|n| [n % 25 - 12, 64, n / 25 - 12]).filter(|c| site.at(*c).stands()).collect();
            let fell = super::falls(&site, &foot);
            assert_eq!((foot.len(), fell.len()), (16, 16 * 11), "{wide}");
            assert!(fell.iter().all(|c| c[1] > 64));
        }
        // Nothing falls where nothing broke, however odd it hangs there.
        let odd = land(|[x, y, z]| (y == 75 && x == 0 && z == 0).then_some(STONE));
        assert!(super::falls(&odd, &[]).is_empty() && super::falls(&odd, &[[3, 63, 3]]).is_empty());
    }

    #[test]
    fn a_tree_falls_with_its_trunk_and_a_strong_wall_shelters() {
        let tree = land(|[x, y, z]| (x == 0 && z == 0 && (64..72).contains(&y)).then_some(WOOD));
        assert_eq!(falls(&tree, &[[0, 65, 0]]).len(), 6);
        let bunker = land(|[x, y, z]| match x {
            0 if y < 80 && z.abs() < 12 => Some(Stuff::Rock),
            2 if (64..68).contains(&y) => Some(WOOD),
            _ => None,
        });
        let broken = blast(&bunker, [-1.5, 65.5, 0.5], 9.0, &mut Dice::new([0; 3]));
        assert!(broken.iter().all(|c| c[0] < 0), "nothing behind the bunker's wall is touched");
        assert!(Stuff::of(100.0, false, true) == Stuff::Water && Stuff::of(1200.0, true, false) == Stuff::Rock);
    }

    #[test]
    fn it_is_quick() {
        let site = house(STONE);
        let began = std::time::Instant::now();
        for _ in 0..10 {
            strike(&site, [-4.0, 66.5, 0.5], [4.5, 0.0, 0.0], 9.0);
        }
        println!("{:?} each", began.elapsed() / 10);
    }

    #[test]
    fn a_big_house_is_hurt_wherever_it_is_struck_and_from_wherever() {
        // Of brick, 11 by 11 and 9 high, with a wooden floor half way up.
        let big = |[x, y, z]: Cell| {
            let within = x.abs() <= 5 && (64..=72).contains(&y) && (0..=10).contains(&z);
            let skin = x.abs() == 5 || y == 64 || y == 72 || z == 0 || z == 10;
            within.then_some(if skin { STONE } else if y == 68 { WOOD } else { Stuff::Air }).filter(|s| s.stands())
        };
        let ground = Stuff::of(0.5, true, false);
        let (mut sum, mut n) = (0.0, 0.0);
        for (dive, high) in [0.0_f64, 12.0, 25.0, 45.0, 60.0, 88.0].into_iter().flat_map(|d| (0..7).map(move |h| (d, f64::from(h)))) {
            let (down, on) = dive.to_radians().sin_cos();
            // At the front wall, or down on the roof.
            let first = if dive > 80.0 { [1.5, 73.5, 2.5 + high] } else { [1.5, 65.5 + high + down, -on] };
            let way = |far: f64| -> P { [first[0], first[1] - down * far, first[2] + on * far] };
            let at = (0..200).map(|i| way(f64::from(i) * 0.05)).find(|p| big(cell(*p)).is_some()).unwrap();
            let site = Site::read(cell(at), |c| big(c).unwrap_or(if c[1] < 64 { ground } else { Stuff::Air }));
            let (_, broken, falls) = strike(&site, at, [0.0, -down, on], 8.5);
            let all = (0..site.cells.len()).filter(|n| big(place(site.from, *n)).is_some()).count();
            let gone = broken.iter().chain(&falls).filter(|c| big(**c).is_some()).count();
            let part = gone as f64 / all as f64;
            assert!(part > 0.25, "{part:.2} of it is gone, at a dive of {dive}, {high} up");
            (sum, n) = (sum + part, n + 1.0);
        }
        assert!(sum / n > 0.7, "{:.2}", sum / n);
    }
}
