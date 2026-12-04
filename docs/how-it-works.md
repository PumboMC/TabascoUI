# How it works

## Core and platform

PumboTabasco has two parts. The core keeps what every client should show and what each client holds already, and works out the difference; it does no input or output of its own. The Pumpkin layer feeds it the events of the server, asks other plugins for values and turns the operations of the core into calls of the Pumpkin plugin API. Each tick the plugin works for at most `performance.max-ms-per-tick` (2 ms by default) and leaves the rest for the next tick: a joining player is served before changes of the others.

## Values

A text shows the values of the player it is for. For a header line with `%player_ping%`, every player gets its own line; for a name with `{prefix}`, the value belongs to the player the name is about.

PumboTabasco asks only for placeholders some text shows, each at its own interval (`placeholders.refresh-ms`, and `placeholders.refresh` for single ones). It asks in portions that fit the time left in the tick and learns the cost of each namespace from the answers.

| Source | What it answers |
| --- | --- |
| PumboPerms | every `%pumboperms_*%` of a player, all keys in one message |
| PumpkinPIE | everything else, one line per placeholder and player |

While PumboPerms answers, its keys never go to PumpkinPIE. When PumboPerms is missing, PumpkinPIE gets them, and PumboPerms registers itself there. Without both, placeholders stay as written.

A text appears only when every value in it has an answer. An answer "not yet" (PumboPerms behind a proxy before the data of the player arrived, or a busy PumboPerms) keeps the text waiting and asks again after a second; after five such answers the placeholder counts as unanswered and is asked every 30 seconds. An error of a source keeps the last value. A placeholder nobody knows is asked again in its interval and changes nothing for the others.

## The player list of Pumpkin

Pumpkin keeps one player list per world. The name and the order of an entry are the same for every player in that world. Three bugs of Pumpkin 0.2.1 and 0.2.2 shape what PumboTabasco does:

- **Names after a world change.** A player who changes world gets the entries of the new world without their names, and the players there get his entry without it. PumboTabasco sends the name of the traveller at once and again after a second (after a respawn the server sends the entries after the event), and the names of the new world once, a second after the arrival and at most once a second (every 5 seconds with more than 100 players in the world).
- **Ping.** The server sends the ping of a player only with its entry. PumboTabasco checks it every 5 seconds.
- **Old entries.** A player who changes world keeps the entries of the old world until he reconnects; a player of the old world who leaves stays in his list. PumboTabasco leaves them unless `clean-stale-entries` is on: the only call that removes an entry waits for the client and could hold up every plugin. A fix in Pumpkin is on its way.

`/ui version` lists the workarounds the running Pumpkin needs. A Pumpkin version no live test saw gets the workarounds of the newest version that one did, with one line in the log.

The client shows at most 80 entries; in a bigger world the order decides who you see.

## Name tags and the scoreboard

Pumpkin gives every player a scoreboard of his own. PumboTabasco keeps its name tag teams and its scoreboard there, never on the board of a world, which `/team` uses. A player can be in one team only on a client: one whom an admin or another plugin put into a team stays there, and PumboTabasco adds him back to his own name tag team within 5 seconds after he leaves it. Pumpkin forgets the members of a team when the team changes, so PumboTabasco adds them again after each change.

## Work under load

Work waits in four classes, the first one first: what a player gets when he joins, the screen of each player, names in the list, and name tags. When there is more work than time, name tags fall behind first. A joining player gets what is there at once, in the run of the join itself, and his own header, scoreboard and name tag, which wait for his values, as soon as they come. `/ui cpu` shows the classes.

## Reloads

`/ui reload` builds the new state next to the old one. Each player keeps what he sees until every text of the new state has its values, at most 2 seconds, and then gets only the difference. Reloading the same files sends nothing. `/ui import` checks the document the same way before it writes a file, then reads the written files like a reload.

## Loading and unloading

When the plugin loads with players online, every player gets the list at once, and teams of PumboTabasco the server still holds are taken over instead of created twice. When it unloads, it takes off the header, the footer, the scoreboard and the names: one call per player. Name tags stay until the player leaves, or until the plugin loads again and takes them over.
