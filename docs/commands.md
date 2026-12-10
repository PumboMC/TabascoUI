# Commands

`/ui` is short for `/tabasco`. `/ui` alone lists the commands you may use.

<p align="center">
  <img src="../assets/screens/ui.png" alt="/ui: the commands of the plugin">
</p>

| Command | What it does | Permission |
| --- | --- | --- |
| `/ui version` | Shows the plugin version, the Pumpkin version and the state of PumpkinPIE. | `tabasco:command` |
| `/ui reload` | Reads the files again. An error names the file and the key, and nothing changes. | `tabasco:reload` |
| `/ui parse <player> <text>` | Shows a text the way that player sees it. | `tabasco:parse` |
| `/ui dump <player>` | Shows what the plugin sent to the player. | `tabasco:dump` |
| `/ui resync <player>` | Sends the player everything again. | `tabasco:resync` |
| `/ui toggle <what> [player]` | Hides or shows `scoreboard` or `actionbar`. The choice is saved. | `tabasco:toggle`, for another player `tabasco:toggle.others` |
| `/ui cpu` | Shows where the time of the plugin goes and what waits. | `tabasco:cpu` |
| `/ui pack` | Builds the resource pack from `images/`. See [Images](configuration.md#images). | `tabasco:pack` |
| `/ui export` | Writes the whole configuration to one file in `export/`. | `tabasco:export` |
| `/ui import <file>` | Loads a file of `/ui export` from `import/`. The old files go to `backup/`. | `tabasco:import` |

Tab completes `/ui`: the subcommands, `scoreboard` or `actionbar` after `toggle`, and the nicks of the players online. A selector works in place of a player: `/ui resync @a`.

## Who may use what

| Who | Permissions |
| --- | --- |
| Every player | `tabasco:command`, `tabasco:toggle` |
| Operators of level 3 | everything but export and import |
| Operators of level 4 | export and import too |

With PumboPerms you give or take a permission like any other:

```
/pp group admin permission set tabasco:reload
/pp group default permission set tabasco:command false
```

The permissions of chat are under [Chat permissions](configuration.md#chat-permissions).

## Short names

`commands.aliases` in `config.toml` holds the short names (`ui` by default). `/tabasco` always works. A change applies after a server restart.
