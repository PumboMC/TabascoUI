# Test results

Runs of PumboTabasco on a real Pumpkin, newest first within each section. The live checks (L0, L1, …) are the scripts in `tools/tabasco-live/scenarios/`; they run on `127.0.0.1` with offline bots and the client model of `tools/tabasco-live/mc.py`, which flags every packet a vanilla 26.3 client would disconnect on. Every run below also had no flagged packet, no `ERROR` line in the log and a `stop` that ended the server within 30 s, unless the row says otherwise.

## Live checks

| Date | Check | Pumpkin | Result | Notes |
| --- | --- | --- | --- | --- |
| 2026-11-12 | L9 | 0.2.1, 0.2.2 | 17/17 on both | Name tags with PumboPerms 1.1.0 and three bots. Every bot holds the name tag teams of all three, each player in his own and with his rank prefix, and `team list` of the console finds no team on the board of the world. The console takes TbAlfa into `red`; a new group gives his name tag `[VIP]` while every bot keeps him in `red`, and the log names him once. After `team leave` he is back in his name tag team after 4.93 s (0.2.2) and 4.59 s (0.2.1), with the next check of the plugin. After `team empty` of two players, the one whose rank changed just before comes back with that change (0.73–0.86 s), the other with the check (4.63–4.91 s). `/pt dump` finds no difference. The same run with a plugin file built without the check gives 11/17 on 0.2.2: every bot flags the `team leave` and `team empty` of the console, because its client holds the player in his name tag team. |
| 2026-11-12 | L5d | 0.2.1, 0.2.2 | 7/7 on both | With `clean-stale-entries = true` the entries of the old world (a bot that stayed and one that left the server a second later) leave the list of the traveller 3.1 s (0.2.2) and 3.5 s (0.2.1) after the world change. A traveller whose client stops reading half a second after the teleport: the removal took 27–30 µs and `tick gap max` stayed at 56–58 ms, because with a view distance of 2 the socket of the client never filled; the 50 s of T9 come once it is full, so this stays a known risk and the switch stays off in the shipped file. With the shipped file the same stall leaves `tick gap max` at 54–58 ms. On 0.2.2 the bot goes to the nether; on 0.2.1 to the end (`L5D_WORLD`), where a run next to another server hung the teleport once (as below) and passed alone. |
| 2026-11-12 | L6, L6p after the fixes of the code review | 0.2.2 | 13/13, 36/36 | The thirteen fixes after the review of the first release (an unknown placeholder no longer stops its namespace, renders, the tick budget and the language from `config.toml`, files that cannot be read, names after a world change during a reload, the order of questions under load, ping bars after a rejoin, refresh keys with an argument, the world of one player for a `fill`, the size of a header, `§` in values). The live check of the review for the unknown placeholder: the footer stays `Ping 0` → `Ping 4` → … for 40 s after a reload with `%player_world%`, and three `/pt parse` of an unknown placeholder change nothing that players see. One run of L6p next to two other servers had the first `fill` of one player at 971 µs; alone, 337 µs. |
| 2026-11-12 | L7 | 0.2.1, 0.2.2 | 9/9 on both | `%pumbotabasco_*%` is registered with PumpkinPIE 0.2.5; a bot in another world with `/pie parse` gets its world, the players in it and the TPS from PumboTabasco through PumpkinPIE; `/pt parse` shows every own placeholder, the memory of the machine after the one reading of the tick task (10–15 ms this time); after `plugin unload PumpkinPIE` and `plugin load` the registration comes back and `/pie parse` works again within seconds. On 0.2.2 the bot is in the nether. On 0.2.1 three runs with the nether hung on the teleport (no `player-changed-world`, `stop` hung, see below), so the run that passed teleports into the end (`L7_WORLD=minecraft:the_end`). |
| 2026-11-12 | own placeholders | 0.2.1, 0.2.2 | 8/8 on both | `/pt parse` of every `%pumbotabasco_*%` placeholder for two bots, one of them in the nether: world, players in it, TPS 20.0, MSPT, version, uptime, time online and the memory of the machine (20 416–20 882 of 24 576 MB on a Mac with 24 GB, so the machine and not the server). The first answer for the memory is "not yet"; the tick task reads it once (13 ms on 0.2.2, 23–40 ms on 0.2.1) and the next `/pt parse` shows it. With `blocked_permissions = ["sys.info.ram"]` the plugin loads and the memory stays as written. On 0.2.1 the teleport into the nether hung twice (below), so the run that passed there teleports nobody. The check becomes part of L7. |
| 2026-11-12 | L-W1 | 0.2.2 | 8/8 | The first release, all checks again on one build (below), then 30 bots for 5 minutes with PumboPerms 1.1.0 and PumpkinPIE 0.2.5: 34 leaves, 29 joins, 185 world changes. `tick gap max` at most 72 ms over 30 reports; at the end each of the 25 bots online shows every name with its rank, an admin keeps the order 100, `/pt dump` finds no difference for three players. |
| 2026-11-12 | L-W1 | 0.2.1 | 8/8 | The same run, the same acts: `tick gap max` at most 65 ms, 104 world changes into the nether. The first run, with the run on 0.2.2 next to it, got no `player-changed-world` for any teleport into the nether, one bot could not join within 60 s and `stop` hung (stopped by PID). |
| 2026-11-12 | L0, L1, L4, L5, L6, L6p for L-W1 | 0.2.2 | 5/5, 12/12, 15/15, 23/23, 13/13, 36/36 | One build of the first release. |
| 2026-11-12 | L0, L1, L4, L5, L6, L6p for L-W1 | 0.2.1 | 5/5, 12/12, 15/15, 18/23, 13/13, 36/36 | L1 passed on the third run; the first two hung on the teleport into the nether. L5 got 18/23 in seven runs: in each, Pumpkin fired no `player-changed-world` for the teleports into the nether and `stop` hung, so the checks of names after a world change, of the disabled nether and of `stop` could not pass; every other check held, also the bot that stops reading (`tick gap max` 54 ms) and `plugin unload` and `plugin load`. L5 passed 23/23 on 0.2.1 earlier the same day. See below. |
| 2026-11-12 | L6p | 0.2.1, 0.2.2 | 36/36 on both | PumboPerms 1.1.0 from its integration branch (the build calls itself 1.0.2), the shipped `tablist.toml` with `name = "{prefix}{name}"`, three bots. Without PumpkinPIE the names in the packets are `[Admin]TbAlfa`, `[VIP]TbBeta` and `TbGamma`, the order packets carry 100, 10 and 0, `/pt parse` shows `[Admin] 100 admin`, a new group changes the name and the order within 5 s. With PumpkinPIE no `pumboperms_*` line went to it in 19–20 batches, `%player_ping%` did. Without PumboPerms the order is 0 for all and the names are the bare nicks, no log line names PumboPerms, and `%pumboperms_rank%` in the header stays as written with one line about it. `fill`: median of 200 calls 50 ms apart 91–97 µs, the first call of a player 69–376 µs. |
| 2026-11-12 | L6 | 0.2.1, 0.2.2 | 13/13 on both | With PumpkinPIE 0.2.5 the header and the names show its values; without it they stay as written and the log has one line about it; `/pt parse` sent by a bot gives a system message whose text carries the color, font, `run_command` click and the hover inside a hover of the text. |
| 2026-11-12 | L5 | 0.2.1, 0.2.2 | 23/23 on both | Names reach a player who arrives in a world within 1.1 s of a teleport or a respawn; `/pt reload` of the same files sends nothing; a bot that stops reading leaves `tick gap max` at 54–56 ms; `plugin unload` and `plugin load` with players online. The first two runs on 0.2.1 hung on a teleport into the nether (a known Pumpkin 0.2.1 hang while chunks are generated), so the scenario waits 10 s longer before the first teleport. |
| 2026-11-12 | L4 | 0.2.1, 0.2.2 | 15/15 on both | First start writes the files; a broken `config.toml` keeps the last good set at `/pt reload` and at a restart. |
| 2026-11-11 | L1 | 0.2.1, 0.2.2 | 12/12 on both | Join, leave, world change and respawn reach the plugin; `tick gap max` 54 ms for 60 s. |
| 2026-11-11 | L0 | 0.2.1, 0.2.2 | 5/5 on both | The plugin loads; `/pt version` names `0.2.1+26.3-26.51` and `0.2.2+26.3-26.60`. |

## PumpkinPIE: the cost of a batch

Measured before the build with the measurement plugin (`tools/tabasco-live/probe/`, test T6), 10 players online, microseconds for the IPC call alone; building the JSON adds about 0.4 ms and reading the answer about 0.25 ms per 1000 lines.

| Batch | 0.2.1 | 0.2.2 |
| --- | --- | --- |
| 300 lines, 1 placeholder a line | 570–585 | 432–439 |
| 3000 lines, 1 placeholder a line | 3885–4755 | 3809–3918 |
| 100 lines with an extension of another plugin | 995–1076 | 903–1058 |
| `ping` | 6–8 | 6–8 |

So one line costs about 2.2 µs for a built-in placeholder and about 10 µs for an extension. The core starts with 3 µs and 15 µs a question and learns the real cost per namespace from the time the answers take (`crates/pumbo-tabasco-core/src/values/portion.rs`). A line longer than 32 KiB makes PumpkinPIE 0.2.5 refuse the whole batch, so such a line is never sent.

## PumboPerms: the cost of `fill`

Measured before the build with the measurement plugin (test T10): PumboPerms 1.1.0 from its integration branch, 10 players, Pumpkin 0.2.1 and 0.2.2, microseconds per call over 500 calls.

| Call | Cost |
| --- | --- |
| `fill` with five keys of one player | 10.5–12.6 |
| `info` of one player | 10.2–14.9 |
| `hello` | 5.8–7.7 |
| the same key through PumpkinPIE | about 12 per key |

Five keys of a player asked directly cost as much as one key through PumpkinPIE when the calls come back to back. PumboTabasco asks one player at a time, as values fall due, and calls that far apart cost more: in L6p, with the keys asked every 50 ms, the median of 200 calls was 91–97 µs, of which 86 µs is the IPC call itself (measured once with a build that timed the call alone) and the rest building and reading the JSON. A single call from a console command cost 79–114 µs in T10 too. The first `fill` of a player right after the join is slower still (69–376 µs). With the default interval of 5 s that is about 2 ms a second for 100 players; the core learns the cost and keeps each tick within its budget. L6p holds the median below 150 µs and the first call of a player below 500 µs; the build plan expected 50 µs from the back-to-back numbers.

## Pumpkin: the memory of the machine

`server.get-sys-info` gives the used and the total memory of the whole machine, not of the server. Pumpkin builds the record by looking at every process of the machine each time a plugin asks: `tt info` of the measurement plugin, 10 calls with 2 bots on a Mac with about 810 processes, took 34–45 ms on Pumpkin 0.2.1 and 25–34 ms on 0.2.2. PumboTabasco therefore reads the memory from its tick task, outside the work of a tick, at most once a minute and only while a text shows it.

## Pumpkin 0.2.1: teleports into the nether

A teleport into the nether on Pumpkin 0.2.1 often never finishes on the server: the client gets the new world, but the server fires no `player-changed-world`, and `stop` then hangs on "Ending player tasks". In one server it happens to every teleport into the nether, in another to none. On 2026-11-12 the same happened in 5 of 6 runs of Pumpkin 0.2.1 without any plugin (four bots, two of them teleported into the nether 3 s or 12 s apart). Pumpkin 0.2.2 never showed it. Without the event PumboTabasco does not know the player changed world, so the names in its list stay missing until the next world change. The live checks join their bots first, wait 14 s (L5: 24 s) before the first teleport and use one world seed; a run that hangs is stopped by PID and repeated.

