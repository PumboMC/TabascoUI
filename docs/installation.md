# Installation

> [!TIP]
> Download the file from [Releases](https://github.com/PumboMC/PumboTabasco/releases/latest), or build it with `plugins/pumbo-tabasco-pumpkin/build.sh`.

1. Put `PumboTabasco-Pumpkin-26.3-<version>.wasm` into the `plugins/` folder of the server as `PumboTabasco-26.3.wasm`. The same file runs on Pumpkin 0.2.1+26.3-26.51 and 0.2.2+26.3-26.60.
2. Approve the three sandbox permissions the plugin asks for, in `pumpkin.toml`:

   ```toml
   [plugins.overrides.pumbotabasco]
   allowed_permissions = ["fs.read.data", "fs.write.data", "sys.info.ram"]
   ```

   Write them with dots. Without this line Pumpkin asks in the console for every new build. `sys.info.ram` only lets `%pumbotabasco_machine_memory_used_mb%` and `%pumbotabasco_machine_memory_total_mb%` read the memory of the machine; with `blocked_permissions = ["sys.info.ram"]` in the same table the plugin loads without it and those two stay as written.
3. Start the server. The first start writes `config.toml` and the files of the features (`tablist.toml`, `nametags.toml`, `scoreboard.toml`, `actionbar.toml`, `chat.toml`, `animations.toml`, `conditions.toml`) to `plugins/data/pumbotabasco/`, with a comment at every key, the messages of the plugin in `lang/en.toml` and `lang/pl.toml`, and the folders `images/` (with an example image) and `pack/`, each with a `README.txt` that says what goes there.
4. Change the texts in these files and apply them with `/ui reload`.

The plugin reads and writes only its own data folder. It has no network access, and with the shipped files it calls nothing that waits for a client: a player whose connection stalls holds up no plugin. The exceptions are `clean-stale-entries` in `tablist.toml` and the nicks that chat suggests after `@`, both off unless you turn them on (see the configuration).

## Ranks and other placeholders

The shipped files need no other plugin. The header, the footer and the scoreboard show the players online and the ping through placeholders of PumboTabasco itself (`%pumbotabasco_online%`, `%pumbotabasco_ping%`), and names and name tags show the bare nick. Two plugins add more:

| Plugin | What it adds |
| --- | --- |
| [PumboPerms](https://github.com/PumboMC/PumboPerms) 1.1.0 or newer | the rank prefix and suffix in names, the order by the weight of the rank, and every `%pumboperms_*%` placeholder |
| PumboPerms 1.0 | the same without the weight: the list goes by nick |
| PumpkinPIE | its own placeholders, such as `%player_health%` and `%server_max_players%`, and the placeholders other plugins register with it |

Both are optional and need no setting: PumboTabasco finds them a second after it starts, and every 10 seconds while they are missing. The log says which ones it uses. Load or unload them while the server runs and PumboTabasco follows.

PumboPerms behind the PumboProx proxy answers from what the proxy decides. That mode has not passed a live test with PumboTabasco yet.

## Updating

Save the new file in `plugins/` under the same name, `PumboTabasco-26.3.wasm`. Your data folder stays. A file you never changed follows the new template at the next start; a file you changed stays, and the log names the keys it lacks (their defaults apply). A file of messages you changed gets the new messages at its end instead. Copies of what the plugin wrote are in `plugins/data/pumbotabasco/.generated/`.

## Loading and unloading with players online

`plugin unload pumbotabasco` takes the header, the footer, the scoreboard and the names off every player at once and leaves the rest of the list as the server keeps it; the name tags stay until a player leaves or the plugin loads again. `plugin load PumboTabasco-26.3.wasm` reads the file from the folder of the server and gives every player online everything again.
