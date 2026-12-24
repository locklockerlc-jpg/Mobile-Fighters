#version 330
#extension GL_ARB_separate_shader_objects : require

#include <minecraft:fog.glsl>
#include <minecraft:globals.glsl>

// Soft lights, flames, smoke and vapour. Which of them, and a number that makes each its own, are
// in the whole eights of the texture coordinates; what is left of those is the place on it. Light
// is added to the picture, and what covers it takes its place.

layout(location = 0) in vec3 away;
layout(location = 1) in vec2 shape;
layout(location = 2) in vec4 tint;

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

float lumps(vec2 p) {
    return noise(p) * 0.55 + noise(p * 2.3 + 5.2) * 0.30 + noise(p * 5.1 + 1.7) * 0.15;
}

void main() {
    float kind = floor(shape.x / 8.0 + 0.5);
    float seed = floor(shape.y / 8.0 + 0.5);
    vec2 p = shape - vec2(kind, seed) * 8.0;
    float r = length(p);
    float t = GameTime * 24000.0;
    float day = clamp(dot(FogColor.rgb, vec3(0.30, 0.45, 0.25)) * 1.4, 0.13, 1.0);
    vec3 light = vec3(0.0);
    vec3 body = tint.rgb * day;
    float cover = 0.0;

    if (kind < 0.5) {
        // A glow.
        float a = max(1.0 - r, 0.0);
        light = tint.rgb * tint.a * a * a * (0.45 + 1.1 * a * a * a);
    } else if (kind < 1.5) {
        // A flame from the side: how much burner is in the red, how strong in the alpha.
        float y = clamp(p.y, 0.0, 1.0);
        float burner = tint.r;
        float wide = mix(0.46, 0.80, smoothstep(0.0, 0.25, y)) * pow(1.0 - y, 0.5) + 0.02;
        float x = p.x / wide;
        float n = noise(vec2(p.x * 2.4 + seed * 7.3, y * 6.0 - t * 1.7));
        float fine = noise(vec2(p.x * 7.0 + seed * 3.1, y * 17.0 - t * 3.9));
        float side = exp(-x * x * 2.3) * pow(1.0 - y, 0.85) * (0.52 + 0.55 * n + 0.28 * fine);
        float core = exp(-x * x * 9.0) * pow(1.0 - y, 2.4);
        float d = fract(y * 6.5 + 0.12) - 0.5;
        float cells = exp(-d * d * 46.0) * exp(-x * x * 13.0) * smoothstep(0.03, 0.12, y) * pow(1.0 - y, 1.3) * burner;
        vec3 c = mix(vec3(1.0, 0.60, 0.18), vec3(0.95, 0.20, 0.05), smoothstep(0.10, 0.80, y + 0.35 * (0.6 - n)));
        c = mix(vec3(0.95, 0.42, 0.16), c, 0.3 + 0.7 * burner);
        float root = smoothstep(0.20, 0.0, y) * exp(-x * x * 2.0);
        light = c * side * (0.7 + 0.6 * burner) + vec3(1.0, 0.90, 0.74) * (core * (0.5 + 0.9 * burner) + cells * 1.1);
        light += vec3(0.40, 0.52, 1.0) * root * (0.25 + 0.5 * burner);
        light *= tint.a;
        cover = clamp(side * 0.75 + core + cells * 0.6, 0.0, 0.92) * tint.a;
    } else if (kind < 2.5) {
        // A ring that runs outwards.
        float around = noise(normalize(p + 1.0e-5) * 3.0 + seed);
        float band = exp(-pow((r - 0.88) / 0.055, 2.0)) + 0.35 * exp(-pow((r - 0.70) / 0.16, 2.0));
        cover = clamp(band * tint.a * (0.55 + 0.7 * around), 0.0, 1.0) * step(r, 1.0);
    } else if (kind < 3.5) {
        // A streak.
        float x = 1.0 - p.x * p.x;
        float a = x * x * sin(clamp(p.y, 0.0, 1.0) * 3.14159);
        cover = a * tint.a * 0.75;
        light = tint.rgb * a * tint.a * 0.30 * day;
    } else if (kind < 4.5) {
        // A spark: a point with rays.
        float a = max(1.0 - r, 0.0);
        float rays = max(1.0 - abs(p.x) * 18.0, 0.0) * max(1.0 - abs(p.y), 0.0) + max(1.0 - abs(p.y) * 18.0, 0.0) * max(1.0 - abs(p.x), 0.0);
        light = tint.rgb * tint.a * (a * a * a * 1.6 + rays * rays * a * 0.8);
    } else if (kind < 5.5) {
        // A flame cut across: how far along it is in the red, how much burner in the green.
        float y = tint.r;
        float n = noise(p * 2.2 + vec2(seed * 3.7, y * 5.0 - t * 1.3));
        float a = exp(-r * r * 3.4) * smoothstep(1.0, 0.72, r) * (0.60 + 0.65 * n);
        vec3 c = mix(vec3(1.0, 0.86, 0.62), vec3(1.0, 0.52, 0.13), smoothstep(0.0, 0.35, y));
        c = mix(c, vec3(0.92, 0.18, 0.04), smoothstep(0.35, 1.0, y));
        light = c * a * tint.a;
        cover = clamp(a * 0.62 * tint.a, 0.0, 0.9);
    } else if (kind < 6.5) {
        // A puff of smoke or cloud, lighter on top.
        float n = lumps(p * 1.6 + seed * 13.7);
        float d = 1.0 - r;
        cover = smoothstep(0.03, 0.60, d + (n - 0.5) * 0.95 * smoothstep(0.0, 0.25, d)) * tint.a;
        body *= 0.76 + 0.30 * clamp(p.y * 0.7 + (n - 0.5) * 1.6, -1.0, 1.0) + 0.06;
    } else if (kind < 7.5) {
        // A ribbon of vapour.
        float x = 1.0 - p.x * p.x;
        float n = noise(vec2(p.x * 1.6 + seed, p.y * 2.0));
        cover = x * x * (0.62 + 0.6 * n) * tint.a;
        body = mix(body, vec3(day), 0.15);
    } else if (kind < 8.5) {
        // The skin of a cone of vapour: round in x, along in y.
        float angle = p.x * 1.0472;
        vec2 on = vec2(cos(angle), sin(angle)) * 2.6;
        float n = noise(on + vec2(p.y * 2.2 - t * 0.9, t * 0.35)) * 0.6 + noise(on * 3.1 - t * 1.1) * 0.4;
        cover = sin(clamp(p.y, 0.0, 1.0) * 3.14159) * smoothstep(0.18, 0.80, n + 0.12) * tint.a;
    } else if (kind < 9.5) {
        // Shade.
        body = vec3(0.0);
        cover = smoothstep(1.0, 0.25, max(abs(p.x), abs(p.y)) * 0.55 + r * 0.45) * tint.a;
    } else if (kind < 10.5) {
        // Fire that turns to smoke: opacity in the red, how light the smoke is in the green, and
        // how hot it still is in the alpha.
        float n = lumps(p * 1.45 + vec2(seed * 5.3, seed * 2.9 - t * 0.035));
        float d = 1.0 - r;
        float a = smoothstep(0.02, 0.50, d + (n - 0.5) * 1.05 * smoothstep(0.0, 0.25, d));
        float heat = tint.a * (0.45 + 1.15 * n) * (0.55 + 0.6 * smoothstep(0.0, 0.8, d));
        float shade = 0.75 + 0.30 * clamp(p.y * 0.8 + (n - 0.5) * 1.7, -1.0, 1.0);
        vec3 smoke = vec3(tint.g, tint.g * 0.96, tint.g * 0.92) * shade * day;
        vec3 c = mix(smoke, vec3(0.80, 0.15, 0.03), smoothstep(0.10, 0.34, heat));
        c = mix(c, vec3(1.0, 0.50, 0.09), smoothstep(0.30, 0.56, heat));
        c = mix(c, vec3(1.0, 0.90, 0.62), smoothstep(0.54, 0.92, heat));
        cover = a * tint.r;
        body = c;
        light = c * a * smoothstep(0.25, 0.9, heat) * 0.55 * tint.r;
    } else {
        // A heap of cloud: soft at its edges, bright above and blue-grey below.
        float n = lumps(p * 1.25 + seed * 11.3);
        float fine = noise(p * 5.3 + seed * 3.1);
        float d = 1.0 - r;
        float in_ = smoothstep(0.0, 0.35, d);
        float a = smoothstep(0.04, 0.95, d * 1.12 + ((n - 0.5) * 0.95 + (fine - 0.5) * 0.20) * in_);
        cover = a * tint.a;
        body *= mix(vec3(0.78, 0.85, 0.95), vec3(1.05), clamp(0.5 + p.y * 0.45 + (n - 0.5) * 1.1, 0.0, 1.0));
    }

    float far = length(away);
    float haze = clamp((far - FogRenderDistanceStart) / max(FogRenderDistanceEnd - FogRenderDistanceStart, 1.0), 0.0, 1.0);
    fragColor = vec4(mix(body, FogColor.rgb, haze) * cover + light * (1.0 - haze), cover);
    if (max(max(fragColor.r, fragColor.g), max(fragColor.b, cover)) < 0.004) {
        discard;
    }
}
