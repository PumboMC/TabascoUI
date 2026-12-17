#version 330
#extension GL_ARB_separate_shader_objects : require

// Pumbo showcase, Minecraft 26.3 and 26.4: core/gui draws every plain fill of the
// GUI. This pair repaints the backgrounds of the player list, the sidebar and
// the chat lines (gui.fsh) and leaves every other fill as in vanilla.
//
// A rectangle is recognized by its color and where it sits. The vertex shader
// sees one corner at a time and gl_VertexID is no help: the GUI shares one
// vertex buffer between formats, so the first vertex of a quad is not always a
// multiple of four. What a corner does know:
//   player list (black, alpha 0x80): centered, so left or right of the middle;
//     the first rectangle starts at y = 9;
//   sidebar (black, alpha 0x66 title, 0x4C lines): the right edge is one pixel
//     from the right edge of the screen;
//   chat line: the left edge is x = 0.
// So the list grows sideways and above its top, the sidebar to the left, and
// nothing can grow downwards. The fragment shader gets the original rectangle:
// x from the corner weights in edgeX, y from the flat corner plus the mean of
// y and of y squared (two unknown values and their weight).

layout(std140) uniform DynamicTransforms {
    mat4 ModelViewMat;
    mat4 TextureMat;
    vec4 ColorModulator;
    vec3 ModelOffset;
};
layout(std140) uniform Projection {
    mat4 ProjMat;
};

layout(location = 0) in vec3 Position;
layout(location = 1) in vec4 Color;

layout(location = 0) out vec4 vertexColor;
layout(location = 1) out vec2 pos;          // where the fragment is, GUI pixels
layout(location = 2) out vec4 edgeX;        // (x, 1) of the left corners, (x, 1) of the right ones
layout(location = 3) out vec2 momY;         // y and y squared of the original corners
layout(location = 4) flat out float flatY;  // y of one original corner

const float RAIL = 8.0;     // as in gui.fsh
const float CROWN = 9.0;

void main() {
    vec2 gui = ceil(vec2(2.0 / ProjMat[0][0], abs(2.0 / ProjMat[1][1])) - 0.01);
    float middle = floor(gui.x * 0.5);
    bool black = Color.r + Color.g + Color.b < 0.004;
    int alpha = int(Color.a * 255.0 + 0.5);

    vec2 p = Position.xy;
    bool left = p.x < 0.5;
    if (black && alpha == 128) {
        left = p.x < middle;
        p.x += left ? -RAIL : RAIL;
        if (abs(p.y - 9.0) < 0.01) {
            p.y -= CROWN;
        }
    } else if (black && (alpha == 102 || alpha == 76)) {
        left = p.x < gui.x - 1.5;
        // The dimmer of the advancements screen has the alpha of the sidebar
        // lines and ends 117 pixels from the middle: leave its corners alone.
        if (left && abs(abs(p.x - middle) - 117.0) > 0.6) {
            p.x -= RAIL;
        }
    }

    gl_Position = ProjMat * ModelViewMat * vec4(p, Position.z, 1.0);
    vertexColor = Color;
    pos = p;
    edgeX = vec4(vec2(Position.x, 1.0) * float(left), vec2(Position.x, 1.0) * float(!left));
    float y = Position.y - gui.y * 0.5;     // small numbers keep y * y exact
    momY = vec2(y, y * y);
    flatY = y;
}
