# Shader backgrounds

The shaders of the showcase: they repaint the backgrounds of the player list, the scoreboard and the chat lines for players on Minecraft 26.4 and 26.3. They are not part of the plugin. [A GUI of your own with a shader](../../docs/guides/shader-gui.md) explains how to put them into a resource pack, what can go wrong and how to change the look.

| File | What it is |
| --- | --- |
| `gui.vsh` | the vertex shader, needed by both styles |
| `gui.fsh` | the lava style |
| `gui-transparent.fsh` | the transparent style; goes into the pack as `gui.fsh` |

They replace `core/gui` of the game. The pack holds them twice, in a folder for 26.4 and one for 26.3; the guide shows how.
