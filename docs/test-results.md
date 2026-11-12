# Test results

Runs of PumboTabasco on a real Pumpkin, newest first within each section. The live checks (L0, L1, …) are the scripts in `tools/tabasco-live/scenarios/`; they run on `127.0.0.1` with offline bots and the client model of `tools/tabasco-live/mc.py`, which flags every packet a vanilla 26.3 client would disconnect on. Every run below also had no flagged packet, no `ERROR` line in the log and a `stop` that ended the server within 30 s, unless the row says otherwise.

## Live checks

| Date | Check | Pumpkin | Result | Notes |
| --- | --- | --- | --- | --- |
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
