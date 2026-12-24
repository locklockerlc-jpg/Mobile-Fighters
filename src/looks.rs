//! The mod's own shaders: what they are, and whether this phone can draw them. One that cannot be
//! built is left out, and what it would have drawn is drawn plainer or not at all.
use mod_api::*;

const LAND: &str = "mobile_fighters:land";
const FX: &str = "mobile_fighters:fx";

/// The pipelines of this load of the game.
#[derive(Clone, Copy, Default)]
pub struct Looks {
    pub land: Option<RenderPipelineRef>,
    /// Flames, smoke and lights.
    pub fx: Option<RenderPipelineRef>,
}

fn id(text: &str) -> Identifier {
    Identifier::parse(text).expect("a name of this mod's own")
}

pub fn register(event: &mut RegisterRenderPipelinesEvent<'_>) {
    let land = RenderPipeline::new(id(LAND), id("mobile_fighters:core/land"), PipelineBlend::Opaque, WorldDepth::Tested);
    event.register(land.depth_write(true).optional());
    // What the shader gives is added to the picture, after its alpha has taken from that.
    let over = BlendFunction::separate(BlendFactor::One, BlendFactor::OneMinusSrcAlpha, BlendFactor::Zero, BlendFactor::One);
    let fx = RenderPipeline::new(id(FX), id("mobile_fighters:core/fx"), PipelineBlend::Custom(over), WorldDepth::Tested);
    event.register(fx.optional());
}

impl Looks {
    pub fn find(assets: &dyn RenderAssets) -> Self {
        let get = |name: &str| assets.render_pipeline(&id(name)).ok();
        Self { land: get(LAND), fx: get(FX) }
    }
}
