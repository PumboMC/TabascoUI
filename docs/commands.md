# Commands

`/ui` is short for `/pumbotabasco`. `/ui` alone lists the commands you may use. The short names come from `commands.aliases` in `config.toml`: change the list or clear it, `/pumbotabasco` always works. A change applies after a server restart; see [config.toml](configuration.md#configtoml).

<p align="center">
  <img src="../assets/screens/ui.png" alt="/ui: the commands of the plugin">
</p>

| Command | What it does | Permission |
| --- | --- | --- |
| `/ui version` | The plugin version, the Pumpkin version, the workarounds that version needs and the state of PumpkinPIE. | `pumbotabasco:command` |
| `/ui reload` | Reads the files again and applies them whole, or names the first error with its file and key. | `pumbotabasco:reload` |
| `/ui parse <player> <text>` | Shows the text the way the player sees it, with the values of PumboPerms and PumpkinPIE, animations in the frame of that moment and conditions with the values and permissions of the player, and lists the placeholders nobody answered. A player who asks gets the text as a chat message with its colors, hover and click. | `pumbotabasco:parse` |
| `/ui dump <player>` | What PumboTabasco sent to the player, next to what the server holds for it. | `pumbotabasco:dump` |
| `/ui resync <player>` | Sends the player everything again, for example after another plugin reset its scoreboard. | `pumbotabasco:resync` |
| `/ui toggle <what> [player]` | Hides a part of the screen for the player, or shows it again: `scoreboard` or `actionbar`. Without a player it is the one who sends it. The choice is kept in `data/players.json` and lasts across restarts. | `pumbotabasco:toggle`; for another player also `pumbotabasco:toggle.others` |
| `/ui cpu` | Where the time of PumboTabasco went since the start, and what waits to be sent. | `pumbotabasco:cpu` |
| `/ui pack` | Builds the pack of the images in `images/`: `pack/pumbotabasco.zip`, and the same files in `pack/files/`. Prints its SHA-1 and the three keys for `pumpkin.toml`; see [Images](configuration.md#images). | `pumbotabasco:pack` |
| `/ui export` | Writes the running configuration to one file, `export/pumbotabasco-<date>-<time>.json` (UTC): every config file with its schema, and the name and SHA-1 of each image. The images themselves stay in `images/`; see [Export and import](configuration.md#export-and-import). | `pumbotabasco:export` |
| `/ui import <file>` | Reads a file of `/ui export` from `import/` (`.json` may be left out) and checks it whole. Only then it copies the config files to `backup/<date>-<time>/`, writes the files of the document with a comment above each key, and reads them like `/ui reload`. A file with an error changes nothing and the reply names the error. | `pumbotabasco:import` |

Every player has `pumbotabasco:command` and `pumbotabasco:toggle`: `/ui` lists the commands he may use, and he can run `/ui version` and hide parts of his own screen with `/ui toggle`. Operators of level 3 have every permission but `pumbotabasco:export` and `pumbotabasco:import`, which write and replace the config files: those are for operators of level 4. With PumboPerms you give them, or take them, like any other node:

```
/pp group admin permission set pumbotabasco:reload
/pp group default permission set pumbotabasco:command false
```

The second line keeps `/ui`, and with it `/ui toggle`, from the players of `default`. The permissions of chat are in the configuration, under [what players may write](configuration.md#what-players-may-write).

`/ui parse` asks the sources once and changes nothing that players see. `/ui dump` lists the teams of PumboTabasco on the scoreboard of the player, and says which ones the server lost or holds without PumboTabasco knowing.

`/ui cpu` shows the work of the tick task and of the event handlers since the start: the whole time, the number of runs and the longest one, then the time by part (the core, questions to PumboPerms and PumpkinPIE, calls to the server, the checks of the tick task), the renders of texts and the operations sent. With animations, how many of their frames were shown; when renders wait longer than a quarter of a second, the line says that the animations do not keep up: under load frames drop instead of the tick running late. Below that, for each class of work, what waits to be sent and the object that has waited longest. A class goes first while it has work:

| Class | What |
| --- | --- |
| 0, first images | everything a player gets when he joins, and the cleanup after one leaves |
| 1, own screen | the header and footer and the scoreboard of each player |
| 2, player list | names and order in the list |
| 3, name tags | name tags above heads, and the names of a world sent again |

Every eighth portion of work starts with the oldest object of a lower class, so no class waits forever. When there is more work than time, name tags fall behind first, then names in the list; first images and the screen of each player go before them.
