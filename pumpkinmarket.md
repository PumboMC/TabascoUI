# PumboTabasco

The player list, name tags and the scoreboard for Pumpkin servers: a header and a footer, names with the rank of each player, the order by rank, ping bars that follow the real ping, a prefix and a suffix above heads, a scoreboard of up to 15 lines, chat lines in formats of your own, and images in any of these texts.

## Features

- **Header and footer**, each line a text with colors, fonts, clicks and hovers.
- **Names with the rank**: `{prefix}{name}` shows the rank prefix from PumboPerms before the nick, and the bare nick without it; a meta of PumboPerms can give each nick a color of its own.
- **Order by rank**: a higher weight stands higher, equal weights by nick.
- **Ping bars** that follow the real ping, and names that come back within a second after a world change.
- **Name tags**: prefix, suffix and the color of the nick above heads, next to the teams of other plugins.
- **Scoreboard**: a title over up to 15 lines for each player; a player can hide it with `/ui toggle scoreboard`.
- **Action bar** (off until you turn it on): a line above the hotbar that never fades, chosen by condition, for a HUD that a core shader of your resource pack can move anywhere on the screen.
- **Chat** (off until you turn it on): formats by rank or condition with hovers and clicks, highlighted mentions, and permissions for colors, styles and links. The messages of players held by PumboAuth, PumboFilter or PumboBans are left to them.
- **Animations, conditions and gradients** in any text, and own placeholders for the world, TPS, uptime and the time online.
- **Images** in any text: PNG files of your own, through a resource pack that `/ui pack` builds.
- **Export and import** of the whole configuration in one file, with a backup of the old files.
- **Placeholders** from PumboPerms (directly, one message per player) and PumpkinPIE. A text waits for its values, so nobody sees a raw placeholder at the join; without either plugin a placeholder stays as written, or shows the fallback you give it.
- **`/ui reload` without flicker**: a player gets only what changed. A broken file never replaces the running configuration.

## Commands

| Command | What it does |
| --- | --- |
| `/ui reload` | Read the files again |
| `/ui parse <player> <text>` | A text the way the player sees it |
| `/ui dump <player>` | What the player holds, next to the server |
| `/ui resync <player>` | Send the player everything again |
| `/ui version` | Versions and workarounds |
| `/ui toggle scoreboard` | Hide or show your scoreboard |
| `/ui toggle actionbar` | Hide or show your action bar |
| `/ui cpu` | Where the time goes and what waits |
| `/ui pack` | Build the image pack and show the keys for `pumpkin.toml` |
| `/ui export` | Write the whole configuration to one file |
| `/ui import <file>` | Replace the config files with such a file, keeping a backup |

`/ui` is short for `/pumbotabasco`. Permissions are named `pumbotabasco:<name>`; `/ui`, `/ui version` and `/ui toggle` are open to every player, the rest default to operators (`/ui export` and `/ui import` to level 4).

## Installation

1. Put the file into `plugins/` as `PumboTabasco-26.3.wasm`. It runs on Pumpkin 0.2.1 and 0.2.2 (Minecraft 26.3).
2. Add to `pumpkin.toml`:

   ```toml
   [plugins.overrides.pumbotabasco]
   allowed_permissions = ["fs.read.data", "fs.write.data", "sys.info.ram"]
   ```

3. Start the server, change the files in `plugins/data/pumbotabasco/` (`tablist.toml`, `nametags.toml`, `scoreboard.toml`, `actionbar.toml`, `chat.toml`), then run `/ui reload`. Chat starts with `chat = true` in `config.toml`, the action bar with `actionbar = true`.

Ranks need PumboPerms 1.1.0 or newer; other placeholders need PumpkinPIE. Both are optional.

[Documentation](https://github.com/PumboMC/PumboTabasco#project-pages) · [Changelog](https://github.com/PumboMC/PumboTabasco/blob/main/CHANGELOG.md)
