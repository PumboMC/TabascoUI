# TabascoUI and other plugins

What TabascoUI asks other plugins for, and what it holds on a client, for authors of plugins next to it.

## Values of placeholders

Every value comes by the name written in a text:

| Namespace | Asked from | When that plugin is not there |
| --- | --- | --- |
| `tabasco_*` | TabascoUI itself, without a message | – |
| `pumboperms_*` | PumboPerms, through its own IPC | PumpkinPIE, where PumboPerms registers itself |
| any other | PumpkinPIE | the placeholder stays as written |

Without both, texts still work and every placeholder stays as written (`placeholders.unresolved = "hide"` leaves it out).

### PumboPerms

TabascoUI sends `{"op":"hello"}` to `pumboperms` one second after it starts, every 10 seconds while PumboPerms is missing, and before its first `fill`. It uses PumboPerms when the answer has `"protocol": 1` and `fill` in `ops`; anything else is one warning in the log, and the keys go through PumpkinPIE until `/ui reload`.

All keys of one player whose time has come go in one message, joined by U+0001:

```json
{"op":"fill","uuid":"…","world":"world","text":"%pumboperms_prefix%\u0001%pumboperms_weight%"}
```

`world` is `world.get-name()` of the player. The answer is split by the same character; a key that comes back unchanged counts as unresolved, and another number of parts than keys fails the whole player. PumboPerms decides what the keys mean, so a new placeholder of PumboPerms works without a new release of TabascoUI.

| Answer | What TabascoUI does |
| --- | --- |
| an IPC error `PumboPerms is busy` | asks again after one second; a text waits instead of showing the placeholder |
| `{"ok":false,"error":"proxy-rules",…}` (behind a proxy, before the data of the player arrived) | the same |
| five such answers in a row | the last value stays, or the placeholder is unresolved; then it is asked every 30 seconds |
| any other error | the last value stays; without one the placeholder is unresolved |
| no plugin | `hello` again every 10 seconds; the keys go through PumpkinPIE meanwhile |

While PumboPerms answers, `pumboperms_*` never goes to PumpkinPIE, not even after an error. The keys a tick asks are refreshed every 5 seconds by default (`placeholders.refresh` in `config.toml`), so a new rank shows within 5 seconds.

#### Rank texts

A value of `pumboperms_*` counts as text an admin wrote, whether PumboPerms or PumpkinPIE answered it. Its `&` codes, color tags, decorations, gradients, `<reset>` and images (`<img:name>`) work; a click, a hover, an insertion, a font and every other tag show as written; and whatever the value opens ends with it, so it never colors the text after it. Values of any other namespace stay plain text with their `&` codes.

A plugin that writes what a player types into a meta of PumboPerms hands that player colors, gradients and images in every text that shows the meta, so he can copy the badge of a rank.

### PumpkinPIE

TabascoUI sends `{"op":"ping"}` to `PumpkinPIE` with the first question or one second after it starts, and every 10 seconds while it is missing; protocol 0 is the one it speaks. Values go in `set_placeholders_batch`, one line per placeholder and player, so a value is never read as part of the text of an admin and the limit of extension calls per line never matters. A line longer than 32 KiB is never sent. An answer with another number of results than lines fails the batch; a line that comes back as it was sent is unresolved. A placeholder PumpkinPIE does not know is asked again in its interval, like any other, and costs one line of the batch.

### `%tabasco_*%` for other plugins

While PumpkinPIE answers, TabascoUI registers the namespace `tabasco` with it every 30 seconds, never cached, so a PumpkinPIE loaded again gets it back. Any plugin that asks PumpkinPIE gets the own placeholders of TabascoUI, `%tabasco_name%`, `%tabasco_time_online_seconds%`, `%tabasco_max_players%` and `%tabasco_health%` among them (the list is in `docs/configuration.md`): PumpkinPIE sends `on_request` and TabascoUI answers from what it knows, without asking anyone. It declines (`{"ok":true,"on_request":{}}`) an unknown name, a name with an argument, a value of a player without a viewer or for a viewer who is not online, and the memory of the machine or the health of a player before its first reading; the tick task reads them after such a question, so the next one gets them.

## Chat

With `features.chat` on, TabascoUI has a blocking chat handler: the server waits for it, and it cancels the message and sends its own line to the players. Before that it asks the gate plugins of Pumbo about the sender, with the messages of `pumbo-common`:

- `pumboauth` and `pumbofilter`: `{"op":"holding","uuid":"…"}`. Only `"free"` lets the message through. `"holding"`, `"unknown"`, an error and an answer it cannot read leave the message to that plugin.
- `pumbobans`: `{"op":"check","uuid":"…"}`. An answer with a `mute` leaves the message to PumboBans, and so does an error. With `ipc.allow-queries: false` in the config of PumboBans every answer is an error, so TabascoUI leaves every message to the server.
- A plugin that is not installed holds nobody.

A message left to another plugin is neither changed nor cancelled: the plugin that holds the player cancels it in its own handler. An event that another plugin cancelled before TabascoUI saw it stays as it is. Pumpkin runs blocking handlers in the order the plugins loaded; both orders passed the live test L15 (`docs/test-results.md`).

A player whom PumboAuth or PumboFilter holds still gets the lines of the others, as he gets the line of the server.

Keep one plugin that formats chat. With two, players get two lines.

## Messages to TabascoUI

The IPC name is `tabasco`. An answer only reads what TabascoUI knows or queues a request for its next run: it never sends anything to a client and never asks another plugin, so it is safe from inside a handler of yours.

```json
-> {"op":"hello"}
<- {"ok":true,"plugin":"TabascoUI","version":"0.1.0-beta","protocol":1,"ops":["hello","actionbar-pause"]}
```

### The action bar

A client shows one action bar at a time, so two plugins that both send one take turns and the line flickers. With `features.actionbar` on, TabascoUI sends its line every 1.5 seconds. Before you show your own action bar to a player, ask TabascoUI to leave his alone:

```json
-> {"op":"actionbar-pause","uuid":"069a79f4-44e9-4726-a5be-fca90e38aaf5","seconds":5}
<- {"ok":true}
```

For `seconds` (0 to 3600, fractions too) TabascoUI sends no action bar to that player, then sends its line at once. A new pause replaces the one before, and `0` ends it. The UUID may come with or without hyphens. A wrong UUID or number gets `{"ok":false,"error":"…"}`; a player who is not online is skipped.

Any other `op` gets `{"ok":false,"error":"unsupported op"}`.

## What TabascoUI holds on a client

- The player list: header, footer, the name and the order of each entry, and the ping bars, while `features.tablist` is on. A world in `disabled-worlds` of `tablist.toml` keeps what the server sends.
- On the scoreboard of each player: teams whose names start with `tb_` and objectives `tb_sb`, `tb_sb2`, … They belong to TabascoUI. The name tag of a player is the team `tb_n` with his nick in lower case (`_2`, `_3` for nicks that differ only by case), on the scoreboard of every Java player. Another plugin should not reset that scoreboard; after such a reset `/ui resync <player>` sends everything again.

### Teams of other plugins and of admins

A client holds a player in one team at a time and drops the connection when a team loses a member the client holds in another team. So TabascoUI never takes a member out of a team, and never adds a player another team holds:

- Before it adds a player to his name tag team, TabascoUI looks at the board of every world (the teams of `/team`) and at the scoreboard of the viewer. A player in a team whose name does not start with `tb_` stays there, and that team draws his name tag; the log names him once.
- Every 5 seconds it looks again: a player the other team let go joins his name tag team again.
- In the player list such a player stands by the name of the other team, not by his nick, among players with the same order.
- A few microseconds pass between the look and the add. A team that takes the player in at that moment is not seen, and its next `team leave` of him drops the clients that got the add.
- A team that takes in a player while he is in his name tag team is seen at the next change of that name tag. If it lets him go before that, his name tag stays plain until his texts change or `/ui resync <viewer>`.
- The entries of scoreboard lines go the same way. Each line is the team `tb_l0` … `tb_l14` with the one entry `§0` … `§e`, on the own scoreboard of the player who sees it. An entry another team holds stays there, its line shows as that team draws it, and it joins its line again within 5 seconds after that team lets it go.
- The server keeps no members of the `tb_` teams, only the clients do: right after a join TabascoUI updates the team, and on Pumpkin 0.3.0 an update drops the members on the server. On 0.3.0 a team join first takes the player out of the team the server has him in, with a packet a client refuses when it holds him elsewhere; with no members of TabascoUI on the server, your joins on a scoreboard of a player never send one for a `tb_` team. `get-player-team` and `get-team-players` there do not list the members of `tb_` teams.
