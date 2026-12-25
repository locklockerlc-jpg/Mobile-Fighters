//! The mod's own shaders: what they are, and whether this phone can draw them. One that cannot be
//! built is left out, and what it would have drawn is drawn plainer or not at all.
use mod_api::*;

const LAND: &str = "mobile_fighters:land";
const FX: &str = "mobile_fighters:fx";
/// What the land's shader is told once for all of it.
pub const COLORS: &str = "LandColors";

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
    // A corner as land.rs writes it.
    let corner = VertexFormat::builder(VertexStepMode::Vertex)
        .attribute("Position", VertexAttributeFormat::Float32x3)
        .attribute("UV0", VertexAttributeFormat::Float32x2)
        .attribute("Color", VertexAttributeFormat::Unorm8x4)
        .attribute("Leaf", VertexAttributeFormat::Unorm8x4)
        .build();
    if let Ok(corner) = corner {
        let land = RenderPipeline::new(id(LAND), id("mobile_fighters:core/land"), PipelineBlend::Opaque, WorldDepth::Tested);
        event.register(land.vertex_binding(0, corner).uniform_buffer(COLORS, 48).depth_write(true).optional());
    }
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
