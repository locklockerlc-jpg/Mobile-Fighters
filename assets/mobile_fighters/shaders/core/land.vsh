#version 330
#extension GL_ARB_separate_shader_objects : require

#include <minecraft:dynamictransforms.glsl>
#include <minecraft:projection.glsl>

layout(location = 0) in vec3 Position;
layout(location = 1) in vec2 UV0;
layout(location = 2) in vec4 Color;
layout(location = 3) in vec4 Leaf;

layout(location = 0) out vec3 away;
layout(location = 1) out vec2 wet;
layout(location = 2) out vec4 cover;
layout(location = 3) out vec4 crown;

void main() {
    mat4 view = ProjMat * ModelViewMat;
    vec4 at = view * vec4(Position, 1.0);
    // Land over a chunk of the game's own stands nearer, as far as land.rs says behind the point: at
    // the same place in the picture, only with another depth.
    float over = fract(UV0.y);
    if (over > 0.0) at.z = (view * vec4(Position, 1.0 / (1.0 - over / 0.4))).z;
    // Drawn as far as it goes, past the far end of the game's own view.
    #ifdef RENDERPEARL_DEPTH_IS_ZERO_TO_ONE
    at.z = max(at.z, 1.0e-7 * at.w);
    #else
    at.z = max(at.z, -0.9999999 * at.w);
    #endif
    gl_Position = at;
    away = Position;
    wet = UV0;
    cover = Color;
    crown = Leaf;
}
