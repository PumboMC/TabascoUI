<p align="center">
  <img src="assets/logo.png" alt="Pumbo logo" width="160">
</p>

<h1 align="center">TabascoUI</h1>

<p align="center">Chat, player list, name tags, scoreboard and action bar for Pumpkin servers.</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue" alt="License: GPL-3.0"></a>
  <img src="https://img.shields.io/badge/built%20with-Rust-orange?logo=rust" alt="Built with Rust">
  <img src="https://img.shields.io/badge/plugin-WebAssembly-654FF0?logo=webassembly&logoColor=white" alt="WebAssembly plugin">
  <a href="https://github.com/Pumpkin-MC/Pumpkin"><img src="https://img.shields.io/badge/Pumpkin-0.3.0%20%2826.4%29-F28C28" alt="Pumpkin 0.3.0 (26.4)"></a>
  <img src="https://img.shields.io/badge/status-beta-yellow" alt="Status: beta">
</p>

<p align="center">
  <img src="assets/screens/showcase.jpg" alt="The showcase: the player list, the scoreboard, name tags, chat and a HUD" width="800">
</p>

<p align="center">
  <img src="assets/screens/ui.png" alt="/ui: the commands of the plugin" width="800">
</p>

## Quick start

1. Install the plugin ([the steps](docs/installation.md)) and start the server once. The files appear in `plugins/data/tabasco/`.
2. Open `tablist.toml` and write the name of your server in place of `My server`:

   ```toml
   header = [
     "&6&lMy server",
     "&7Online: &f%tabasco_online%",
   ]
   ```

3. Run `/ui reload`. The player list shows the new header at once.

To try a text before it goes into a file, `/ui parse <player> <text>` shows it the way that player sees it.

| What you want to change | File |
| --- | --- |
| the header, the footer and the names of the player list | `tablist.toml` |
| the text above heads | `nametags.toml` |
| the board on the right of the screen | `scoreboard.toml` |
| the line above the hotbar | `actionbar.toml` |
| chat lines and mentions | `chat.toml` |
| texts shown in turn | `animations.toml` |
| texts by rank, ping or world | `conditions.toml` |
| the messages of the plugin | `lang/en.toml`, `lang/pl.toml` |
| your images | `images/`, then `/ui pack` |
| which features run, the language, the address of the image pack | `config.toml` |
| what most servers never change | `[advanced]` in `config.toml` |

## Pumpkin versions

One file runs on Pumpkin 0.3.0+26.4-26.70 (Minecraft 26.4). TabascoUI answers the ping, the world, the health, the player limit and more by itself. Ranks come from [PumboPerms](https://github.com/PumboMC/PumboPerms) 1.1.0 or newer and the placeholders of other plugins from [PumpkinPIE](https://github.com/PumboMC/PumpkinPIE); both are optional.

Installation: [the steps](docs/installation.md), with the lines for `pumpkin.toml`.

## Known issues

- **Bugs of Pumpkin 0.3.0.** After a world change Pumpkin loses the names in the player list and keeps the players of the old world there, and it sends the ping only when a player joins. TabascoUI sends the names again within a second and checks the ping every 5 seconds. The players of the old world leave the list only with `advanced.clean-stale-entries = true`. `/ui version` lists the workarounds in use.
- **`/team empty` while a player is in another world.** The change does not reach that player, a bug of Pumpkin. After the player comes back, the next `/team empty` of that team can disconnect them. It is rare, and servers that do not use `/team` are not affected.

## Project Pages

- [Screenshots](docs/screenshots.md)
- [Features](docs/features.md)
- [Installation](docs/installation.md)
- [Configuration](docs/configuration.md)
- [Guides](docs/guides/README.md)
- [Showcase to copy](examples/showcase/README.md)
- [Commands](docs/commands.md)
- [How it works](docs/how-it-works.md)
- [Test results](docs/test-results.md)
- [Changelog](CHANGELOG.md)

## Development

- [For plugin developers](INTEGRATION.md)
- [Contributing](CONTRIBUTING.md)
- [Bug reports](https://github.com/PumboMC/TabascoUI/issues)
- [Security](SECURITY.md)
- [Releases](https://github.com/PumboMC/TabascoUI/releases)

## Networks

Running more than one server? [PumboProx](https://github.com/PumboMC/PumboProx) is the proxy for Pumpkin networks, with plugins in WebAssembly. TabascoUI works behind it: the same player list, name tags and chat on every server of the network.

## In the game

<p align="center">
  <img src="assets/market/demo.webp" alt="TabascoUI in the game: name tags, the /ui menu, the player list and chat" width="800">
</p>

## License

TabascoUI (the core and the plugin) is licensed under the [GNU General Public License v3.0](LICENSE). The shared library for Pumbo plugins (`pumbo-common`) is dual-licensed under MIT and Apache-2.0.

TabascoUI is not affiliated with Mojang, Microsoft or the Pumpkin project.
