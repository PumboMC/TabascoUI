# A GUI of your own with a shader

> [!WARNING]
> Advanced, and for players on Minecraft 26.3 only. The pack on this page replaces a shader of the game. That shader is not a stable part of the game: a new version can change it, and then the pack has to be written again. A shader with a mistake can make the game refuse the whole pack, images included. Try it on a test server first, and keep the plain pack of `/pt pack` at hand.

The dark boxes behind the player list, the scoreboard and the chat lines are drawn by the game. No plugin can change them. A resource pack can: the game paints every plain rectangle of its GUI with one small program, the shader `core/gui`, and a pack may bring its own.

PumboTabasco does not build this pack. You build it by hand, from the images of `/pt pack` and two shader files. The texts stay as they are: the shader only changes what is behind them, and the game still decides how big each box is, so a panel grows with the number of players by itself.

[`examples/shader-gui/`](../../examples/shader-gui/) holds the shaders of the showcase, in two styles:

| File | Style |
| --- | --- |
| `gui.vsh` | needed by both styles |
| `gui.fsh` | lava: a dark panel with sparks, rails of running lava at its sides, flames and a plate with a word above the player list, a glowing title bar on the scoreboard, chat lines with a strip of lava |
| `gui-transparent.fsh` | transparent: no background behind the player list and the scoreboard; chat lines stay the game's own |

The lava style ran in the game on 26.3 (macOS, OpenGL). The transparent style is the same file with the backgrounds taken out, and compiles on the same driver. Other graphics drivers are stricter or looser about shaders: test with the players you have.

## Build the pack

You need the images first: follow [Rank badges](rank-badges.md#2-build-the-pack-and-host-it) up to `/pt pack`. Next to `pack/pumbotabasco.zip` it writes the same files loose, into `pack/files/`.

1. Make a folder for your pack, outside the data folder of the plugin, and copy the content of `pack/files/` into it:

   ```
   my-pack/
     pack.mcmeta
     assets/pumbotabasco/font/img.json
     assets/pumbotabasco/textures/img/…
   ```

2. Add a folder for 26.3 and put the two shaders into it. For the transparent style, copy `gui-transparent.fsh` and name the copy `gui.fsh`.

   ```
   my-pack/
     shader_26_3/assets/minecraft/shaders/core/gui.vsh
     shader_26_3/assets/minecraft/shaders/core/gui.fsh
   ```

3. Tell the game that this folder is for 26.3 only. Open `pack.mcmeta` and add `overlays`:

   ```json
   {
     "pack": { "description": "My server", "min_format": 88, "max_format": [97, 1] },
     "overlays": {
       "entries": [
         { "directory": "shader_26_3", "min_format": [97, 1], "max_format": [97, 1] }
       ]
     }
   }
   ```

   The resource format of 26.3 is 97.1. A game of another version skips the folder and keeps its own backgrounds, with your images still working. Do not put the shaders into `assets/` of the pack itself: every version would load them.

4. Zip the content of `my-pack`, so that `pack.mcmeta` is at the top of the archive, not inside a folder:

   ```sh
   cd my-pack && zip -r ../my-pack.zip .
   ```

5. Take the SHA-1 of the archive:

   ```sh
   shasum my-pack.zip                      # macOS, Linux (or sha1sum)
   certutil -hashfile my-pack.zip SHA1     # Windows
   ```

6. Put `my-pack.zip` at your address and set the keys in `pumpkin.toml`, then restart the server:

   ```toml
   [resource_pack.java]
   enabled = true
   url = "https://example.com/my-pack.zip"
   sha1 = "…"
   ```

`resource-pack.url` in `config.toml` of PumboTabasco must not be empty, or images are off. Put the same address there.

After every change in `images/`: run `/pt pack`, copy `assets/pumbotabasco/` from `pack/files/` into `my-pack` again (keep your own `pack.mcmeta`), then repeat steps 4 to 6.

## Take it out again

Remove `shader_26_3` and the `overlays` part of `pack.mcmeta`, zip, set the new `sha1`, restart. Do that at once when players report empty boxes in place of images, or a message about resources that failed to load, right after they join: the shader did not compile on their machine.

## How the shader finds its rectangles

The game uses the same shader for every plain rectangle: menus, the chat box, the debug screen, the inventory. The shader has to pick out the few it wants and leave the rest exactly as the game draws it. It knows a rectangle by its color and its place:

| Rectangle | Color | Place |
| --- | --- | --- |
| Player list: header, list, footer | black, half transparent | in the middle of the screen; the first one starts 9 pixels from the top |
| A row of the player list | white, nearly transparent | |
| Scoreboard title and lines | black, two strengths | the right edge is one pixel from the right edge of the screen |
| A chat line | black, fading | starts at the left edge and is 9 pixels tall |

`gui.vsh` runs once for each corner. It moves the corners of the chosen rectangles outward, to make room for the rails and the flames, and hands the place and size of the original rectangle to `gui.fsh`. `gui.fsh` runs once for each pixel and decides its color. Everything is counted in pixels of the GUI, so the drawing has the same pixel size as the game's font.

What follows from this:

- The player list can grow to the sides and upward, the scoreboard to the left. Nothing can grow downward.
- The game option "Text Background: Everywhere" changes these colors. With it the scoreboard and the rows of the list keep the game's look.
- Chat with another scale or line spacing keeps the game's look.
- The glow of a rail or a flame can cover something the game draws right beside the box.
- The motion uses the game's clock, which starts again every 20 minutes: once in that time the motion jumps.

## Change the look

The end of `gui.fsh`, the function `main`, says which rectangle gets which drawing. The functions above it do the drawing:

| Function | What it draws |
| --- | --- |
| `body` | the panel: its dark color, the glow at the top, the sparks, the bright last row. Its last argument is how solid the panel is, from 0 to 1 |
| `rail` and `lava` | the rails beside a panel and the lava in them |
| `crown`, `fire`, `letter` | the flames above the player list and the plate; `GLYPH` and `WORD` hold the letters of the plate, in a font of 6 by 7 pixels |
| `title` | the title bar of the scoreboard |

Small changes to start with:

- **Another color.** Change the numbers in `DARK`, `GLOW`, `lava` and `body`. A color is three numbers from 0 to 1: red, green, blue.
- **A plain panel.** In `main`, replace a call of `body(…)` with one color, for example `vec4(0.05, 0.07, 0.12, 0.85)`: dark blue, 85 percent solid.
- **No background.** Write `discard;` in place of the color. `gui-transparent.fsh` does that for the player list and the scoreboard.
- **No rails and no flames.** In `gui.vsh`, set `RAIL` and `CROWN` to `0.0`: the boxes keep the size the game gives them.

The first lines of both files, the blocks named `DynamicTransforms`, `Projection` and `Globals`, are the link to the game and have to stay as they are for 26.3.

A shader is a program in GLSL. To go further than colors you need to know the language; the comments in the two files say what each part does.
