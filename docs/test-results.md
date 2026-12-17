# Test results

Runs of TabascoUI on a real Pumpkin, newest first within each section. The live checks (L0, L1, …) are the scripts in `tools/tabasco-live/scenarios/`; they run on `127.0.0.1` with offline bots and the client model of `tools/tabasco-live/mc.py`, which flags every packet a vanilla client would disconnect on (26.4). Every run below also had no flagged packet, no `ERROR` line in the log and a `stop` that ended the server within 30 s, unless the row says otherwise.

## Live checks

| Date | Check | Pumpkin | Result | Notes |
| --- | --- | --- | --- | --- |
| 2026-12-17 | L0, L1, L4, L5, L5d, L9, L10, L13, L14, L15s, L16, L20, L21, L22 (the nether and the end) | 0.3.0 | 5/5, 12/12, 25/25, 23/23, 7/7, 17/17, 22/22, 20/20, 12/12, 13/13, 13/13, 18/18, 28/28, 26/26 and 26/26 | The build of the first release (`wasm32-wasip3`, 3 164 626 B, sha256 `04d8af0d…`), with PumboPerms 1.1.0 built for plugin API 0.2 in L9 and L21. L4: a broken `advanced.max-ms-per-tick` is named at the reload and at a restart, and the last good set runs. L5d: with `advanced.clean-stale-entries = true` in `config.toml` the stale entries leave the list 3.08 s after the world change; the removal for a client that stopped reading took 13 µs. L13: the bot gets the image pack, whose range now ends at format 104.0, with the printed address and SHA-1. L1: `tick gap max` 54–63 ms for 60 s. |
| 2026-12-16 | L0, L1, L4, L5, L5d, L9, L10, L13, L14, L15s, L16, L20, L21, L22 (the nether and the end) | 0.3.0 | 5/5, 12/12, 25/25, 23/23, 7/7, 17/17, 22/22, 20/20, 12/12, 13/13, 13/13, 18/18, 28/28, 26/26 and 26/26 | The build for plugin API 0.2 (`wasm32-wasip3`, 3 148 127 B, sha256 `0672c9a0…`), with PumboPerms 1.1.0 built for plugin API 0.2 in L9 and L21. Every bot stayed, no call into the plugin found it busy, no trap. L1: `tick gap max` 54–81 ms for 60 s. L5: names reach a player who arrives in a world within 1.02 s of a teleport and of a respawn; `plugin unload` takes header and names off the bots and `plugin load` of a copy in the server folder brings them back; Pumpkin 0.3.0 keeps the commands of the plugin after the unload and says so in the log. L5d: the stale entries leave the list 3.1 s after the world change; the removal for a client that stopped reading took 53 µs, because Pumpkin 0.3.0 only queues the packet. L9: after `team leave` and `team empty` of the console the bots are back in their name tag teams within 0.7–4.95 s. L21: the rank texts of PumboPerms with their images in the list, the name tags and chat. L22: the same 26 checks with the world change into the nether and into the end. Pumpkin 0.3.0 sends the entry of an arriving player without his display name and with latency 0, so the three workarounds stay. The checks now give bots in the nether a place above its roof and the server `allow_flight = true`: 0.3.0 hurts a player inside a block, and a bot at y = 120 in the nether died after about 15 s. L6, L6p, L7, L15, L-W1 and L-W2 did not run: PumpkinPIE, PumboFilter, PumboBans and PumboBridge are still on plugin API 0.1; neither did L19 and T1–T10 (the measurement plugin, also on API 0.1) nor L-P1 and L-P2 (`loadgen` does not speak protocol 778 yet). |

## Load

`tools/tabasco-perf` runs the core with many players and without a server, natively, and CI holds it to the limits below on every push (`cargo run -p tabasco-perf --release -- check`). The players join one a tick, 20 a second, and stay; a stand-in answers the placeholders, and the loop gives the core its time like the driver does. The limits are about four times what a Mac measured on 2026-11-13; those for memory and renders are closer, because these numbers do not depend on the machine.

| Load | Limit | 2026-11-13 | 2026-12-11 |
| --- | --- | --- | --- |
| The shipped files, 1000 players, no budget | memory at most 40 MB | 23.5 MB | 32.1 MB |
| | the core in the steady state at most 20 ms a second | 4.9–5.8 ms | 3.5 ms |
| | one more player joins, with the ticks until nothing waits: at most 15 ms | 3.2–3.8 ms | 2.3 ms |
| | he leaves, the same way: at most 8 ms | 1.7–2.2 ms | 1.3 ms |
| The shipped files, 1000 players, 2 ms a tick, 10 µs a server call | the longest join handler at most 5 ms | 1.3–1.4 ms | 0.42–0.47 ms |
| | the longest tick at most 5 ms | 0.9 ms | 0.40–0.41 ms |
| The showcase, 300 players, no budget | renders at most 9,000 a second | 6,880 | 5,750 |
| | the core in the steady state at most 300 ms a second | 77 ms | 51 ms |
| | memory at most 60 MB | 23–26 MB | 27.6 MB |

On 2026-12-11 the showcase has new files, and the stand-in answers the placeholders they ask: a badge in every prefix, a crown for the admins, one nick in a hundred in a gradient that flows. With the stand-in of 2026-11-13 the same build measured 30.6 MB for the shipped files and 26.1 MB for the showcase. Of the rise for the shipped files since 2026-11-13, 6.0 MB comes from chat, which they have turned on since then: the line of every player is kept rendered before he writes.

Before the work on load of 2026-11-13 the same loads measured 560 MB, 16 ms a second and 71 ms for one more join with the shipped files, and 1,060 ms a second with 19,200 renders a second for the showcase.

At each release the live checks L-P1 and L-P2 put the plugin under the load of bots on a real Pumpkin. Their bots come from `loadgen` of PumboProx, so they run by hand and not in CI ([live checks](../tools/tabasco-live/README.md)); a run while the load average of the machine is above its number of cores is repeated.

| Check | Load | Limits |
| --- | --- | --- |
| L-P1 | 300 bots join a server with the shipped files, 20 a second, and the same bots a server without the plugin | every bot joins and none leaves; nothing waits within 60 s of the last join; the work of the plugin until then at most 3.5 s and its longest run at most 25 ms; `tick gap max` at most 200 ms; the plugin adds at most 300 MB to the server |
| L-P2 | 100 bots on a server with the showcase, without PumboPerms and PumpkinPIE; a window of 20 s from 10 s after the last join | every bot joins and none leaves; the work of the plugin at most 75 ms a second; its tick task runs at least 18 times a second; its longest run since the start at most 50 ms; `tick gap max` in the window at most 100 ms |
