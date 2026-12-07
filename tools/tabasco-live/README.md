# Live checks

Tools that run PumboTabasco on a real Pumpkin with bots and read what the clients get.

| File | What it is |
| --- | --- |
| `live.py` | runs one Pumpkin in its own folder on `127.0.0.1` (ports 25701–25789), writes `pumpkin.toml` with telemetry off before the first start (on for the load checks), shows the debug lines of plugins, stops it with `stop` and by PID after 30 s |
| `mc.py` | a recording client for Minecraft 26.3 (protocol 777, offline mode) with a model of a vanilla client that flags every packet the client would disconnect on |
| `packets-777.txt` | the packet ids of protocol 777 that `mc.py` reads |
| `stall.py` | a bot that stops reading its socket, and the measurement of what that does to a plugin |
| `scenarios/lX.py` | the live checks L0, L1, … of the build plan |
| `probe/` | `tabtest`, the measurement plugin of the live tests T1–T10, and its scenarios |

Every check runs on Pumpkin 0.2.1 and 0.2.2. Name the binaries in the environment and build the plugin first:

```sh
plugins/pumbo-tabasco-pumpkin/build.sh
export PUMPKIN_0_2_1=/path/to/pumpkin-0.2.1 PUMPKIN_0_2_2=/path/to/pumpkin-0.2.2
python3 tools/tabasco-live/scenarios/l1.py 0.2.1 25703
python3 tools/tabasco-live/scenarios/l1.py 0.2.2 25704
```

A scenario prints one line per check and ends with exit code 0 when all of them hold. The servers live in `$TMPDIR/tabasco-live/<scenario>-<version>` (a third argument names another folder); `console.log` there is the whole log. `TABASCO_WASM` runs another plugin file, an older build for instance.

Common conditions of every check: no packet flagged by the client model, no `ERROR` line in the log, `stop` ends the server within 30 s. When `stop` does not end it, the run is written down, the server is stopped by PID and the run is repeated.

The load checks L-P1 (`lp1.py`, 300 bots with the shipped files) and L-P2 (`lp2.py`, 100 bots with the showcase) hold the plugin to limits of time and memory at each release; [the test results](../../docs/test-results.md#load) list them. Their bots come from `loadgen`, the bot generator of PumboProx, which is not in this repository: name its binary in `LOADGEN`. These bots only stay online and have no client model. The two checks keep the telemetry of Pumpkin on, like the servers whose load they stand for. Their limits hold on a machine without other heavy work: a run while the load average is above the number of cores is repeated.

```sh
LOADGEN=/path/to/loadgen python3 tools/tabasco-live/scenarios/lp1.py 0.2.2 25706
```

A teleport into another world while Pumpkin 0.2.1 still generates chunks, around the start or around bots that just joined, can hang it (T7). Scenarios join their bots first and teleport no earlier than 14 s after the start (`Server.settle`); every run uses the same world seed.

## Measurement plugin

For every new Pumpkin release the tests T1–T10 run first, with the measurement plugin, before the checks of PumboTabasco:

```sh
cargo build --release --target wasm32-wasip2 --manifest-path tools/tabasco-live/probe/Cargo.toml
python3 tools/tabasco-live/probe/scenarios/tests.py t1 0.2.1 25705
```

`tests.py` runs `t1`–`t8`, `cfgpack.py` the resource pack from `pumpkin.toml` (T9), `perms.py` the messages of PumboPerms (T10), `stall.py` the calls that wait for a client. Scenarios with PumpkinPIE or PumboPerms take their files from `PUMPKIN_PIE_WASM` and `PUMBOPERMS_WASM`. `scenarios/l15.py` takes PumboAuth, PumboFilter and PumboBans from `PUMBOAUTH_WASM`, `PUMBOFILTER_WASM` and `PUMBOBANS_WASM`.
