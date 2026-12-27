//! The land beyond the loaded world, for a jet that is faster than the world arrives. The server
//! asks the world's own generator for spots of it, wide apart, on a thread of its own, and the
//! pilot's client draws a coarse ground from them, finer the nearer it is.
use super::colors::{Color, Palette};
use mod_api::{BlockKey, DetachedChunkGenerator, TerrainColumn};
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Blocks between the spots of the finest land. Each next one is twice as coarse.
pub const GAP: i32 = 32;
pub const SIZES: usize = 5;
/// Cells of each size to each side of the jet.
const REACH: i32 = 14;
/// How far the land goes, in blocks.
pub const RANGE: f32 = (REACH * GAP << (SIZES - 1)) as f32;
/// Spots along the side of a tile, the piece that is asked for and sent.
pub const SIDE: i32 = 8;
/// Marks what is not there: no water, no land.
pub const NONE: i16 = i16::MIN;

/// What the land is covered with. How that looks the running game says: see `colors.rs`.
#[derive(Clone, Copy)]
pub struct Cover {
    name: &'static str,
    /// The blocks that lie on top, and those its trees bear.
    pub ground: &'static str,
    pub leaves: &'static str,
    /// Whose tints the two of them take.
    pub biome: &'static str,
    /// How thick the trees stand, in hundredths.
    trees: u8,
    kind: f32,
}

/// The kinds of land, for the shader: the same all through, soil under the top, and soil with trees
/// that come to a point. Between two of them lies the third.
const BARE: f32 = 0.0;
const SOIL: f32 = 0.5;
const POINTED: f32 = 1.0;

const fn covered(name: &'static str, ground: &'static str, leaves: &'static str, biome: &'static str, trees: u8, kind: f32) -> Cover {
    Cover { name, ground, leaves, biome, trees, kind }
}

pub const COVERS: [Cover; 28] = [
    covered("plains", "grass_block", "oak_leaves", "plains", 5, SOIL),
    covered("forest", "grass_block", "oak_leaves", "forest", 62, SOIL),
    covered("birch", "grass_block", "birch_leaves", "birch_forest", 62, SOIL),
    covered("dark", "grass_block", "dark_oak_leaves", "dark_forest", 88, SOIL),
    covered("taiga", "grass_block", "spruce_leaves", "taiga", 62, POINTED),
    covered("jungle", "grass_block", "jungle_leaves", "jungle", 92, SOIL),
    covered("savanna", "grass_block", "acacia_leaves", "savanna", 12, SOIL),
    covered("swamp", "grass_block", "oak_leaves", "swamp", 40, SOIL),
    covered("meadow", "grass_block", "oak_leaves", "meadow", 3, SOIL),
    covered("cherry", "grass_block", "cherry_leaves", "cherry_grove", 45, SOIL),
    covered("autumn", "grass_block", "red_poplar_leaves orange_poplar_leaves yellow_poplar_leaves", "dappled_forest", 55, SOIL),
    covered("pale", "grass_block pale_moss_block", "pale_oak_leaves", "pale_garden", 60, SOIL),
    covered("mycelium", "mycelium", "red_mushroom_block brown_mushroom_block", "mushroom_fields", 6, SOIL),
    covered("sand", "sand", "", "", 0, BARE),
    covered("red sand", "red_sand", "", "", 0, BARE),
    covered("terracotta", "terracotta orange_terracotta", "", "", 0, BARE),
    covered("stone", "stone", "", "", 0, BARE),
    covered("gravel", "gravel", "", "", 0, BARE),
    covered("snow", "snow_block", "", "", 0, SOIL),
    covered("snowy trees", "snow_block", "spruce_leaves", "snowy_taiga", 40, POINTED),
    covered("podzol", "podzol", "spruce_leaves", "old_growth_spruce_taiga", 75, POINTED),
    covered("mangrove", "mud grass_block", "mangrove_leaves", "mangrove_swamp", 80, SOIL),
    covered("calcite", "calcite", "", "", 0, BARE),
    covered("ice", "packed_ice", "", "", 0, BARE),
    covered("hills", "grass_block", "spruce_leaves", "windswept_hills", 10, POINTED),
    covered("dirt", "dirt", "", "", 0, BARE),
    covered("mud", "mud", "oak_leaves", "swamp", 20, BARE),
    covered("end stone", "end_stone", "", "", 0, BARE),
];
/// The one of the End's islands. They end in the air, and there are no trees to count on them.
const END: u8 = 27;
/// Water by where it is: what shows of it, and the biome whose tint that takes.
pub const SEAS: [(&str, &str, &str); 8] = [
    ("", "water", "ocean"),
    ("cold", "water", "cold_ocean"),
    ("frozen", "water packed_ice", "frozen_ocean"),
    ("lukewarm", "water", "lukewarm_ocean"),
    ("warm", "water", "warm_ocean"),
    ("swamp", "water", "swamp"),
    ("mangrove", "water", "mangrove_swamp"),
    ("ice", "ice", ""),
];

fn cover(name: &str) -> u8 {
    COVERS.iter().position(|c| c.name == name).unwrap_or(0) as u8
}

/// One spot of the land.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub height: i16,
    /// How high water stands over it, or [`NONE`].
    pub water: i16,
    pub cover: u8,
    pub sea: u8,
}

/// The blocks that show on the land whatever grows there.
#[derive(Clone, Debug, Default)]
pub struct Blocks(Vec<(BlockKey, u8)>);

impl Blocks {
    pub fn new(key: impl Fn(&str) -> Option<BlockKey>) -> Self {
        let named = [
            ("sand", "sand"), ("sandstone", "sand"), ("red_sand", "red sand"), ("stone", "stone"), ("granite", "stone"),
            ("diorite", "stone"), ("andesite", "stone"), ("deepslate", "stone"), ("tuff", "stone"), ("gravel", "gravel"),
            ("snow_block", "snow"), ("powder_snow", "snow"), ("mycelium", "mycelium"), ("mud", "mud"), ("calcite", "calcite"),
            ("packed_ice", "ice"), ("ice", "ice"), ("dirt", "dirt"), ("clay", "gravel"), ("terracotta", "terracotta"),
            ("white_terracotta", "calcite"), ("orange_terracotta", "terracotta"), ("yellow_terracotta", "terracotta"),
            ("red_terracotta", "terracotta"), ("brown_terracotta", "terracotta"), ("light_gray_terracotta", "terracotta"),
            ("podzol", "podzol"), ("coarse_dirt", "dirt"), ("end_stone", "end stone"),
        ];
        Self(named.iter().filter_map(|(block, name)| Some((key(block)?, cover(name)))).collect())
    }

    fn spot(&self, c: &TerrainColumn) -> Spot {
        let biome = c.biome.rsplit(':').next().unwrap_or("");
        let on = self.0.iter().find(|b| b.0 == c.block).map(|b| b.1);
        let height = c.height.clamp(-2048, 2047) as i16;
        Spot {
            height,
            water: c.water.map_or(NONE, |w| w.clamp(-2048, 2047) as i16),
            cover: dressed(biome, on),
            sea: sea(biome),
        }
    }
}

/// What a spot is covered with, from what grows there and the block that lies on top.
fn dressed(biome: &str, on: Option<u8>) -> u8 {
    let has = |part: &str| biome.contains(part);
    let bare = on.filter(|b| !["podzol", "dirt"].contains(&COVERS[usize::from(*b)].name));
    let snowy = has("snowy") || has("frozen") || has("ice_spikes") || has("grove") && !has("cherry") || has("jagged");
    let name = match () {
        () if has("snowy_taiga") || biome == "grove" => "snowy trees",
        () if snowy => "snow",
        () if has("cherry") => "cherry",
        () if has("mangrove") => "mangrove",
        () if bare.is_some() => return bare.unwrap_or(0),
        () if has("old_growth") && !has("birch") => "podzol",
        () if has("birch") => "birch",
        () if has("dark_forest") => "dark",
        () if has("dappled") => "autumn",
        () if has("pale") => "pale",
        () if has("windswept") && has("savanna") => "savanna",
        () if has("windswept_forest") => "taiga",
        () if has("windswept") || has("stony") => "hills",
        () if has("taiga") => "taiga",
        () if has("sparse_jungle") => "meadow",
        () if has("jungle") => "jungle",
        () if has("savanna") => "savanna",
        () if has("swamp") => "swamp",
        () if has("meadow") => "meadow",
        () if has("mushroom") => "mycelium",
        () if has("forest") => "forest",
        () if has("badlands") => "terracotta",
        () if has("desert") || has("beach") => "sand",
        () => return on.unwrap_or(0),
    };
    cover(name)
}

fn sea(biome: &str) -> u8 {
    let place = |name: &str| SEAS.iter().position(|s| s.0 == name).unwrap_or(0) as u8;
    // Rivers and lakes freeze over, the frozen seas only in part.
    if (biome.contains("snowy") || biome.contains("ice_spikes") || biome.contains("frozen")) && !biome.contains("ocean") {
        return place("ice");
    }
    // "lukewarm" before the "warm" in it.
    ["mangrove", "swamp", "frozen", "cold", "lukewarm", "warm"].into_iter().find(|n| biome.contains(n)).map_or(0, place)
}

/// A piece of the land: [`SIDE`] by [`SIDE`] spots of one size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Tile {
    pub size: u8,
    pub x: i32,
    pub z: i32,
}

impl Tile {
    /// Its spots, counted in [`GAP`]s from the middle of the world.
    pub fn spots(self) -> impl Iterator<Item = (i32, i32)> {
        (0..SIDE * SIDE).map(move |i| ((self.x * SIDE + i % SIDE) << self.size, (self.z * SIDE + i / SIDE) << self.size))
    }

    pub fn sound(self) -> bool {
        usize::from(self.size) < SIZES && self.x.abs().max(self.z.abs()) < 1 << 21
    }
}

/// The finest land worth having for a jet so high over it.
pub fn finest(above: f64) -> usize {
    match above {
        a if a < 420.0 => 0,
        a if a < 1000.0 => 1,
        _ => 2,
    }
}

/// The tiles a jet at `at` going `go` a tick needs, the most wanted first.
pub fn wanted(at: [f64; 2], go: [f64; 2], finest: usize) -> Vec<Tile> {
    let speed = go[0].hypot(go[1]);
    let mut out = Vec::new();
    for size in finest..SIZES {
        let gap = f64::from(GAP << size);
        let reach = f64::from(REACH) * gap;
        // What is ahead is flown over while the rest is still on its way.
        let lead = if speed > 0.0 { (reach * 0.4).min(speed * 16.0) / speed } else { 0.0 };
        let mid: [f64; 2] = std::array::from_fn(|i| at[i] + go[i] * lead);
        let side = gap * f64::from(SIDE);
        let from = mid.map(|m| ((m - reach - gap) / side).floor() as i32);
        let to = mid.map(|m| ((m + reach + gap) / side).floor() as i32);
        for x in from[0]..=to[0] {
            for z in from[1]..=to[1] {
                let off = [x, z].map(|t| (f64::from(t) + 0.5) * side);
                let off = [off[0] - at[0], off[1] - at[1]];
                let along = if speed > 1.0 { (off[0] * go[0] + off[1] * go[1]) / speed } else { 0.0 };
                let far = off[0].abs().max(off[1].abs());
                // Land already passed is seen by nobody who looks ahead.
                let behind = if along < -side { 3.0 } else { 1.0 };
                out.push((far / gap * behind, Tile { size: size as u8, x, z }));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|t| t.1).collect()
}

type Known<L> = HashMap<(L, i32, i32), Option<Spot>>;
const KEPT: usize = 120_000;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One question to the thread: which tiles of which level.
type Ask<L> = (DetachedChunkGenerator, L, Arc<Blocks>, Vec<Tile>);

/// Finds out about the land, on a thread of its own.
pub struct Survey<L> {
    known: Arc<Mutex<Known<L>>>,
    ask: SyncSender<Ask<L>>,
}

impl<L: Copy + Eq + Hash + Send + 'static> Survey<L> {
    /// None where no thread can be had: there is no land to be seen then but the loaded.
    pub fn start() -> Option<Self> {
        let known: Arc<Mutex<Known<L>>> = Arc::default();
        let (ask, asked) = sync_channel::<Ask<L>>(1);
        let store = known.clone();
        std::thread::Builder::new()
            .name("mobile-fighters-land".into())
            .spawn(move || {
                while let Ok((generator, level, blocks, tiles)) = asked.recv() {
                    for tile in tiles {
                        let missing: Vec<_> = {
                            let known = lock(&store);
                            tile.spots().filter(|(x, z)| !known.contains_key(&(level, *x, *z))).collect()
                        };
                        // A few at a time: the world's own land comes first.
                        for few in missing.chunks(16) {
                            let columns: Vec<_> = few.iter().map(|(x, z)| (x * GAP, z * GAP)).collect();
                            // Past the world's end, or in a world that is closing, there is nothing.
                            let found = generator.sample_surface_columns(&columns).unwrap_or_default();
                            let mut found = found.into_iter();
                            let mut known = lock(&store);
                            for &(x, z) in few {
                                known.insert((level, x, z), found.next().flatten().map(|c| blocks.spot(&c)));
                            }
                            drop(known);
                            std::thread::yield_now();
                        }
                    }
                }
            })
            .ok()?;
        Some(Self { known, ask })
    }

    /// The spots of `tile`, once all of them are known.
    pub fn told(&self, level: L, tile: Tile) -> Option<Vec<Option<Spot>>> {
        let known = lock(&self.known);
        tile.spots().map(|(x, z)| known.get(&(level, x, z)).copied()).collect()
    }

    /// Asks for tiles. While it is busy with the last it does not listen: asked again next tick.
    pub fn ask(&self, generator: DetachedChunkGenerator, level: L, blocks: Arc<Blocks>, tiles: Vec<Tile>) {
        {
            let mut known = lock(&self.known);
            if known.len() > KEPT {
                known.clear();
            }
        }
        let _ = self.ask.try_send((generator, level, blocks, tiles));
    }
}

/// One corner of the drawn land: where it is from [`Far::origin`], how high water stands there and
/// whether it is that water, its colour and that of its leaves. The last of the colour is how thick
/// the trees stand, or how deep the water is, that of the leaves the kind of land. The blocks of it
/// are made by the shader.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corner {
    pub at: [f32; 3],
    pub wet: [f32; 2],
    pub color: [u8; 4],
    pub leaf: [u8; 4],
}

/// A chunk the game draws itself, by the ticks it was first and last in the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub first: u32,
    pub last: u32,
}

/// The game paints a new chunk in the colour of the haze and lets its own come up in this many ticks,
/// unless the player has chosen otherwise: up to two seconds.
const PALE: u32 = 16;
const COMES_UP: u32 = 40;
/// A jet that goes further than this in a tick is over new chunks before they have their colours.
const FAST: f64 = 10.0;
/// So much higher than the coarse land a chunk may be and is still covered by it.
const COVERED: f64 = 50.0;

/// Whether one who goes `go` a tick sees the coarse land over the new chunks.
pub fn fast(go: [f64; 3]) -> bool {
    go[0].hypot(go[2]) > FAST
}

/// Where the pilot's own jet is to the eye, with room to turn in: less than so far under it, and
/// less than so far away in that direction.
#[derive(Clone, Copy, Debug, Default)]
pub struct Room {
    low: f64,
    ahead: [f64; 2],
    away: f64,
    /// How much nearer than it is anything may be drawn.
    most: f64,
}

impl Room {
    /// `ground` is how high the land under the jet is.
    pub fn new(eye: [f64; 3], jet: [f64; 3], ground: f64) -> Self {
        let [x, z] = [jet[0] - eye[0], jet[2] - eye[2]];
        let far = x.hypot(z);
        let over = eye[1] - ground - COVERED;
        Self {
            low: (eye[1] - jet[1] + 14.0).max(8.0),
            ahead: if far > 6.0 { [x / far, z / far] } else { [0.0; 2] },
            away: far + 26.0,
            most: if over > 1.0 { 1.0 + COVERED / over } else { 1.0e3 },
        }
    }

    /// The coarse land over a pale chunk keeps its place in the picture, but stands nearer: at this
    /// part of the way to `off`, so that no hill or tree of the chunk's own shows before it. The jet
    /// always does, and all that flies well over the ground. What lies behind something else still
    /// does, and what is flat still is.
    fn part(self, off: [f64; 3]) -> f64 {
        let along = off[0] * self.ahead[0] + off[2] * self.ahead[1];
        let past = (-off[1] / self.low.max(1.0)).max(along / self.away.max(1.0));
        1.0 / (0.15 + 0.85 * past).max(1.25).min(self.most.max(1.0))
    }

    /// The same for what lies on that land, which has to be nearer still.
    pub fn on_top(self, off: [f64; 3]) -> f64 {
        self.part(off) * 0.95
    }
}

/// How a chunk that the game draws itself looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Still like haze, and soon passed: the coarse land is drawn over it.
    Pale,
    /// Perhaps not all there yet: the coarse land lies deep under it.
    New,
    Whole,
}

impl Shown {
    pub fn now(tick: u32) -> Self {
        Self { first: tick, last: tick }
    }

    pub fn look(self, tick: u32, fast: bool) -> Look {
        match tick.wrapping_sub(self.first) {
            age if age >= COMES_UP => Look::Whole,
            age if fast && age < PALE => Look::Pale,
            _ => Look::New,
        }
    }
}

/// The chunks the game draws itself.
pub type There = HashMap<(i32, i32), Look>;

/// Bytes of a corner as the pipeline takes it.
pub const CORNER: usize = 28;

/// The land as the pilot's client knows and draws it.
#[derive(Default)]
pub struct Far {
    spots: HashMap<(i32, i32), Option<Spot>>,
    pub origin: [f64; 3],
    /// Four to a cell.
    pub mesh: Vec<Corner>,
}

/// A point of the ground, ready to be drawn.
#[derive(Clone, Copy, Default)]
struct Point {
    y: f32,
    color: Color,
    leaf: Color,
    trees: f32,
    kind: f32,
    water: Option<(f32, Color)>,
}

impl Point {
    fn between(a: Point, b: Point) -> Point {
        Point {
            y: (a.y + b.y) / 2.0,
            color: std::array::from_fn(|i| (a.color[i] + b.color[i]) / 2.0),
            leaf: std::array::from_fn(|i| (a.leaf[i] + b.leaf[i]) / 2.0),
            trees: (a.trees + b.trees) / 2.0,
            kind: (a.kind + b.kind) / 2.0,
            water: a.water.or(b.water),
        }
    }
}

/// How deep under the loaded world the coarse land lies, to be seen only where that has holes.
const UNDER: f32 = 14.0;
/// How far over the land its picture is laid, so that no block of a shore lies under the water. The
/// shader takes it off again.
pub const OVER: f32 = 2.0;
/// Water as deep as this looks as deep as any.
const DEEP: f32 = 12.0;
/// Where no water is, and where the land is dead flat, too.
const DRY: f32 = -9000.0;
const FLAT: f32 = -9500.0;

/// The spots of one size about the jet, with one to spare on each side.
struct Grid {
    /// The first cell's place, in cells.
    from: [i32; 2],
    /// What is known of each: that there is no land is something to know, too.
    spots: Vec<Option<Option<Spot>>>,
}

const CELLS: i32 = REACH * 2;
const ROW: i32 = CELLS + 3;

impl Grid {
    fn told(&self, i: i32, j: i32) -> Option<Option<Spot>> {
        self.spots[((j + 1) * ROW + i + 1) as usize]
    }

    fn spot(&self, i: i32, j: i32) -> Option<Spot> {
        self.told(i, j).flatten()
    }
}

impl Far {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Takes in a tile.
    pub fn take(&mut self, tile: Tile, spots: impl Iterator<Item = Option<Spot>>) {
        self.spots.extend(tile.spots().zip(spots));
    }

    /// Whether any land is known at all.
    pub fn is_empty(&self) -> bool {
        self.mesh.is_empty()
    }

    /// How high the coarse land is at a place, or the water on it, and which of the two.
    pub fn surface(&self, x: f64, z: f64) -> Option<(f64, bool)> {
        let height = self.height(x, z)?;
        let near = [x, z].map(|v| (v / f64::from(GAP)).round() as i32);
        let spot = (0..SIZES).find_map(|size| self.spots.get(&(near[0] >> size << size, near[1] >> size << size)).copied().flatten());
        let water = spot.is_some_and(|s| s.water != NONE && f64::from(s.water) >= height - 1.0);
        Some((height, water))
    }

    /// How high the coarse land, or the water on it, is at a place.
    pub fn height(&self, x: f64, z: f64) -> Option<f64> {
        let gap = f64::from(GAP);
        for size in 0..SIZES {
            let wide = gap * f64::from(1 << size);
            let (cx, cz) = ((x / wide).floor(), (z / wide).floor());
            let (tx, tz) = (x / wide - cx, z / wide - cz);
            let at = |i: i32, j: i32| {
                let s = (*self.spots.get(&((cx as i32 + i) << size, (cz as i32 + j) << size))?)?;
                Some(f64::from(s.height.max(s.water)))
            };
            if let (Some(a), Some(b), Some(c), Some(d)) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1)) {
                return Some((a * (1.0 - tx) + b * tx) * (1.0 - tz) + (c * (1.0 - tx) + d * tx) * tz);
            }
        }
        None
    }

    fn grid(&self, mid: [i32; 2], size: usize) -> Grid {
        // Starts at an even cell, so that every coarser cell is replaced as a whole.
        let from = mid.map(|m| ((m >> (size + 1)) << 1) - REACH);
        let spots = (0..ROW * ROW).map(|n| {
            let (i, j) = (n % ROW - 1, n / ROW - 1);
            self.spots.get(&((from[0] + i) << size, (from[1] + j) << size)).copied()
        });
        Grid { from, spots: spots.collect() }
    }

    /// Lays out the land about `at` in the colours of `palette`. `there` are the chunks the game
    /// itself draws. It lies deep under them, over the pale ones, and is left out under whole ones. Up to `soon`
    /// blocks from `at` one that is not there yet may be before the land is laid out anew, and pale.
    pub fn build(&mut self, at: [f64; 3], finest: usize, there: &There, soon: f64, palette: &Palette) {
        let mid = [at[0], at[2]].map(|v| (v / f64::from(GAP)).floor() as i32);
        // Forgets what is far behind.
        if self.spots.len() > 14_000 {
            let far = REACH << (SIZES - 1);
            self.spots.retain(|(x, z), _| {
                let off = (x - mid[0]).abs().max((z - mid[1]).abs());
                let size = (x | z | 1 << (SIZES - 1)).trailing_zeros();
                off <= (REACH + 10) << size && off <= far * 3 / 2
            });
        }
        self.origin = [f64::from(mid[0] * GAP), 0.0, f64::from(mid[1] * GAP)];
        // A flat world has no trees, and not a block that stands out.
        let mut heights = self.spots.values().flatten().map(|s| s.height);
        let first = heights.next();
        let flat = self.spots.len() > 60 && heights.all(|h| Some(h) == first);
        let mut mesh = std::mem::take(&mut self.mesh);
        mesh.clear();
        let edge = there.keys().fold([i32::MAX, i32::MAX, i32::MIN, i32::MIN], |e, c| {
            [e[0].min(c.0), e[1].min(c.1), e[2].max(c.0), e[3].max(c.1)]
        });
        let soon = [at[0], at[2]].map(|v| [((v - soon) / 16.0).floor() as i32, ((v + soon) / 16.0).floor() as i32]);
        // Which cells of the coarser size are drawn by the cells of this one.
        let mut parted: Option<(Grid, Vec<bool>)> = None;
        for size in (finest..SIZES).rev() {
            let grid = self.grid(mid, size);
            let split = |x: i32, z: i32| match &parted {
                None => true,
                Some((g, s)) => {
                    let (i, j) = (x - g.from[0], z - g.from[1]);
                    (0..CELLS).contains(&i) && (0..CELLS).contains(&j) && s[(j * CELLS + i) as usize]
                }
            };
            // This size's own cells that the next finer one takes over.
            let finer = (size > finest).then(|| self.grid(mid, size - 1));
            let parts: Vec<bool> = (0..CELLS * CELLS)
                .map(|n| {
                    let (i, j) = (n % CELLS, n / CELLS);
                    let Some(f) = &finer else { return false };
                    let (x, z) = ((grid.from[0] + i) * 2 - f.from[0], (grid.from[1] + j) * 2 - f.from[1]);
                    (0..CELLS).contains(&x)
                        && (0..CELLS).contains(&z)
                        && (0..9).all(|k| f.told(x + k % 3, z + k / 3).is_some())
                })
                .collect();
            let top = parted.is_none();
            for n in 0..CELLS * CELLS {
                let (i, j) = (n % CELLS, n / CELLS);
                let (x, z) = (grid.from[0] + i, grid.from[1] + j);
                if parts[n as usize] || !split(x >> 1, z >> 1) {
                    continue;
                }
                cell(&mut mesh, &grid, palette, [i, j], size, top, flat, &split, there, soon, edge, self.origin);
            }
            parted = Some((grid, parts));
        }
        self.mesh = mesh;
    }

    /// The drawn land as the pipeline takes it, seen from `eye`.
    pub fn vertices(&self, eye: [f64; 3], room: Room) -> Vec<u8> {
        let off: [f32; 3] = std::array::from_fn(|i| (self.origin[i] - eye[i]) as f32);
        let mut out = Vec::with_capacity(self.mesh.len() * CORNER);
        for c in &self.mesh {
            for i in 0..3 {
                out.extend_from_slice(&(c.at[i] + off[i]).to_le_bytes());
            }
            out.extend_from_slice(&c.wet[0].to_le_bytes());
            // The shader finds how much nearer it stands behind the point.
            let kind = c.wet[1].floor();
            let near = if c.wet[1] > kind { (1.0 - room.part([0, 1, 2].map(|i| f64::from(c.at[i] + off[i])))) * 0.4 } else { 0.0 };
            out.extend_from_slice(&(kind + near as f32).to_le_bytes());
            out.extend_from_slice(&c.color);
            out.extend_from_slice(&c.leaf);
        }
        out
    }
}

/// One cell of the land, and the water on it.
#[allow(clippy::too_many_arguments)]
fn cell(
    mesh: &mut Vec<Corner>,
    grid: &Grid,
    palette: &Palette,
    [i, j]: [i32; 2],
    size: usize,
    top: bool,
    flat: bool,
    split: &dyn Fn(i32, i32) -> bool,
    there: &There,
    soon: [[i32; 2]; 2],
    edge: [i32; 4],
    origin: [f64; 3],
) {
    let gap = GAP << size;
    let point = |i: i32, j: i32| -> Option<Point> {
        let s = grid.spot(i, j)?;
        let h = |i, j| grid.spot(i, j).map_or(f32::from(s.height), |s| f32::from(s.height));
        let wide = (gap * 2) as f32;
        let (dx, dz) = ((h(i + 1, j) - h(i - 1, j)) / wide, (h(i, j + 1) - h(i, j - 1)) / wide);
        // The sun stands high in the south-east; slopes are lit as if they were steeper.
        let n = [-dx * 1.7, 1.0, -dz * 1.7];
        let long = (n[0] * n[0] + 1.0 + n[2] * n[2]).sqrt();
        let sun = (n[0] * 0.46 + 0.80 + n[2] * 0.38) / long;
        // Blocks are as bright as each other on top. This much is left of the shape from afar.
        let light = 0.76 + 0.30 * sun.clamp(0.0, 1.0);
        let Cover { mut trees, kind, .. } = COVERS[usize::from(s.cover).min(COVERS.len() - 1)];
        let [color, leaf] = palette.cover(s.cover).map(|c| c.map(|v| v * light));
        if s.cover == END && (0..9).any(|k| grid.spot(i + k % 3 - 1, j + k / 3 - 1).is_none()) {
            // A shore, for the shader to make a ragged one of.
            trees = 100;
        } else if flat {
            trees = 0;
        }
        Some(Point {
            y: f32::from(s.height),
            color,
            leaf,
            trees: f32::from(trees) / 100.0,
            kind,
            water: (s.water != NONE).then(|| (f32::from(s.water) - 0.1, palette.sea(s.sea))),
        })
    };
    // On a side it shares with a coarser cell the land runs straight, as it does there.
    let corner = |i: i32, j: i32| -> Option<Point> {
        let (x, z) = (grid.from[0] + i, grid.from[1] + j);
        let straight = match (x & 1, z & 1) {
            (1, 0) => !(split(x >> 1, z >> 1) && split(x >> 1, (z >> 1) - 1)),
            (0, 1) => !(split(x >> 1, z >> 1) && split((x >> 1) - 1, z >> 1)),
            _ => false,
        };
        let sides = match (x & 1, straight && !top) {
            (_, false) => return point(i, j),
            (1, _) => [point(i - 1, j), point(i + 1, j)],
            _ => [point(i, j - 1), point(i, j + 1)],
        };
        sides[0].zip(sides[1]).map(|(a, b)| Point::between(a, b))
    };
    let (Some(a), Some(b), Some(c), Some(d)) = (corner(i, j), corner(i, j + 1), corner(i + 1, j + 1), corner(i + 1, j)) else { return };
    let (x, z) = ((grid.from[0] + i) * gap, (grid.from[1] + j) * gap);

    // Under what the game draws itself it is left out, or lies deep. Over a pale chunk it stays.
    let chunks = [x >> 4, z >> 4, (x + gap - 1) >> 4, (z + gap - 1) >> 4];
    let near = chunks[0] <= edge[2] + 1 && chunks[1] <= edge[3] + 1 && chunks[2] >= edge[0] - 1 && chunks[3] >= edge[1] - 1;
    let mut under = (chunks[0]..=chunks[2]).flat_map(|x| (chunks[1]..=chunks[3]).map(move |z| (x, z)));
    if near && under.clone().all(|c| there.get(&c) == Some(&Look::Whole)) {
        return;
    }
    let [sx, sz] = soon;
    let about = sx[0] < sx[1] && chunks[0] <= sx[1] && chunks[1] <= sz[1] && chunks[2] >= sx[0] && chunks[3] >= sz[0];
    let coming = |(x, z): (i32, i32)| about && (sx[0]..=sx[1]).contains(&x) && (sz[0]..=sz[1]).contains(&z);
    let over = (near || about) && under.any(|c| there.get(&c).map_or(coming(c), |l| *l == Look::Pale));
    let sunk = |x: i32, z: i32| {
        // A corner is shared by four chunks.
        let deep = |k: i32| there.get(&((x - k % 2) >> 4, (z - k / 2) >> 4)).is_some_and(|l| *l != Look::Pale);
        let any = near && !over && (0..4).any(deep);
        if any { UNDER } else { 0.0 }
    };
    let places = [[0, 0], [0, 1], [1, 1], [1, 0]].map(|[p, q]| [x + p * gap, z + q * gap]);
    let points = [a, b, c, d];
    let level = points.iter().filter_map(|p| p.water).map(|w| w.0).fold(DRY, f32::max);
    // Each corner with two colours and the number that goes with either. Something behind the point of
    // the kind of land says that this lies over a chunk.
    let mut put = |heights: [f32; 4], kind: f32, colors: [[(Color, f32); 2]; 4]| {
        let wet = if over { kind + 0.25 } else { kind };
        for k in 0..4 {
            let [px, pz] = places[k];
            let [color, leaf] = colors[k].map(|([r, g, b], a)| [r, g, b, a * 255.0].map(|c| c.clamp(0.0, 255.0) as u8));
            mesh.push(Corner {
                at: [
                    (f64::from(px) - origin[0]) as f32,
                    heights[k] - sunk(px, pz),
                    (f64::from(pz) - origin[2]) as f32,
                ],
                wet: [if flat && level <= DRY { FLAT } else { level - sunk(px, pz) }, wet],
                color,
                leaf,
            });
        }
    };
    if points.iter().any(|p| p.y + OVER > level) {
        let end = grid.spot(i, j).is_some_and(|s| s.cover == END);
        put(points.map(|p| p.y + OVER), if end { -1.0 } else { 0.0 }, points.map(|p| [(p.color, p.trees), (p.leaf, p.kind)]));
    }
    if level > DRY {
        let any = points.iter().find_map(|p| p.water).map_or([0.0; 3], |w| w.1);
        let depth = |p: Point| ((level - p.y) / DEEP).clamp(0.0, 1.0);
        put([level; 4], 1.0, points.map(|p| [(p.water.map_or(any, |w| w.1), depth(p)), ([0.0; 3], 0.0)]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A land of hills, with a lake, as the generator would tell it.
    fn hills(x: i32, z: i32) -> Spot {
        let (x, z) = (f64::from(x * GAP), f64::from(z * GAP));
        let height = (80.0 + 40.0 * (x / 400.0).sin() + 30.0 * (z / 300.0).cos()) as i16;
        Spot { height, water: if height < 63 { 63 } else { NONE }, cover: 1, sea: 0 }
    }

    fn told(at: [f64; 2], go: [f64; 2], tiles: usize) -> Far {
        let mut far = Far::default();
        for tile in wanted(at, go, 0).into_iter().take(tiles) {
            far.take(tile, tile.spots().map(|(x, z)| Some(hills(x, z))));
        }
        far
    }

    #[test]
    fn it_covers_the_land_once_and_without_holes() {
        for tiles in [40, 90, 1000] {
            let at = [1234.0, -777.0];
            let mut far = told(at, [0.0; 2], tiles);
            far.build([at[0], 200.0, at[1]], 0, &There::new(), 0.0, &Palette::default());
            let land: f64 = far.mesh.chunks(4).filter(|q| q[0].wet[1] == 0.0).map(area).sum();
            let wet: f64 = far.mesh.chunks(4).filter(|q| q[0].wet[1] > 0.0).map(area).sum();
            let whole = f64::from(RANGE * 2.0).powi(2);
            if tiles == 1000 {
                assert!(land <= whole && land + wet >= whole, "{land} {wet} {whole}");
                assert!((1500..4500).contains(&(far.mesh.len() / 4)), "{}", far.mesh.len() / 4);
            }
            // Neighbours meet: every height at a place is the same, in every cell that has it.
            let mut seen: HashMap<(i32, i32), f32> = HashMap::new();
            for q in far.mesh.chunks(4).filter(|q| q[0].wet[1] == 0.0) {
                for c in q {
                    let at = (c.at[0] as i32, c.at[2] as i32);
                    let y = *seen.entry(at).or_insert(c.at[1]);
                    assert!((y - c.at[1]).abs() < 0.01, "{at:?} {y} {}", c.at[1]);
                }
            }
        }
    }

    fn area(q: &[Corner]) -> f64 {
        f64::from((q[2].at[0] - q[0].at[0]) * (q[2].at[2] - q[0].at[2])).abs()
    }

    #[test]
    fn a_coarse_side_runs_straight_past_a_finer_one() {
        let at = [0.0, 0.0];
        let mut far = told(at, [0.0; 2], 1000);
        far.build([0.0, 200.0, 0.0], 0, &There::new(), 0.0, &Palette::default());
        // Along the outer side of the finest land, each odd corner lies between its neighbours.
        let edge = f32::from((REACH * GAP) as i16);
        let mut row: Vec<_> = far.mesh.chunks(4).filter(|q| q[0].wet[1] == 0.0).flatten().filter(|c| c.at[0] == -edge && c.at[2].abs() < edge).map(|c| (c.at[2] as i32, c.at[1])).collect();
        row.sort_by(|a, b| a.0.cmp(&b.0));
        row.dedup();
        let odd: Vec<_> = row.windows(3).filter(|w| (w[1].0 / GAP) % 2 != 0 && w[1].0 - w[0].0 == GAP && w[2].0 - w[1].0 == GAP).collect();
        assert!(odd.len() > 4, "{}", odd.len());
        for w in odd {
            assert!((w[1].1 - (w[0].1 + w[2].1) / 2.0).abs() < 0.01, "{w:?}");
        }
    }

    #[test]
    fn it_makes_room_for_the_loaded_world() {
        let mut far = told([0.0; 2], [0.0; 2], 1000);
        let there: There = (-8..8).flat_map(|x| (-8..8).map(move |z| ((x, z), Look::Whole))).collect();
        far.build([0.0, 100.0, 0.0], 0, &there, 0.0, &Palette::default());
        for q in far.mesh.chunks(4) {
            let mid = [0, 2].map(|i| (q[0].at[i] + q[2].at[i]) / 2.0);
            assert!(mid[0].abs() > 128.0 || mid[1].abs() > 128.0, "{mid:?}");
        }
        let side = far.mesh.iter().find(|c| c.at[0] == 128.0 && c.at[2] == 0.0).unwrap();
        assert!((side.at[1] - OVER + UNDER - f32::from(hills(4, 0).height)).abs() < 0.01);
    }

    #[test]
    fn no_hole_shows_through_a_chunk_that_is_coming_up() {
        let whole = f64::from(RANGE * 2.0).powi(2);
        let mut far = told([0.0; 2], [0.0; 2], 1000);
        // In a flight at top speed every chunk is new.
        let there: There = (-8..8).flat_map(|x| (-8..8).map(move |z| ((x, z), Look::New))).collect();
        far.build([0.0, 100.0, 0.0], 0, &there, 0.0, &Palette::default());
        let all: f64 = far.mesh.chunks(4).map(area).sum();
        assert!(all >= whole, "{all} {whole}");
        // Deep enough not to stand out of the game's own land.
        for c in far.mesh.iter().filter(|c| c.at[0].abs() < 128.0 && c.at[2].abs() < 128.0 && c.wet[1] == 0.0) {
            let land = f32::from(hills(c.at[0] as i32 / GAP, c.at[2] as i32 / GAP).height);
            assert!((c.at[1] - OVER + UNDER - land).abs() < 0.01, "{c:?} {land}");
        }
        // One whole chunk among them is not yet a cell's worth of ground.
        far.build([0.0, 100.0, 0.0], 0, &there.into_iter().map(|(at, _)| (at, if at == (0, 0) { Look::Whole } else { Look::New })).collect(), 0.0, &Palette::default());
        assert!(far.mesh.chunks(4).map(area).sum::<f64>() >= whole);
    }

    #[test]
    fn a_fast_jet_sees_the_land_over_chunks_that_are_still_pale() {
        let whole = f64::from(RANGE * 2.0).powi(2);
        let mut far = told([0.0; 2], [0.0; 2], 1000);
        let look = |x: i32| if x < 0 { Look::Whole } else { Look::Pale };
        let there: There = (-8..8).flat_map(|x| (-8..8).map(move |z| ((x, z), look(x)))).collect();
        far.build([0.0, 100.0, 0.0], 0, &there, 0.0, &Palette::default());
        let over = |q: &[Corner]| q[0].wet[1].fract() != 0.0;
        let mut seen = 0;
        for q in far.mesh.chunks(4) {
            let mid = [0, 2].map(|i| (q[0].at[i] + q[2].at[i]) / 2.0);
            let pale = mid[0] > 0.0 && mid[0] < 128.0 && mid[1].abs() < 128.0;
            assert_eq!(over(q), pale, "{mid:?}");
            assert!(!(mid[0] < 0.0 && mid[0] > -128.0 && mid[1].abs() < 128.0), "land under whole chunks at {mid:?}");
            // It lies where the land is, not under it, and is still told from water.
            for c in q.iter().filter(|c| pale && c.wet[1] < 0.5) {
                let land = f32::from(hills(c.at[0] as i32 / GAP, c.at[2] as i32 / GAP).height);
                assert!((c.at[1] - OVER - land).abs() < 0.01, "{c:?} {land}");
            }
            seen += usize::from(pale);
        }
        assert!(seen >= 32, "{seen}");
        // Also where one may be by the next frame, and no further. A whole one stays as it is.
        far.build([0.0, 100.0, 0.0], 0, &there, 200.0, &Palette::default());
        for q in far.mesh.chunks(4) {
            let mid = [0, 2].map(|i| (q[0].at[i] + q[2].at[i]) / 2.0);
            let off = mid[0].abs().max(mid[1].abs());
            assert!(if off < 200.0 { over(q) } else { off < 240.0 || !over(q) }, "{mid:?}");
        }
        let left: f64 = far.mesh.chunks(4).filter(|q| q[0].wet[1] < 0.5).map(area).sum();
        assert!(left < whole);
    }

    #[test]
    fn a_chunk_is_whole_once_it_has_come_up() {
        let c = Shown { first: u32::MAX - 5, last: 3 };
        assert_eq!([3, 9, 20, 33, 34].map(|t| c.look(t, false)), [Look::New, Look::New, Look::New, Look::New, Look::Whole]);
        assert_eq!([3, 9, 10, 33, 34].map(|t| c.look(t, true)), [Look::Pale, Look::Pale, Look::New, Look::New, Look::Whole]);
        assert_eq!(Shown::now(7), Shown { first: 7, last: 7 });
        // The slower modes of every jet see the game's own land from the first moment.
        assert!(!fast([4.4, 0.0, 0.0]) && !fast([0.0, -30.0, 5.0]) && fast([20.0, 0.0, -20.0]));
    }

    #[test]
    fn land_over_a_chunk_stands_between_the_jet_and_the_hills() {
        for high in [-50.0, 0.5, 3.0, 25.0, 45.0, 60.0, 120.0, 400.0] {
            for wide in [0.0, 30.0, 90.0, 300.0] {
                for eye in [[-40.0, 8.0, 0.0], [0.0, 45.0, 0.0], [0.0, -6.0, 20.0], [0.0; 3]] {
                    let (room, off) = (Room::new(eye, [0.0; 3], eye[1] - high), [wide, -high, 0.0]);
                    let part = room.part(off);
                    assert!(part > 0.0 && part < 1.0 && room.on_top(off) < part, "{off:?} {eye:?}: {part}");
                    // Behind the jet or under it, but where that all but scrapes the ground.
                    let far = off[0] * room.ahead[0] * part;
                    assert!(part > 0.79 || far >= room.away - 0.01 || part * high >= room.low - 0.01, "{off:?} {eye:?}: {part}");
                    // Of two things in one direction the nearer stays the nearer.
                    for less in [0.2, 0.7, 0.95, 0.999] {
                        assert!(room.part(off.map(|v| v * less)) * less < part, "{off:?} {eye:?} {less}");
                    }
                }
            }
        }
        // Low over a wood hardly a tree shows, high over it whoever flies there does.
        let room = Room::new([-40.0, 8.0, 0.0], [0.0; 3], -37.0);
        assert!(45.0 * (1.0 - room.part([200.0, -45.0, 0.0])) > 25.0);
        let room = Room::new([-40.0, 8.0, 0.0], [0.0; 3], -292.0);
        assert!((room.part([100.0, -300.0, 0.0]) * 300.0 - 250.0).abs() < 0.01);
        // What the shader is told: the kind of land before the point, how much nearer behind it.
        let mut far = told([0.0; 2], [0.0; 2], 1000);
        let there: There = [((0, 0), Look::Pale)].into();
        far.build([0.0, 100.0, 0.0], 0, &there, 0.0, &Palette::default());
        let bytes = far.vertices([0.0, 200.0, 0.0], Room::new([0.0, 200.0, 0.0], [30.0, 192.0, 0.0], 70.0));
        let kinds: Vec<f32> = bytes.chunks(CORNER).map(|c| f32::from_le_bytes([c[16], c[17], c[18], c[19]])).collect();
        assert!(kinds.iter().zip(&far.mesh).all(|(k, c)| k.floor() == c.wet[1].floor() && (k.fract() > 0.0) == (c.wet[1].fract() > 0.0) && k.fract() < 0.4));
        assert!(kinds.iter().filter(|k| k.fract() > 0.0).count() >= 4);
    }

    #[test]
    fn what_is_ahead_and_near_is_asked_for_first() {
        let tiles = wanted([0.0; 2], [33.5, 0.0], 0);
        assert!(tiles.len() < 220, "{}", tiles.len());
        let ahead = tiles.iter().take(20).filter(|t| t.x >= 0 || t.size > 2).count();
        assert!(ahead >= 13, "{ahead}");
        // The whole view is asked for, coarse land among the first.
        assert!(tiles.iter().take(30).any(|t| t.size == 4));
        assert!(wanted([0.0; 2], [33.5, 0.0], 2).iter().all(|t| t.size >= 2));
        assert!(tiles.iter().all(|t| t.sound()));
    }

    #[test]
    fn it_forgets_what_lies_behind_and_knows_how_high_the_land_is() {
        let mut far = Far::default();
        let mut x = 0.0;
        for _ in 0..60 {
            for tile in wanted([x, 0.0], [33.5, 0.0], 0) {
                far.take(tile, tile.spots().map(|(x, z)| Some(hills(x, z))));
            }
            far.build([x, 90.0, 0.0], 0, &There::new(), 0.0, &Palette::default());
            x += 670.0;
        }
        assert!(far.spots.len() < 20_000, "{}", far.spots.len());
        let h = far.height(x - 600.0, 10.0).unwrap();
        assert!((40.0..160.0).contains(&h), "{h}");
        assert_eq!(far.height(-9.0e5, 0.0), None);
    }

    #[test]
    fn every_place_has_its_look() {
        let name = |biome, on| COVERS[usize::from(dressed(biome, on))].name;
        assert_eq!(name("plains", None), "plains");
        assert_eq!(name("dark_forest", None), "dark");
        assert_eq!(name("old_growth_pine_taiga", Some(cover("podzol"))), "podzol");
        assert_eq!(name("snowy_taiga", None), "snowy trees");
        assert_eq!(name("desert", Some(cover("sand"))), "sand");
        assert_eq!(name("ocean", Some(cover("gravel"))), "gravel");
        assert_eq!(name("cherry_grove", None), "cherry");
        assert_eq!(name("jagged_peaks", Some(cover("stone"))), "snow");
        assert_eq!(name("some_mod_biome", None), "plains");
        assert_eq!(name("end_highlands", Some(cover("end stone"))), "end stone");
        let water = |biome| SEAS[usize::from(sea(biome))].0;
        assert_eq!(["deep_lukewarm_ocean", "warm_ocean", "river", "deep_frozen_ocean"].map(water), ["lukewarm", "warm", "", "frozen"]);
        assert_eq!(["frozen_river", "snowy_plains"].map(water), ["ice"; 2]);
    }

    #[test]
    fn a_flat_world_has_no_trees_and_a_real_one_has() {
        for (flat, trees) in [(true, 0), (false, 158)] {
            let mut far = Far::default();
            for tile in wanted([0.0; 2], [0.0; 2], 0) {
                far.take(tile, tile.spots().map(|(x, z)| Some(if flat { Spot { height: -61, water: NONE, ..hills(x, z) } } else { hills(x, z) })));
            }
            far.build([0.0, 100.0, 0.0], 0, &There::new(), 0.0, &Palette::default());
            assert!(far.mesh.iter().filter(|c| c.wet[1] == 0.0).all(|c| c.color[3] == trees && (c.wet[0] == FLAT) == flat));
        }
    }

    #[test]
    fn an_island_in_the_end_has_a_shore_and_no_water() {
        assert_eq!(cover("end stone"), END);
        let island = |x: i32, z: i32| {
            (x.abs() <= 3 && z.abs() <= 3).then_some(Spot { height: 60, water: NONE, cover: END, sea: 0 })
        };
        let mut far = Far::default();
        for tile in wanted([0.0; 2], [0.0; 2], 0) {
            far.take(tile, tile.spots().map(|(x, z)| island(x, z)));
        }
        far.build([0.0, 100.0, 0.0], 0, &There::new(), 0.0, &Palette::default());
        assert_eq!(far.mesh.len() / 4, 36);
        for c in &far.mesh {
            let out = c.at[0].abs().max(c.at[2].abs()) as i32 / GAP;
            assert_eq!((c.wet[1], c.color[3]), (-1.0, if out == 3 { 255 } else { 0 }), "{c:?}");
        }
    }

    #[test]
    fn the_bytes_are_what_the_pipeline_takes() {
        let mut far = told([5.0e6, 0.0], [0.0; 2], 60);
        far.build([5.0e6, 100.0, 0.0], 0, &There::new(), 0.0, &Palette::default());
        let bytes = far.vertices([5.0e6, 100.0, 0.0], Room::default());
        assert_eq!(bytes.len(), far.mesh.len() * CORNER);
        // Of grassy land with trees: its colours come last, the kind of land behind the leaves.
        let n = far.mesh.iter().position(|c| c.wet[1] == 0.0).unwrap();
        let (land, own) = (far.mesh[n], &bytes[n * CORNER..][..CORNER]);
        assert_eq!((&own[20..24], &own[24..]), (&land.color[..], &land.leaf[..]));
        assert_eq!((land.color[3], land.leaf[3]), (158, 127));
        let x = f32::from_le_bytes(bytes[..4].try_into().unwrap());
        assert!(x.abs() < RANGE * 1.2, "seen from the eye, not from the middle of the world: {x}");
    }
}
