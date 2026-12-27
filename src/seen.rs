//! The land as this client has it: what the pilot's jet flies over, and what the camera sees past.

use super::pilot::{Land, P};
use mod_api::*;
use std::ops::ControlFlow;

/// Over it the Nether has a sky too.
pub const NETHER_ROOF: f64 = 128.0;

/// Whether nothing is over a place but a sky that gives light: none where its chunk is not there.
pub fn sky(host: &dyn ClientHost, level: LevelRef, at: P) -> Option<bool> {
    if !level.dimension_type(host)?.has_skylight {
        return Some(false);
    }
    let mut top = None;
    let column = [(at[0].floor() as i32, at[2].floor() as i32)];
    let _ = level.visit_surface_heights(host, &column, Heightmap::MotionBlocking, &mut |_, h| {
        top = h;
        ControlFlow::Continue(())
    });
    top.map(|top| at[1].floor() >= f64::from(top))
}

pub struct Seen<'a> {
    host: &'a dyn ClientHost,
    level: LevelRef,
    /// The far-off land as it is drawn, for where nothing better is known.
    far: Option<&'a super::land::Far>,
}

impl<'a> Seen<'a> {
    pub fn new(host: &'a dyn ClientHost, level: LevelRef) -> Self {
        Self { host, level, far: None }
    }

    /// The same, with the far-off land to go by where nothing better is known.
    pub fn over(self, far: &'a super::land::Far) -> Self {
        Self { far: Some(far), ..self }
    }

    fn is_leaves(&self, block: [i32; 3]) -> bool {
        self.level.block(self.host, block).and_then(|b| b.id(self.host)).is_some_and(|id| id.ends_with("_leaves"))
    }

    fn clip(&self, from: P, to: P, blocks: ClipBlock, fluids: ClipFluid) -> Option<ClipHit> {
        match self.level.clip(self.host, from, to, blocks, fluids, CollisionContext::Empty) {
            Ok(ClipOutcome::Hit(hit)) => Some(hit),
            _ => None,
        }
    }

    /// The first thing on the way that is no leaves.
    fn past_leaves(&self, mut from: P, to: P, blocks: ClipBlock) -> Option<ClipHit> {
        let go: P = std::array::from_fn(|i| to[i] - from[i]);
        let long = go.iter().map(|v| v * v).sum::<f64>().sqrt().max(1.0e-6);
        for _ in 0..12 {
            let hit = self.clip(from, to, blocks, ClipFluid::None)?;
            if !self.is_leaves(hit.block) {
                return Some(hit);
            }
            // Through a wood it goes on looking behind each tree.
            from = std::array::from_fn(|i| hit.location[i] + go[i] / long * 1.2);
            if (0..3).map(|i| (to[i] - from[i]) * go[i]).sum::<f64>() <= 0.0 {
                return None;
            }
        }
        None
    }

    /// How much of the way from `a` to `b` the camera has free sight on. Leaves only count for one
    /// that stands still: in flight the picture would jump at every tree.
    pub fn sight(&self, a: P, b: P, still: bool) -> f64 {
        let hit = if still { self.clip(a, b, ClipBlock::Visual, ClipFluid::None) } else { self.past_leaves(a, b, ClipBlock::Visual) };
        let far = |p: P| (0..3).map(|i| (p[i] - a[i]).powi(2)).sum::<f64>().sqrt();
        hit.map_or(1.0, |h| (far(h.location) / far(b).max(1.0e-6)).clamp(0.0, 1.0))
    }

    /// Whether going on from `at` by `go` a tick meets something within a second and a half.
    pub fn closing(&self, at: P, go: P) -> bool {
        let from = [at[0], at[1] + 1.5, at[2]];
        let speed = go.iter().map(|v| v * v).sum::<f64>().sqrt();
        let ticks = (240.0 / speed.max(0.1)).min(30.0);
        let to = std::array::from_fn(|i| from[i] + go[i] * ticks);
        self.clip(from, to, ClipBlock::Collider, ClipFluid::Any).is_some()
    }
}

impl Land for Seen<'_> {
    fn solids(&self, min: P, max: P) -> Vec<[P; 2]> {
        let mut out = Vec::new();
        let bounds = [min[0], min[1], min[2], max[0], max[1], max[2]];
        let _ = self.level.visit_block_collisions(self.host, bounds, &mut |shape: &VoxelShape| {
            let mut leaves = None;
            for [x, y, z, x2, y2, z2] in shape.boxes() {
                let cell = [(x + x2) / 2.0, (y + y2) / 2.0, (z + z2) / 2.0].map(|v| v.floor() as i32);
                if !*leaves.get_or_insert_with(|| self.is_leaves(cell)) {
                    out.push([[x, y, z], [x2, y2, z2]]);
                }
            }
            ControlFlow::Continue(())
        });
        out
    }

    fn bars(&self, from: P, to: P) -> Option<(P, bool)> {
        self.past_leaves(from, to, ClipBlock::Collider).filter(|h| !h.inside).map(|h| (h.location, h.face == BlockFace::Up))
    }

    fn height(&self, x: f64, z: f64) -> Option<f64> {
        let mut found = None;
        let column = [(x.floor() as i32, z.floor() as i32)];
        let _ = self.level.visit_surface_heights(self.host, &column, Heightmap::MotionBlocking, &mut |_, h| {
            found = h.map(f64::from);
            ControlFlow::Continue(())
        });
        found
    }

    fn guess(&self, x: f64, z: f64) -> Option<f64> {
        self.far.and_then(|f| f.height(x, z))
    }

    fn water(&self, at: P) -> bool {
        let block = self.level.block(self.host, at.map(|v| v.floor() as i32));
        block.and_then(|b| b.id(self.host)).is_some_and(|id| &*id == "minecraft:water")
    }

    fn sky(&self, high: f64) -> bool {
        self.level.dimension() != DimensionKey::NETHER || high > NETHER_ROOF
    }
}
