#version 330
#extension GL_ARB_separate_shader_objects : require

#include <minecraft:fog.glsl>
#include <minecraft:globals.glsl>

// The land that has yet to come, as blocks. The mesh gives its rough shape. Where a block is wide
// enough to be made out, the look goes on from the mesh through blocks and trees until it meets one.

layout(location = 0) in vec3 away;
layout(location = 1) in vec2 wet;
layout(location = 2) in vec4 cover;

layout(location = 0) out vec4 fragColor;

// As far as `OVER` in land.rs.
const float OVER = 2.0;
// Trees stand in rows this wide, each at a place of its own in them.
const float ROW = 6.0;
const float NEVER = 1.0e9;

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

// How far a look goes before it meets a box, and which side of it: 0 and 1 to the sides, 2 on top.
vec2 box(vec3 from, vec3 per, vec3 low, vec3 high) {
    vec3 a = (low - from) * per;
    vec3 b = (high - from) * per;
    vec3 near = min(a, b);
    vec3 past = max(a, b);
    float at = max(near.x, max(near.y, near.z));
    if (at >= min(past.x, min(past.y, past.z)) || at < 0.0) return vec2(NEVER, 2.0);
    return vec2(at, at == near.y ? 2.0 : at == near.x ? 0.0 : 1.0);
}

// The leaves over ground of a colour.
vec3 leaves(vec3 c) {
    if (c.r > c.g * 1.15) {
        // Cherries and autumn woods have the colour of their ground, tall spruces do not.
        return c.b < c.r * 0.6 && c.g > c.r * 0.7 ? vec3(0.21, 0.31, 0.19) : c * vec3(1.22, 1.04, 1.18);
    }
    return min(c.r, c.b) > 0.60 ? vec3(0.24, 0.36, 0.27) : c * vec3(0.60, 0.78, 0.55);
}

// The side of a block under a colour, as far down as it is, with so much soil on the rock.
vec3 flank(vec3 c, float down, float soils) {
    bool snow = c.b >= c.r && c.r > 0.60;
    bool soil = snow || (c.g > c.r * 1.04 && c.b < c.r * 1.2) || (c.r > c.g * 1.15 && c.b < c.r * 0.6);
    if (!soil) return c * 0.94;
    return down < 0.30 ? c : down < soils ? vec3(0.47, 0.36, 0.25) : vec3(0.46);
}

void main() {
    float far = length(away);
    vec3 look = away / max(far, 0.001);
    float day = clamp(dot(FogColor.rgb, vec3(0.30, 0.45, 0.25)) * 1.4, 0.10, 1.0);
    // How many points of the screen a block is wide.
    float wide = 1.0 / max(far * length(dFdx(look)), 1.0e-5);
    vec3 at = away - CameraOffset + vec3(CameraBlockPos.x & 4095, CameraBlockPos.y, CameraBlockPos.z & 4095);
    vec3 c = cover.rgb;
    // The End has a light of its own, which knows no day, and islands that end in the air.
    bool end = wet.y < -0.5;
    if (end) {
        float shore = noise(at.xz / 41.0) * 0.7 + noise(at.xz / 11.0) * 0.3;
        if (cover.a > 0.30 + 1.1 * shore) discard;
        day = max(day, 0.42);
    }

    if (wet.y > 0.5) {
        // Water: waves on their way, and the sky in it where it is looked at from the side.
        float t = GameTime * 24000.0 * 0.05;
        // In squares, as fine as those of the game's own.
        vec2 p = wide > 12.0 ? (floor(at.xz * 16.0) + 0.5) / 16.0 : at.xz;
        float swell = noise(p / 23.0 + vec2(t * 0.11, t * 0.07)) - 0.5;
        float chop = noise(p * vec2(1.3, 0.7) + vec2(t * 0.55, -t * 0.4)) - 0.5;
        float keep = clamp(wide * 0.3, 0.0, 1.0);
        c = mix(mix(c, vec3(0.42, 0.52, 0.46), 0.42), c, sqrt(cover.a));
        c *= 1.0 + swell * 0.12 * clamp(wide, 0.0, 1.0) + chop * 0.22 * keep;
        float side = pow(1.0 - clamp(-look.y, 0.0, 1.0), 4.0);
        c = mix(c * day, FogColor.rgb, side * 0.55);
    } else {
        // The land's own shape between the places the mesh knows of.
        vec3 n = cross(dFdx(away), dFdy(away));
        vec2 rise = abs(n.y) > 1.0e-9 ? clamp(-n.xz / n.y, -4.0, 4.0) : vec2(0.0);
        // A flat world slopes only where it dips under what the game draws, which is not to be seen.
        bool level_ = wet.x < -9250.0;
        if (level_) rise = vec2(0.0);
        // The mesh is lit by its slopes. Close by the blocks have sides for that.
        float sun = clamp((0.80 - dot(rise, vec2(0.46, 0.38)) * 1.7) / sqrt(1.0 + dot(rise, rise) * 2.89), 0.0, 1.0);
        vec3 bare = c / (0.76 + 0.30 * sun);
        // No tree stands on a cliff, and little soil.
        float cliff = smoothstep(0.9, 1.5, length(rise));
        float soils = mix(3.0, 0.2, cliff);
        // Up and down by a block or so, over some twenty.
        float even = level_ ? 0.0 : 2.4;
        vec2 p = at.xz / 21.0;
        float here = noise(p);
        rise += (vec2(noise(p + vec2(0.05, 0.0)), noise(p + vec2(0.0, 0.05))) - here) * (even / 21.0 / 0.05);
        // So high it is, rounded to blocks.
        float land = at.y - OVER + (here - 0.5) * even + 0.5;
        float level = wet.x - 0.4;
        float near = smoothstep(0.35, 0.8, wide);
        // How fast the look comes down on it, and over how much the blocks of a slope stand out.
        float down = look.y - dot(rise, look.xz);
        float room = 0.5 * (abs(rise.x) + abs(rise.y));

        // From afar: tops and sides as they mix, and trees over them.
        float trees = end ? 0.0 : min(cover.a * 1.45, 1.0) * (1.0 - cliff);
        vec3 leaf = leaves(c);
        float flat_ = length(look.xz) / max(-look.y, 0.02);
        float sides = (max(rise.x * look.x, 0.0) + max(rise.y * look.z, 0.0));
        sides = min(sides / (sides + max(-look.y, 0.02)), 0.6);
        float crowns = trees * min(0.69 * (1.0 + 0.45 * flat_), 0.97);
        vec3 slope = mix(c, flank(c, 1.0, soils), 0.6) * 0.74;
        vec3 plain = mix(mix(c, slope, sides), leaf * mix(0.98, 0.74, flat_ / (flat_ + 1.6)), crowns);
        bool steps = near > 0.0 && down < -0.03;
        if (near < 1.0 || !steps) {
            plain *= 1.0 + (noise(at.xz / 97.0) - 0.5) * 0.14 + (noise(at.xz / 9.0) - 0.5) * 0.30 * crowns;
        }

        vec3 close = plain;
        if (steps) {
            vec2 way = vec2(look.x < 0.0 ? -1.0 : 1.0, look.z < 0.0 ? -1.0 : 1.0);
            vec3 per = 1.0 / vec3(abs(look.x) < 1.0e-4 ? 1.0e-4 * way.x : look.x, look.y, abs(look.z) < 1.0e-4 ? 1.0e-4 * way.y : look.z);
            // The ground, from where the highest block could be.
            float start = max((land + room - at.y) / down, 1.0 - far);
            vec3 from = at + look * start;
            vec2 cell = floor(from.xz);
            vec2 next = (way * (cell - from.xz) + max(way, 0.0)) * abs(per.xz);
            float t = 0.0;
            float top = 0.0;
            float side = 2.0;
            bool met = false;
            for (int i = 0; i < 12 && !met; i++) {
                top = floor(land + dot(rise, cell + 0.5 - at.xz));
                met = from.y + look.y * t < top;
                if (met) break;
                float gone = min(next.x, next.y);
                if (from.y + look.y * gone < top) {
                    t = (top - from.y) * per.y;
                    side = 2.0;
                    met = true;
                    break;
                }
                t = gone;
                if (next.x < next.y) {
                    cell.x += way.x;
                    next.x += abs(per.x);
                    side = 0.0;
                } else {
                    cell.y += way.y;
                    next.y += abs(per.z);
                    side = 1.0;
                }
            }
            // One that comes in too flat to be followed so far meets the top of a block.
            if (!met) side = 2.0;
            vec3 hit = from + look * t;
            float reach = start + t;
            bool drowned = top < level;
            close = side > 1.5 ? bare : flank(bare, top - hit.y, soils);
            float bright = 1.0;

            // The trees, from where the highest could be.
            if (trees > 0.01) {
                bool dark = c.b > c.r * 0.9 && c.g > c.r * 1.02 || min(c.r, c.b) > 0.60;
                float begin = max((land + room + 9.0 - at.y) / down, 1.0 - far);
                vec3 o = at + look * begin;
                float row = floor(o.z / ROW);
                float shift = floor(hash(vec2(row, 5.5)) * ROW);
                float col = floor((o.x - shift) / ROW);
                vec2 step_ = ROW * abs(per.xz);
                vec2 edge = vec2((way.x * (col * ROW + shift - o.x) + (way.x > 0.0 ? ROW : 0.0)) * abs(per.x),
                    (way.y * (row * ROW - o.z) + (way.y > 0.0 ? ROW : 0.0)) * abs(per.z));
                float gone = 0.0;
                vec2 best = vec2(reach - begin, 2.0);
                float kind = 0.0;
                float own = 0.0;
                for (int i = 0; i < 9 && gone < best.x; i++) {
                    float r = hash(vec2(col, row) + 0.37);
                    if (r < trees) {
                        r /= trees;
                        vec2 mid = vec2(col * ROW + shift, row * ROW) + 2.0 + floor(fract(vec2(r * 91.7, r * 173.3)) * 2.0);
                        float foot = floor(land + dot(rise, mid + 0.5 - at.xz));
                        if (foot >= level) {
                            float tall = foot + 4.0 + floor(fract(r * 311.1) * 3.0);
                            vec3 low = vec3(mid.x, tall, mid.y);
                            // A wide layer, a narrower one over and under it, and for spruces a tip.
                            vec2 wide_ = box(o, per, low - vec3(2.0, 2.0, 2.0), low + vec3(3.0, 0.0, 3.0));
                            vec2 slim = box(o, per, low - vec3(1.0, 3.0, 1.0), low + vec3(2.0, dark ? 2.0 : 1.0, 2.0));
                            vec2 tip = box(o, per, low, low + vec3(1.0, dark ? 4.0 : 2.0, 1.0));
                            vec2 stem = box(o, per, vec3(mid.x, foot, mid.y), low + vec3(1.0, -2.0, 1.0));
                            vec2 crown = slim.x < wide_.x ? slim : wide_;
                            crown = tip.x < crown.x ? tip : crown;
                            if (crown.x < best.x) {
                                best = crown;
                                kind = 1.0;
                                own = r;
                                // Lighter towards the top.
                                bright = 0.70 + 0.09 * clamp(o.y + look.y * crown.x - tall + 3.0, 0.0, 5.0);
                            }
                            if (stem.x < best.x) {
                                best = stem;
                                kind = 2.0;
                            }
                        }
                        // Under its crown the ground lies in the shade.
                        vec2 off = abs(hit.xz - mid - 0.5);
                        if (max(off.x, off.y) < 2.6 && kind < 0.5) close *= 0.66;
                    }
                    if (edge.x < edge.y) {
                        gone = edge.x;
                        col += way.x;
                        edge.x += step_.x;
                    } else {
                        gone = edge.y;
                        row += way.y;
                        edge.y += step_.y;
                        shift = floor(hash(vec2(row, 5.5)) * ROW);
                        float x = o.x + look.x * gone - shift;
                        col = floor(x / ROW);
                        edge.x = gone + (way.x * (col * ROW - x) + (way.x > 0.0 ? ROW : 0.0)) * abs(per.x);
                    }
                }
                if (kind > 0.5) {
                    hit = o + look * best.x;
                    side = best.y;
                    drowned = false;
                    bool snow = side > 1.5 && min(c.r, c.b) > 0.60;
                    close = kind > 1.5 ? vec3(0.34, 0.26, 0.16) : snow ? bare : leaf * (0.74 + 0.52 * own) * bright;
                }
            }
            if (drowned) discard;
            // Each side with its own light, and the grain of the blocks.
            close *= side > 1.5 ? 1.0 : side > 0.5 ? 0.80 : 0.62;
            vec3 inner = hit - vec3(side < 0.5 ? -way.x : 0.0, side > 1.5 ? 1.0 : 0.0, side > 0.5 && side < 1.5 ? -way.y : 0.0) * 0.01;
            vec3 one = floor(inner);
            bool leafy = hit != from + look * t;
            float rough = leafy ? 0.62 : 0.14;
            // Bits of a block, down to those the game's own pictures have.
            float parts = wide > 28.0 ? 16.0 : wide > 14.0 ? 8.0 : wide > 7.0 ? 4.0 : wide > 3.5 ? 2.0 : 1.0;
            vec3 bit_ = floor(inner * parts);
            close *= 1.0 + (hash(bit_.xz + bit_.y * 7.7 + parts) - 0.5) * rough * clamp(wide - 0.3, 0.0, 1.0);
            close *= 1.0 + (hash(one.xz + one.y * 3.3) - 0.5) * rough * 0.5;
        } else if (floor(land) < level) {
            discard;
        }
        c = mix(plain, close, near) * day;
    }
    float haze = clamp((far - FogRenderDistanceStart) / max(FogRenderDistanceEnd - FogRenderDistanceStart, 1.0), 0.0, 1.0);
    haze = 1.0 - pow(1.0 - haze, 1.7);
    fragColor = vec4(mix(c, FogColor.rgb, haze), 1.0);
}
