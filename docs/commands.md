# Commands

`/pt` is short for `/pumbotabasco`. `/pt` alone lists the commands you may use.

| Command | What it does | Permission |
| --- | --- | --- |
| `/pt version` | The plugin version, the Pumpkin version, the workarounds that version needs and the state of PumpkinPIE. | `pumbotabasco:command` |
| `/pt reload` | Reads the files again and applies them whole, or names the first error with its file and key. | `pumbotabasco:reload` |
| `/pt parse <player> <text>` | Shows the text the way the player sees it, with the values of PumboPerms and PumpkinPIE, and lists the placeholders nobody answered. A player who asks gets the text as a chat message with its colors, hover and click. | `pumbotabasco:parse` |
| `/pt dump <player>` | What PumboTabasco sent to the player, next to what the server holds for it. | `pumbotabasco:dump` |
| `/pt resync <player>` | Sends the player everything again, for example after another plugin reset its scoreboard. | `pumbotabasco:resync` |

Operators of level 3 have every permission. With PumboPerms you give them like any other node:

```
/pp group admin permission set pumbotabasco:reload
```

`/pt parse` asks the sources once and changes nothing that players see. `/pt dump` lists the teams of PumboTabasco on the scoreboard of the player, and says which ones the server lost or holds without PumboTabasco knowing.
