# How it works

A short look under the hood. You do not need it to use the plugin.

## Two parts

- **Core**: keeps what every client should show and what it already holds, and sends only the difference.
- **Pumpkin layer**: feeds the core with the events of the server and calls the Pumpkin plugin API.

## Values

| Source | What it answers |
| --- | --- |
| TabascoUI | `%tabasco_*%` |
| PumboPerms | `%pumboperms_*%`, all keys of a player in one message |
| PumpkinPIE | everything else |

- Only placeholders your texts show are asked, each at its own interval.
- A text appears once every value in it has an answer.
- A value is text. The rank texts of PumboPerms are the one exception: their colors, gradients and images go into the text.
- Without PumboPerms and PumpkinPIE, their placeholders stay as written.

## Work per tick

The plugin works for at most `advanced.max-ms-per-tick` in a tick (2 ms by default). The rest waits in four classes, the first one first:

| Class | What |
| --- | --- |
| 0 | what a player gets when joining |
| 1 | header, footer and scoreboard of each player |
| 2 | names in the player list |
| 3 | name tags |

`/ui cpu` shows the classes and what waits.

## Workarounds for Pumpkin

Pumpkin 0.3.0 keeps one player list and one scoreboard per world. Three bugs shape what TabascoUI does:

- **Names after a world change** get lost. TabascoUI sends them again within a second.
- **Ping** is sent only when a player joins. TabascoUI checks it every 5 seconds.
- **Old entries** stay in the list after a world change. They stay unless `advanced.clean-stale-entries` is on.

`/ui version` lists the workarounds in use.

## Name tags and the scoreboard

- Both live on the scoreboard of each player, never on the board `/team` uses.
- Name tag teams are named `tb_n` and the nick. The scoreboard is the objective `tb_sb` with the teams `tb_l0`, `tb_l1`, …
- A player another plugin puts into a team stays there, and returns to the name tag team within 5 seconds after leaving it.
- The server keeps no members of these teams, only the clients do. On Pumpkin 0.3.0 a team join first takes the player out of the team the server has him in, and a client that holds him elsewhere drops the connection.

## Reload

- `/ui reload` builds the new state next to the old one.
- Players keep what they see until the new texts have their values, at most 2 seconds.
- Then they get only what changed.

## Animations and moving gradients

- Every player sees the same frame at the same time: a frame follows from the clock alone.
- A text is drawn again only when one of its animations shows a new frame or one of its gradients takes a step.
- Where a text cannot change often, it stands still: a chat line shows the `rest` text of each animation, and a name tag does so for an animation faster than a second.
