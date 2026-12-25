//! The colours of the far land. None of them is written down here: they are asked of the running
//! game, of its blocks' own pictures and its biomes' own tints, so that the land looks like the
//! loaded world next to it, whatever resource pack that wears.

use super::land::{COVERS, SEAS};
use mod_api::*;
use std::collections::HashMap;

/// Red, green and blue, 0 to 255.
pub type Color = [f32; 3];

/// What each biome tints its grass, leaves and water with, by its name.
pub type Tints = HashMap<String, BiomeColors>;

/// For what the game cannot tell.
const PLAIN: Color = [128.0; 3];
/// The sides of a block, as [`BlockSprites::sides`] counts them.
const TOP: usize = 1;
const SIDE: usize = 2;

/// The far land's colours as this client's game has them now.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    /// By cover: the ground, and the leaves of the trees on it.
    covers: Vec<[Color; 2]>,
    /// By kind of water.
    seas: Vec<Color>,
    /// What lies under grass, what lies under that, and what trees stand on.
    under: [Color; 3],
}

impl Default for Palette {
    fn default() -> Self {
        Self { covers: vec![[PLAIN; 2]; COVERS.len()], seas: vec![PLAIN; SEAS.len()], under: [PLAIN; 3] }
    }
}

impl Palette {
    /// Looks at every block that the land is made of.
    pub fn of(host: &dyn ClientHost, tints: &Tints) -> Self {
        let mut seen = HashMap::new();
        let mut look = |block: &'static str, side: usize| *seen.entry((block, side)).or_insert_with(|| face(host, block, side));
        let water = picture(host, host.texture_sprites(&["block/water_still"]).pop().flatten());
        let mut mix = |blocks: &'static str, side: usize, biome: &str| {
            let tints = tints.get(biome);
            mean(blocks.split_whitespace().filter_map(|b| match b {
                "water" => Some(tinted(water?, Some(TintSource::Water), tints)),
                _ => look(b, side).map(|(own, tint)| tinted(own, tint, tints)),
            }))
        };
        let covers = COVERS.map(|c| {
            let ground = mix(c.ground, TOP, c.biome).unwrap_or(PLAIN);
            [ground, mix(c.leaves, TOP, c.biome).unwrap_or(ground)]
        });
        Self {
            covers: covers.to_vec(),
            seas: SEAS.map(|s| mix(s.1, TOP, s.2).unwrap_or(PLAIN)).to_vec(),
            under: ["dirt", "stone", "oak_log"].map(|b| mix(b, SIDE, "").unwrap_or(PLAIN)),
        }
    }

    /// The ground of a cover, and the leaves over it.
    pub fn cover(&self, cover: u8) -> [Color; 2] {
        self.covers.get(usize::from(cover)).copied().unwrap_or([PLAIN; 2])
    }

    pub fn sea(&self, sea: u8) -> Color {
        self.seas.get(usize::from(sea)).copied().unwrap_or(PLAIN)
    }

    /// What the land's shader is told once: `LandColors`.
    pub fn under(&self) -> Vec<u8> {
        self.under.iter().flat_map(|c| [c[0], c[1], c[2], 255.0]).flat_map(|v| (v / 255.0).to_le_bytes()).collect()
    }
}

/// What side `side` of a block looks like from afar, and what tints that.
fn face(host: &dyn ClientHost, block: &str, side: usize) -> Option<(Color, Option<TintSource>)> {
    let sprites = host.block_sprites(&[host.block_state_id(block)?]).pop()??;
    let face = sprites.sides[side].first()?;
    Some((picture(host, Some(face.sprite))?, face.tint))
}

/// The mean colour of a picture of the game's.
fn picture(host: &dyn ClientHost, sprite: Option<SpriteRef>) -> Option<Color> {
    let pixels = host.render_assets().atlas_sprite_pixels(sprite?).ok()?;
    average(&pixels.rgba)
}

/// The mean of some pixels, what is clear left out.
fn average(rgba: &[u8]) -> Option<Color> {
    let mut sum = [0.0f64; 4];
    for p in rgba.chunks_exact(4) {
        for i in 0..3 {
            sum[i] += f64::from(p[i]) * f64::from(p[3]);
        }
        sum[3] += f64::from(p[3]);
    }
    (sum[3] > 0.0).then(|| [0, 1, 2].map(|i| (sum[i] / sum[3]) as f32))
}

fn mean(colors: impl Iterator<Item = Color>) -> Option<Color> {
    let (sum, n) = colors.fold(([0.0; 3], 0.0), |(s, n), c| ([0, 1, 2].map(|i| s[i] + c[i]), n + 1.0));
    (n > 0.0).then(|| sum.map(|v: f32| v / n))
}

/// A picture's colour under a tint, as the game multiplies the two.
fn tinted(own: Color, tint: Option<TintSource>, biome: Option<&BiomeColors>) -> Color {
    let by = match (tint, biome) {
        (Some(TintSource::Fixed(c)), _) => c,
        (Some(TintSource::Grass), Some(b)) => b.grass,
        (Some(TintSource::Foliage), Some(b)) => b.foliage,
        (Some(TintSource::DryFoliage), Some(b)) => b.dry_foliage,
        (Some(TintSource::Water), Some(b)) => b.water,
        _ => return own,
    };
    [0, 1, 2].map(|i| own[i] * (by >> (16 - 8 * i) & 255) as f32 / 255.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_counts_as_much_as_it_covers() {
        assert_eq!(average(&[200, 100, 0, 255, 0, 0, 0, 0]), Some([200.0, 100.0, 0.0]));
        assert_eq!(average(&[200, 100, 0, 255, 100, 0, 50, 255]), Some([150.0, 50.0, 25.0]));
        assert_eq!(average(&[9, 9, 9, 0]), None);
        assert_eq!(average(&[]), None);
    }

    #[test]
    fn a_biome_tints_only_what_takes_its_tint() {
        let biome = BiomeColors { grass: 0x80FF00, foliage: 0x00FF00, dry_foliage: 0xFF0000, water: 0x0000FF };
        let own = [100.0, 200.0, 50.0];
        assert_eq!(tinted(own, None, Some(&biome)), own);
        assert_eq!(tinted(own, Some(TintSource::Grass), None), own);
        assert_eq!(tinted(own, Some(TintSource::Foliage), Some(&biome)), [0.0, 200.0, 0.0]);
        assert_eq!(tinted(own, Some(TintSource::Water), Some(&biome)), [0.0, 0.0, 50.0]);
        assert_eq!(tinted(own, Some(TintSource::Fixed(0xFF00FF)), None), [100.0, 0.0, 50.0]);
        let grass = tinted(own, Some(TintSource::Grass), Some(&biome));
        assert!((grass[0] - 50.2).abs() < 0.1 && grass[1] == 200.0 && grass[2] == 0.0, "{grass:?}");
    }

    #[test]
    fn what_the_game_cannot_tell_is_plain() {
        let palette = Palette::default();
        assert_eq!(palette.cover(250), [PLAIN; 2]);
        assert_eq!(palette.sea(250), PLAIN);
        // Three colours of four numbers each.
        assert_eq!(palette.under().len(), 48);
        assert_eq!(mean([].into_iter()), None);
        assert_eq!(mean([[1.0, 2.0, 3.0], [3.0, 2.0, 1.0]].into_iter()), Some([2.0; 3]));
    }
}
