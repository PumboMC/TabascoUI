<h1 align="center">PumboTabasco</h1>

<p align="center">Chat, player list, name tags, scoreboard and action bar for Pumpkin servers.</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue" alt="License: GPL-3.0"></a>
  <img src="https://img.shields.io/badge/built%20with-Rust-orange?logo=rust" alt="Built with Rust">
  <img src="https://img.shields.io/badge/plugin-WebAssembly-654FF0?logo=webassembly&logoColor=white" alt="WebAssembly plugin">
  <a href="https://github.com/Pumpkin-MC/Pumpkin"><img src="https://img.shields.io/badge/Pumpkin-0.2.2%20%7C%200.2.1%20%2826.3%29-F28C28" alt="Pumpkin 0.2.2 | 0.2.1 (26.3)"></a>
  <img src="https://img.shields.io/badge/status-beta-yellow" alt="Status: beta">
</p>

The first release brings the player list, name tags, the scoreboard, the action bar and chat: a header and a footer, names with the rank prefix of each player, the order by the weight of the rank, ping bars that follow the real ping, a prefix and a suffix above heads, a scoreboard of up to 15 lines, an action bar that stays on the screen for a HUD of your own and chat lines in formats of your own (both off until you turn them on), every text with animations, conditions, gradients and images of your own. Ranks come straight from [PumboPerms](https://github.com/PumboMC/PumboPerms), every other placeholder from PumpkinPIE, and all of it works without both. `/ui pack` builds the resource pack of the images, and `/ui export` and `/ui import` move the whole configuration to another server in one file.

> [!WARNING]
> `clean-stale-entries` in `tablist.toml` removes players who stay in the list after a world change on Pumpkin 0.2.1 and 0.2.2. It is off, and it is a stopgap until Pumpkin keeps one list for the whole server. It works through a call that waits for a client: a player whose connection stalls right after a world change holds PumboTabasco and every other plugin for about 50 seconds. Turn it on only with players you trust.

PumboPerms behind the PumboProx proxy has not passed a live test with PumboTabasco yet. On a single server both were tested on Pumpkin 0.2.1 and 0.2.2 ([test results](docs/test-results.md)).

## Project Pages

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
- [Bug reports](https://github.com/PumboMC/PumboTabasco/issues)
- [Security](SECURITY.md)
- [Releases](https://github.com/PumboMC/PumboTabasco/releases)

## License

PumboTabasco (the core and the plugin) is licensed under the [GNU General Public License v3.0](LICENSE). The shared library for Pumbo plugins (`pumbo-common`) is dual-licensed under MIT and Apache-2.0.

PumboTabasco is not affiliated with Mojang, Microsoft or the Pumpkin project.
