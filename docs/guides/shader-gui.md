# A GUI with a shader

> [!WARNING]
> Advanced. The pack replaces a shader of the game, and a new version of the game can break it. A shader with a mistake can make the game refuse the whole pack, images included.

The dark boxes behind the player list, the scoreboard and chat are drawn by the game. A resource pack can repaint them with its own `core/gui` shader. TabascoUI does not build this pack: you build it by hand.

The shaders of the showcase are in [`examples/shader-gui/`](../../examples/shader-gui/). They work on Minecraft 26.4, and on 26.3 for a player who joins through a version translator. Each version takes them from a folder of its own; other versions keep the boxes of the game.

| File | Style |
| --- | --- |
| `gui.vsh` | needed by both styles |
| `gui.fsh` | lava: dark panels, rails of lava, flames above the player list |
| `gui-transparent.fsh` | no background behind the player list and the scoreboard |

## Build the pack

You need the images first: follow [Rank badges](rank-badges.md#2-build-the-pack) up to `/ui pack`.

1. Copy the content of `pack/files/` into a new folder, `my-pack`.
2. Add the two shaders to a folder for each version, the same files in both. For the transparent style, save `gui-transparent.fsh` as `gui.fsh`.

   ```
   my-pack/
     pack.mcmeta
     assets/tabasco/…
     shader_26_4/assets/minecraft/shaders/core/gui.vsh
     shader_26_4/assets/minecraft/shaders/core/gui.fsh
     shader_26_3/assets/minecraft/shaders/core/gui.vsh
     shader_26_3/assets/minecraft/shaders/core/gui.fsh
   ```

3. Add `overlays` to `pack.mcmeta`. A client loads the folder whose format is its own: 104.0 for 26.4, 97.1 for 26.3.

   ```json
   {
     "pack": { "description": "My server", "min_format": 88, "max_format": [104, 0] },
     "overlays": {
       "entries": [
         { "directory": "shader_26_3", "min_format": [97, 1], "max_format": [97, 1] },
         { "directory": "shader_26_4", "min_format": [104, 0], "max_format": [104, 0] }
       ]
     }
   }
   ```

4. Zip the content of `my-pack`, with `pack.mcmeta` at the top of the archive:

   ```sh
   cd my-pack && zip -r ../my-pack.zip .
   ```

5. Take the SHA-1: `shasum my-pack.zip` (on Windows `certutil -hashfile my-pack.zip SHA1`).
6. Upload `my-pack.zip`, set the keys in `pumpkin.toml` and restart the server:

   ```toml
   [resource_pack.java]
   enabled = true
   url = "https://example.com/my-pack.zip"
   sha1 = "…"
   ```

- Put the same address into `resource-pack.url` in `config.toml`, or images are off.
- After a change in `images/`: run `/ui pack`, copy `assets/tabasco/` from `pack/files/` again and repeat steps 4 to 6.

## Take it out

Remove both `shader_26_*` folders and the `overlays` part, zip, set the new `sha1`, restart. Do it at once when players report empty boxes in place of images: the shader did not compile on their machine.

## Limits

- The player list can grow to the sides and upward, the scoreboard to the left. Nothing grows downward.
- With the game option "Text Background: Everywhere" the scoreboard and the list keep the look of the game.
- Chat with another scale or line spacing keeps the look of the game.
- The motion jumps once every 20 minutes, when the clock of the game starts again.

## Change the look

The function `main` at the end of `gui.fsh` says which box gets which drawing.

| Change | How |
| --- | --- |
| Another color | change the numbers in `DARK`, `GLOW`, `lava` and `body` (red, green, blue from 0 to 1) |
| A plain panel | in `main`, replace a call of `body(…)` with a color: `vec4(0.05, 0.07, 0.12, 0.85)` |
| No background | write `discard;` in place of the color |
| No rails and no flames | in `gui.vsh`, set `RAIL` and `CROWN` to `0.0` |

Copy a changed file into both folders. Leave the first blocks of both files (`DynamicTransforms`, `Projection`, `Globals`) as they are. The comments in the files explain the rest.
