# Installation

TabascoUI is one file. It runs on Pumpkin 0.3.0 (Minecraft 26.4): a file loads only on the Pumpkin release it was built for.

## Install

1. Download `TabascoUI-Pumpkin-26.4-<version>.wasm` from [Releases](https://github.com/PumboMC/TabascoUI/releases/latest).
2. Put it into `plugins/` as `TabascoUI-26.4.wasm`.
3. Allow its permissions in `pumpkin.toml`:

   ```toml
   [plugins.overrides.tabasco]
   allowed_permissions = ["fs.read.data", "fs.write.data", "sys.info.ram"]
   ```

4. Start the server. The files appear in `plugins/data/tabasco/`.
5. Edit them and run `/ui reload`.

`sys.info.ram` is only for the two memory placeholders. To run without it, add `blocked_permissions = ["sys.info.ram"]` to the same table.

The plugin reads and writes only its own data folder and has no network access. To build it yourself, run `plugins/tabasco-pumpkin/build.sh`.

## Files

| File | What it sets |
| --- | --- |
| `config.toml` | which features are on, the language, placeholders, the image pack |
| `tablist.toml` | the player list |
| `nametags.toml` | name tags |
| `scoreboard.toml` | the scoreboard |
| `actionbar.toml` | the action bar |
| `chat.toml` | chat |
| `animations.toml` | animations |
| `conditions.toml` | conditions |
| `lang/en.toml`, `lang/pl.toml` | the messages of the plugin |
| `images/` | your PNG images |
| `pack/` | the resource pack built by `/ui pack` |

Every key has a comment in its file. The [configuration page](configuration.md) lists them all.

## Optional plugins

| Plugin | What it adds |
| --- | --- |
| [PumboPerms](https://github.com/PumboMC/PumboPerms) 1.1.0 or newer | rank prefix and suffix, order by the weight of the rank, every `%pumboperms_*%` placeholder |
| PumpkinPIE | the placeholders of other plugins |

- Both are optional and need no setting. TabascoUI finds them by itself, also when they load later.
- PumboPerms 1.0 has no weight, so the list goes by nick.

## Update

1. Replace `plugins/TabascoUI-26.4.wasm` with the new file. When the server moves to Pumpkin 0.3.0, delete the old `TabascoUI-26.3.wasm`: Pumpkin 0.3.0 does not load it.
2. Restart the server.

- Your data folder stays.
- A file you never changed follows the new version.
- A file you changed stays. The log names the new keys it lacks, and their defaults apply.

## Load and unload

Both work with players online:

```
plugin unload tabasco
plugin load TabascoUI-26.4.wasm
```

`plugin load` takes a path from the server folder, so it loads a copy of the file next to `pumpkin.toml`, not the one in `plugins/`. After `plugin unload` Pumpkin 0.3.0 keeps `/tabasco` and `/ui` until a restart and says so in the log.
