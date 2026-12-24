#version 330
#extension GL_ARB_separate_shader_objects : require

#include <minecraft:fog.glsl>
#include <minecraft:globals.glsl>

layout(location = 0) in vec3 away;
layout(location = 1) in vec2 ground;
layout(location = 2) in vec4 cover;

layout(location = 0) out vec4 fragColor;

float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}

void main() {
    float far = length(away);
    // How much ground, in blocks, one point of the screen covers: what is finer than that is left out.
    vec2 wide = fwidth(ground);
    float grain = max(wide.x, wide.y);
    vec3 look = away / max(far, 0.001);
    vec3 c = cover.rgb;
    float day = clamp(dot(FogColor.rgb, vec3(0.30, 0.45, 0.25)) * 1.4, 0.10, 1.0);

    if (cover.a > 0.75) {
        // Water: waves on their way, and the sky in it where it is looked at from the side.
        float t = GameTime * 24000.0 * 0.05;
        float swell = noise(ground / 23.0 + vec2(t * 0.11, t * 0.07)) - 0.5;
        float chop = noise(ground / 5.0 - vec2(t * 0.35, t * 0.2)) - 0.5;
        float keep = clamp(1.6 - grain / 5.0, 0.0, 1.0);
        c *= 1.0 + swell * 0.35 * clamp(2.0 - grain / 20.0, 0.0, 1.0) + chop * 0.30 * keep;
        float side = pow(1.0 - clamp(-look.y, 0.0, 1.0), 4.0);
        c = mix(c * day, FogColor.rgb, side * 0.55);
        c += vec3(0.9, 0.95, 1.0) * smoothstep(0.30, 0.46, chop + swell * 0.4) * keep * 0.22 * day;
    } else {
        float trees = cover.a * 2.0;
        // Lighter and darker fields, wide enough to be seen from high up.
        float fields = noise(ground / 97.0) * 0.6 + noise(ground / 31.0) * 0.4 - 0.5;
        c *= 1.0 + fields * 0.34;
        // One block and the next.
        float fine = clamp(1.7 - grain, 0.0, 1.0);
        c *= 1.0 + (hash(floor(ground)) - 0.5) * 0.20 * fine;
        // Trees, as square crowns with a shadow beside them.
        float seen = clamp(1.8 - grain / 4.0, 0.0, 1.0);
        vec3 leaves = c.r > c.g * 1.15 ? c * vec3(1.22, 1.04, 1.18) : c * vec3(0.60, 0.78, 0.55);
        if (seen > 0.0 && trees > 0.01) {
            vec2 step_ = vec2(7.0);
            vec2 cell = floor(ground / step_);
            float here = hash(cell + 3.7);
            vec2 mid = (cell + 0.5) * step_ + (vec2(hash(cell), hash(cell + 19.1)) - 0.5) * 2.6;
            float size = 1.6 + 1.6 * hash(cell + 7.3);
            vec2 off = abs(floor(ground - floor(mid)) + 0.5);
            vec2 cast = abs(floor(ground - floor(mid) - vec2(1.0, 2.0)) + 0.5);
            float crown = here < trees && max(off.x, off.y) < size && off.x + off.y < size * 1.8 ? 1.0 : 0.0;
            float shade = here < trees && max(cast.x, cast.y) < size ? 1.0 : 0.0;
            float top = 1.0 + 0.28 * (1.0 - max(off.x, off.y) / size) + (hash(floor(ground) + 0.5) - 0.5) * 0.25 * fine;
            vec3 with = mix(c * (1.0 - 0.42 * shade), leaves * top, crown);
            c = mix(mix(c, leaves, trees * 0.62), with, seen);
        } else {
            c = mix(c, leaves, trees * 0.62);
        }
        // The steps of the slopes, one block high each.
        float high = away.y + float(CameraBlockPos.y) + CameraOffset.y;
        float rise = fwidth(high);
        float steep = clamp(rise / max(grain, 0.0001), 0.0, 1.5);
        float edge = 1.0 - smoothstep(0.0, 0.45, fract(high));
        c *= 1.0 - edge * 0.45 * clamp(steep * 2.2, 0.0, 1.0) * clamp(1.4 - rise * 2.2, 0.0, 1.0);
        c *= day;
    }
    float haze = clamp((far - FogRenderDistanceStart) / max(FogRenderDistanceEnd - FogRenderDistanceStart, 1.0), 0.0, 1.0);
    haze = 1.0 - pow(1.0 - haze, 1.7);
    fragColor = vec4(mix(c, FogColor.rgb, haze), 1.0);
}
