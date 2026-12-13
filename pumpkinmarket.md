Chat, the player list, name tags, the scoreboard and the action bar for Pumpkin servers. Each of these texts takes animations, gradients, conditions and images of your own.

## Features

- **Chat** (on by default; turn it off if another plugin formats chat): formats by rank or condition, in parts with a hover and a click of their own, highlighted mentions, and permissions for colors, styles and links.
- **Player list**: a header and a footer, names with the rank prefix, the order by the weight of the rank, ping bars that follow the real ping.
- **Name tags**: prefix, suffix and the color of the nick above heads, next to the teams of other plugins.
- **Scoreboard**: a title over up to 15 lines for each player; a player can hide it with `/ui toggle scoreboard`.
- **Action bar** (off until you turn it on): a line above the hotbar that never fades, for a HUD that a core shader of your resource pack can move anywhere on the screen.
- **Works with the other Pumbo plugins**: ranks, prefixes and the weight of the rank come straight from [Permissions - Stable](https://market.pumpkinmc.org/plugin/ysdl0Vwz-permissions-stable), with the badge images, colors and gradients of the rank texts, and the placeholders of other plugins through [PumpkinPIE](https://market.pumpkinmc.org/plugin/TV3Ord4H-pumpkinpie-placeholders-for-all).
- **Animations, conditions and gradients** in any text: gradients that flow or sweep by themselves, animations that rest between runs, conditions with AND, OR and more outcomes. Own placeholders for the ping, the world, the health, the player limit, TPS, uptime and the time online.
- **Images** in any text: PNG files of your own, through a resource pack that `/ui pack` builds.
- **Export and import** of the whole configuration in one file, with a backup of the old files.
- **`/ui reload` without flicker**: a player gets only what changed. A broken file never replaces the running configuration.

## How it looks

The pictures show the [showcase](https://github.com/PumboMC/TabascoUI/blob/main/examples/showcase/README.md), a whole configuration you can copy. The backgrounds are [shaders](https://github.com/PumboMC/TabascoUI/blob/main/examples/shader-gui/README.md) of a resource pack for Minecraft 26.3; the plugin works without them.

### The player list

A logo, a title and tips in the header, rank badges before the nicks, the ping in the footer. A design gives its own header and footer to the players for whom its condition holds.

![Three designs of the player list](assets/market/tablist.jpg)

### The scoreboard

Each player sees a board with their own values. A changed line updates that line alone.

![Three designs of the scoreboard](assets/market/scoreboard.jpg)

### Chat

A format per rank or condition, with a hover and a click on the nick. A mentioned player sees the mention highlighted.

![Chat lines with rank badges, colors, a mention and a hover](assets/market/chat.jpg)

### A HUD and name tags

The action bar stays on the screen, so a shader can turn it into a HUD. Above heads the nick gets a prefix and a suffix, here the rank and the health.

![Two HUD pieces and name tags](assets/market/hud.jpg)

### Images and animations

`/ui pack` turns your PNG files into a resource pack, and an animation shows them in turn. Here the logo drinks hot sauce and breathes fire, and the rank badges come in three looks.

![The frames of the animated logo and three sets of rank badges](assets/market/images.jpg)

![The header of the player list in motion](assets/market/animation.webp)

## Commands

`/ui` lists the commands you may use: hover one for its details, click it to type it. `/ui reload` reads the files again, `/ui parse` shows a text the way a player sees it, `/ui pack` builds the image pack, and `/ui export` and `/ui import` move the whole configuration in one file. `/ui` is short for `/tabasco`. Permissions are named `tabasco:<name>`; `/ui`, `/ui version` and `/ui toggle` are open to every player, the rest default to operators. The [command list](https://github.com/PumboMC/TabascoUI/blob/main/docs/commands.md) has every argument and permission.

![/ui: the commands of the plugin, with the tooltip of one](assets/market/ui.jpg)

## Installation

1. Put the file into `plugins/` as `TabascoUI-26.3.wasm`.
2. Add to `pumpkin.toml`:

   ```toml
   [plugins.overrides.tabasco]
   allowed_permissions = ["fs.read.data", "fs.write.data", "sys.info.ram"]
   ```

3. Start the server, change the files in `plugins/data/tabasco/` (`tablist.toml`, `nametags.toml`, `scoreboard.toml`, `actionbar.toml`, `chat.toml`), then run `/ui reload`. Chat is on from the start; the action bar starts with `actionbar = true` in `config.toml`.

Ranks need [Permissions - Stable](https://market.pumpkinmc.org/plugin/ysdl0Vwz-permissions-stable) 1.1.0 or newer; the placeholders of other plugins need PumpkinPIE. Both are optional.

## Pumpkin versions

One file runs on Pumpkin 0.2.1+26.3-26.51 and 0.2.2+26.3-26.60 (Minecraft 26.3).

## Running a network?

TabascoUI also works behind [PumboProx](https://github.com/PumboMC/PumboProx): the same player list, name tags and chat on every server of the network.

## Project Pages

- [Features](https://github.com/PumboMC/TabascoUI/blob/main/docs/features.md)
- [Installation](https://github.com/PumboMC/TabascoUI/blob/main/docs/installation.md)
- [Configuration](https://github.com/PumboMC/TabascoUI/blob/main/docs/configuration.md)
- [Guides](https://github.com/PumboMC/TabascoUI/blob/main/docs/guides/README.md)
- [Showcase to copy](https://github.com/PumboMC/TabascoUI/blob/main/examples/showcase/README.md)
- [Commands](https://github.com/PumboMC/TabascoUI/blob/main/docs/commands.md)
- [Changelog](https://github.com/PumboMC/TabascoUI/blob/main/CHANGELOG.md)
- [Bug reports](https://github.com/PumboMC/TabascoUI/issues)

## License

TabascoUI is licensed under the GNU General Public License v3.0. It is not affiliated with Mojang, Microsoft or the Pumpkin project.

![TabascoUI in the game: name tags, the /ui menu, the player list and chat](assets/market/demo.webp)
