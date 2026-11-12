# PumboTabasco and other plugins

What PumboTabasco asks other plugins for, and what it holds on a client, for authors of plugins next to it.

## Values of placeholders

Every value comes by the name written in a text:

| Namespace | Asked from | When that plugin is not there |
| --- | --- | --- |
| `pumbotabasco_*` | PumboTabasco itself, without a message | – |
| `pumboperms_*` | PumboPerms, through its own IPC | PumpkinPIE, where PumboPerms registers itself |
| any other | PumpkinPIE | the placeholder stays as written |

Without both, texts still work and every placeholder stays as written (`placeholders.unresolved = "hide"` leaves it out).

### PumboPerms

PumboTabasco sends `{"op":"hello"}` to `pumboperms` one second after it starts, every 10 seconds while PumboPerms is missing, and before its first `fill`. It uses PumboPerms when the answer has `"protocol": 1` and `fill` in `ops`; anything else is one warning in the log, and the keys go through PumpkinPIE until `/pt reload`.

All keys of one player whose time has come go in one message, joined by U+0001:

```json
{"op":"fill","uuid":"…","world":"world","text":"%pumboperms_prefix%\u0001%pumboperms_weight%"}
```

`world` is `world.get-name()` of the player. The answer is split by the same character; a key that comes back unchanged counts as unresolved, and another number of parts than keys fails the whole player. PumboPerms decides what the keys mean, so a new placeholder of PumboPerms works without a new release of PumboTabasco.

| Answer | What PumboTabasco does |
| --- | --- |
| an IPC error `PumboPerms is busy` | asks again after one second; a text waits instead of showing the placeholder |
| `{"ok":false,"error":"proxy-rules",…}` (behind a proxy, before the data of the player arrived) | the same |
| five such answers in a row | the last value stays, or the placeholder is unresolved; then it is asked every 30 seconds |
| any other error | the last value stays; without one the placeholder is unresolved |
| no plugin | `hello` again every 10 seconds; the keys go through PumpkinPIE meanwhile |

While PumboPerms answers, `pumboperms_*` never goes to PumpkinPIE, not even after an error. The keys a tick asks are refreshed every 5 seconds by default (`placeholders.refresh` in `config.toml`), so a new rank shows within 5 seconds.

### PumpkinPIE

PumboTabasco sends `{"op":"ping"}` to `PumpkinPIE` with the first question or one second after it starts, and every 10 seconds while it is missing; protocol 0 is the one it speaks. Values go in `set_placeholders_batch`, one line per placeholder and player, so a value is never read as part of the text of an admin and the limit of extension calls per line never matters. A line longer than 32 KiB is never sent. An answer with another number of results than lines fails the batch; a line that comes back as it was sent is unresolved. A namespace with no value for any player in three batches in a row is asked again only every 30 seconds, until `/pt reload`.

### `%pumbotabasco_*%` for other plugins

While PumpkinPIE answers, PumboTabasco registers the namespace `pumbotabasco` with it every 30 seconds, never cached, so a PumpkinPIE loaded again gets it back. Any plugin that asks PumpkinPIE gets the own placeholders of PumboTabasco (the list is in `docs/configuration.md`): PumpkinPIE sends `on_request` and PumboTabasco answers from what it knows, without asking anyone. It declines (`{"ok":true,"on_request":{}}`) an unknown name, a name with an argument, a value of a player without a viewer or for a viewer who is not online, and the memory of the machine before its first reading; the tick task reads the memory after such a question, so the next one gets it.

## Messages to PumboTabasco

The IPC name is `pumbotabasco`. An answer only reads what PumboTabasco knows: it never sends anything to a client and never asks another plugin, so it is safe from inside a handler of yours.

```json
-> {"op":"hello"}
<- {"ok":true,"plugin":"PumboTabasco","version":"0.1.0-beta","protocol":1,"ops":["hello"]}
```

Any other `op` gets `{"ok":false,"error":"unsupported op"}`.

## What PumboTabasco holds on a client

- The player list: header, footer, the name and the order of each entry, and the ping bars, while `features.tablist` is on. A world in `disabled-worlds` of `tablist.toml` keeps what the server sends.
- On the scoreboard of each player: teams whose names start with `tb_` and objectives `tb_sb`, `tb_sb2`, … They belong to PumboTabasco. Another plugin should not add players to its own teams on the scoreboard of a player, and should not reset that scoreboard; after such a reset `/pt resync <player>` sends everything again.
