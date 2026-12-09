# Commands

`/ui` is short for `/pumbotabasco`. `/ui` alone lists the commands you may use.

<p align="center">
  <img src="../assets/screens/ui.png" alt="/ui: the commands of the plugin">
</p>

| Command | What it does | Permission |
| --- | --- | --- |
| `/ui version` | Shows the plugin version, the Pumpkin version and the state of PumpkinPIE. | `pumbotabasco:command` |
| `/ui reload` | Reads the files again. An error names the file and the key, and nothing changes. | `pumbotabasco:reload` |
| `/ui parse <player> <text>` | Shows a text the way that player sees it. | `pumbotabasco:parse` |
| `/ui dump <player>` | Shows what the plugin sent to the player. | `pumbotabasco:dump` |
| `/ui resync <player>` | Sends the player everything again. | `pumbotabasco:resync` |
| `/ui toggle <what> [player]` | Hides or shows `scoreboard` or `actionbar`. The choice is saved. | `pumbotabasco:toggle`, for another player `pumbotabasco:toggle.others` |
| `/ui cpu` | Shows where the time of the plugin goes and what waits. | `pumbotabasco:cpu` |
| `/ui pack` | Builds the resource pack from `images/`. See [Images](configuration.md#images). | `pumbotabasco:pack` |
| `/ui export` | Writes the whole configuration to one file in `export/`. | `pumbotabasco:export` |
| `/ui import <file>` | Loads a file of `/ui export` from `import/`. The old files go to `backup/`. | `pumbotabasco:import` |

Tab completes `/ui`: the subcommands, `scoreboard` or `actionbar` after `toggle`, and the nicks of the players online. A selector works in place of a player: `/ui resync @a`.

## Who may use what

| Who | Permissions |
| --- | --- |
| Every player | `pumbotabasco:command`, `pumbotabasco:toggle` |
| Operators of level 3 | everything but export and import |
| Operators of level 4 | export and import too |

With PumboPerms you give or take a permission like any other:

```
/pp group admin permission set pumbotabasco:reload
/pp group default permission set pumbotabasco:command false
```

The permissions of chat are under [Chat permissions](configuration.md#chat-permissions).

## Short names

`commands.aliases` in `config.toml` holds the short names (`ui` by default). `/pumbotabasco` always works. A change applies after a server restart.
