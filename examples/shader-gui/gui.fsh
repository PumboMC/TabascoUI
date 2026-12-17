#version 330
#extension GL_ARB_separate_shader_objects : require

// Pumbo showcase, Minecraft 26.3 and 26.4; gui.vsh explains the inputs.
// Player list: a dark panel with rising sparks, lava rails down both sides and,
// above its top, a row of flames around a TABASCO plate. Sidebar: the same
// panel with one rail and a hot title bar. Chat lines: dark, fading to the
// right, with a lava strip on the left. Everything is drawn in GUI pixels.

layout(std140) uniform DynamicTransforms {
    mat4 ModelViewMat;
    mat4 TextureMat;
    vec4 ColorModulator;
    vec3 ModelOffset;
};
layout(std140) uniform Projection {
    mat4 ProjMat;
};
layout(std140) uniform Globals {
    ivec3 CameraBlockPos;
    float GlintAlpha;
    vec3 CameraOffset;
    float GameTime;
    vec2 ScreenSize;
    int MenuBlurRadius;
    int UseRgss;
};

layout(location = 0) in vec4 vertexColor;
layout(location = 1) in vec2 pos;
layout(location = 2) in vec4 edgeX;
layout(location = 3) in vec2 momY;
layout(location = 4) flat in float flatY;

layout(location = 0) out vec4 fragColor;

const float CROWN = 9.0;    // as in gui.vsh
const vec3 DARK = vec3(0.08, 0.025, 0.02);
const vec3 GLOW = vec3(1.0, 0.5, 0.1);

// TABASCO in a 6x7 pixel font: one int per row, bit 5 is the left column.
const int GLYPH[42] = int[42](
    63, 12, 12, 12, 12, 12, 12,     // T
    30, 51, 51, 63, 51, 51, 51,     // A
    62, 51, 51, 62, 51, 51, 62,     // B
    31, 48, 48, 30, 3, 3, 62,       // S
    30, 51, 48, 48, 48, 51, 30,     // C
    30, 51, 51, 51, 51, 51, 30);    // O
const int WORD[7] = int[7](0, 1, 2, 1, 3, 4, 5);

float T;    // seconds; GameTime wraps every 20 minutes

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}

bool letter(ivec2 p) {
    if (p.x < 0 || p.x >= 48 || p.y < 0 || p.y >= 7) {
        return false;
    }
    int cell = p.x / 7, column = p.x - cell * 7;
    return column < 6 && ((GLYPH[WORD[cell] * 7 + p.y] >> (5 - column)) & 1) == 1;
}

// Lava running down.
vec3 lava(vec2 q) {
    float n = noise(vec2(q.x * 0.55, q.y * 0.22 - T * 1.6)) * 0.65
            + noise(vec2(q.x * 1.3 + 9.0, q.y * 0.6 - T * 2.6)) * 0.35
            + 0.12 * sin(q.y * 0.21 - T * 3.0);
    return n < 0.36 ? vec3(0.72, 0.13, 0.03) : n < 0.52 ? vec3(0.93, 0.33, 0.05)
         : n < 0.68 ? vec3(1.0, 0.56, 0.1) : vec3(1.0, 0.86, 0.36);
}

// Flames; `height` is the row above their base, `edge` the cells to their end.
vec4 fire(vec2 q, float height, float edge) {
    float n = noise(vec2(q.x * 0.33, q.y * 0.3 + T * 2.2)) * 0.6
            + noise(vec2(q.x * 0.71 + 5.0, q.y * 0.55 + T * 3.4)) * 0.4;
    float i = n * 1.3 + 0.2 - height * 0.1 - max(0.0, 2.0 - edge) * 0.2;
    return i > 0.8 ? vec4(1.0, 0.93, 0.55, 1.0) : i > 0.62 ? vec4(1.0, 0.66, 0.14, 1.0)
         : i > 0.46 ? vec4(0.95, 0.36, 0.05, 1.0) : i > 0.33 ? vec4(0.72, 0.14, 0.03, 0.9)
         : i > 0.24 ? vec4(0.4, 0.06, 0.02, 0.55) : vec4(0.0);
}

// The nine rows above the player list: the plate in the middle, flames beside it.
vec4 crown(vec2 q, float x0, float x1, float y0) {
    float row = q.y - (y0 - CROWN);
    float px = q.x - ((x0 + x1) * 0.5 - 30.0);
    float side = min(px, 59.0 - px);
    if (x1 - x0 >= 72.0 && side >= 0.0 && side >= 2.0 - row) {
        ivec2 p = ivec2(px - 6.0, row - 1.0);
        vec3 c = row == 0.0 || side == 0.0 || side + row == 2.0 ? vec3(0.4, 0.1, 0.04) : DARK;
        if (letter(p)) {
            float sweep = fract(T * 0.3) * 110.0 - 30.0;
            c = abs(px - row * 0.5 - sweep) < 2.5 ? vec3(1.0)
              : mix(vec3(1.0, 0.95, 0.72), vec3(1.0, 0.58, 0.1), float(p.y) / 6.0);
        } else if (letter(p + ivec2(1, 0)) || letter(p - ivec2(1, 0)) || letter(p + ivec2(0, 1)) || letter(p - ivec2(0, 1))) {
            c = vec3(0.55, 0.12, 0.03) * (0.8 + 0.2 * sin(T * 2.0));
        } else if (abs(side - 3.0) + abs(row - 4.0) < 1.5) {
            c = vec3(1.0, 0.48, 0.1);
        }
        return vec4(c, 1.0);
    }
    float edge = min(q.x - (x0 - 5.0), x1 + 4.0 - q.x);
    return edge < 0.0 ? vec4(0.0) : fire(q, CROWN - 1.0 - row, edge);
}

// A rail beside a panel; `d` counts cells outwards, `cap` closes a section.
vec4 rail(vec2 q, float d, bool cap) {
    if (d > 4.5) {
        float a = d < 5.5 ? 0.4 : d < 6.5 ? 0.22 : 0.09;
        return vec4(1.0, 0.42, 0.08, a * (0.8 + 0.2 * sin(T * 1.7 - q.y * 0.12)));
    }
    return vec4(d < 0.5 || d > 3.5 || cap ? DARK : lava(q), 1.0);
}

// The panel: heat from `top`, sparks going up, a glowing line on the last row.
vec4 body(vec2 q, float x0, float x1, float y1, float top, float alpha) {
    vec3 c = mix(vec3(0.085, 0.035, 0.03), vec3(0.05, 0.025, 0.03), noise(q * vec2(0.08, 0.05) + vec2(0.0, T * 0.05)));
    c += vec3(0.42, 0.09, 0.02) * exp((top - q.y) / 9.0) * (0.75 + 0.25 * sin(T * 2.3 + q.x * 0.35));

    float column = floor(q.x / 6.0), seed = hash(vec2(column, 7.0));
    float speed = 5.0 + 9.0 * hash(vec2(column, 13.0));
    float period = 47.0 + floor(hash(vec2(column, 3.0)) * 40.0);
    float tail = mod(q.y + floor(T * speed) + floor(seed * 131.0), period);
    if (q.x == column * 6.0 + floor(seed * 6.0) && tail < 3.0) {
        c += vec3(1.0, 0.55, 0.12) * (1.0 - tail / 3.0) * 0.8;
    }

    if (q.y == y1 - 1.0) {
        float g = sqrt(max(0.0, 1.0 - abs(q.x + 0.5 - (x0 + x1) * 0.5) / ((x1 - x0) * 0.5)));
        c = mix(c, GLOW, 0.9 * g);
        alpha = mix(alpha, 1.0, g);
    }
    return vec4(c, alpha);
}

vec4 title(vec2 q, float y0, float y1) {
    vec3 c = mix(vec3(0.78, 0.16, 0.05), vec3(0.36, 0.05, 0.03), (q.y - y0) / (y1 - y0 - 1.0));
    c += vec3(0.25, 0.12, 0.02) * (noise(vec2(q.x * 0.25 - T * 1.2, q.y * 0.6 + T * 0.4)) - 0.4);
    return vec4(q.y == y0 ? vec3(1.0, 0.62, 0.2) : q.y == y1 - 1.0 ? DARK : c, 0.94);
}

void main() {
    vec4 color = vertexColor;
    if (color.a == 0.0) {
        discard;
    }
    T = GameTime * 1200.0;
    vec2 gui = ceil(vec2(2.0 / ProjMat[0][0], abs(2.0 / ProjMat[1][1])) - 0.01);
    vec2 q = floor(pos);
    bool black = color.r + color.g + color.b < 0.004;
    int alpha = int(color.a * 255.0 + 0.5);

    // The original rectangle. `spans` is false when all four corners fell on
    // one side of the test in gui.vsh; then x0 and x1 mean nothing.
    bool spans = edgeX.y > 1e-5 && edgeX.w > 1e-5;
    float x0 = floor(edgeX.x / max(edgeX.y, 1e-5) + 0.5);
    float x1 = floor(edgeX.z / max(edgeX.w, 1e-5) + 0.5);
    float dy = momY.x - flatY;
    float other = (momY.y - flatY * flatY) / (abs(dy) < 1e-5 ? 1e-5 : dy) - flatY;
    float y0 = floor(min(flatY, other) + gui.y * 0.5 + 0.5);
    float y1 = floor(max(flatY, other) + gui.y * 0.5 + 0.5);
    bool inside = q.x >= x0 && q.x < x1 && q.y >= y0 && q.y < y1;

    if (black && alpha == 128 && spans) {
        // The chat input has this color too and is centered, but starts at x = 2.
        if (abs(x0 + x1 - 2.0 * floor(gui.x * 0.5)) < 0.5 && x0 > 2.5) {
            color = q.y < y0 ? crown(q, x0, x1, y0)
                  : q.x < x0 ? rail(q, x0 - 1.0 - q.x, q.y == y1 - 1.0)
                  : q.x >= x1 ? rail(q, q.x - x1, q.y == y1 - 1.0)
                  : body(q, x0, x1, y1, 9.0, 0.88);
        } else if (!inside) {
            discard;
        }
    } else if (black && (alpha == 102 || alpha == 76) && spans) {
        if (abs(x1 - (gui.x - 1.0)) > 0.5) {
            if (!inside) {
                discard;
            }
        } else if (q.x < x0) {
            color = rail(q, x0 - 1.0 - q.x, alpha == 102 ? q.y == y0 : q.y == y1 - 1.0);
        } else {
            color = alpha == 102 ? title(q, y0, y1) : body(q, x0, x1, y1, y0, 0.8);
        }
    } else if (all(greaterThan(color.rgb, vec3(0.996))) && alpha == 32) {
        color = vec4(1.0, 0.5, 0.2, q.y == y0 ? 0.2 : 0.1);     // a row of the player list
    } else if (black && alpha < 255 && spans && x0 < 0.5 && abs(y1 - y0 - 9.0) < 0.01) {
        // A chat line; its alpha carries the fade.
        float u = (pos.x - x0) / (x1 - x0);
        color = q.x < 2.0 ? vec4(lava(q), min(1.0, color.a * 2.0))
              : vec4(mix(vec3(0.1, 0.035, 0.03), vec3(0.03, 0.02, 0.03), u),
                     min(1.0, color.a * 1.7) * (1.0 - 0.9 * smoothstep(0.45, 1.0, u)));
    }

    if (color.a == 0.0) {
        discard;
    }
    fragColor = color * ColorModulator;
}
