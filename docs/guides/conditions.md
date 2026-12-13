# Conditions

A condition looks at the values and permissions of a player and gives one text or another. Write it in `conditions.toml`. It has two uses:

- **In a text**: `%condition:<name>%` shows its `true` or its `false` text.
- **As a switch**: `when = "<name>"` picks a header, a scoreboard or a chat format.

```toml
# conditions.toml
[slow]
conditions = ["%tabasco_ping% >= 150"]
true = "&cslow"
false = "&afast"
```

```toml
# tablist.toml
footer = ["&7Your connection is %condition:slow%"]
```

| Key | What it does |
| --- | --- |
| `conditions` | the expressions |
| `type` | `AND`: every expression has to hold (the default); `OR`: one of them |
| `true` | the text while the condition holds; `true` without it |
| `false` | the text while it does not; `false` without it |

## Expressions

| Written as | Holds when |
| --- | --- |
| `%tabasco_ping% >= 150` | the left side is a number of at least 150; also `>`, `<=`, `<` |
| `%tabasco_world% = the_nether` | both sides are the same text; `!=` for not the same |
| `%pumboperms_groups% <- vip` | the left side contains the right side; `!<-` for does not |
| `%player_name% \|- Admin_` | the left side starts with the right side; `!\|-` for does not |
| `%player_name% -\| _YT` | the left side ends with the right side; `!-\|` for does not |
| `permission:myserver:vip` | the player has the permission; `!permission:…` for has not |

Both sides are compared without colors. Capitals count.

## By world

`%tabasco_world%` is `overworld`, `the_nether` or `the_end`.

```toml
# conditions.toml
[in_nether]
conditions = ["%tabasco_world% = the_nether"]
```

```toml
# tablist.toml
[[designs]]
when = "in_nether"
header = ["<gradient:#FFB030:#E03020><bold>The Nether</bold></gradient>"]
footer = ["&#FF5A1F&oCareful, it is hot."]
```

```toml
# scoreboard.toml
[[boards]]
when = "in_nether"
title = "&c&lNether"
lines = ["&7Players here: &f%tabasco_world_online%"]

[[boards]]
when = ""
title = "&6&lMy server"
lines = ["&7Online: &f%tabasco_online%"]
```

- The first one that holds wins. Put the special cases on top and `when = ""` last.
- Chat formats in `chat.toml` take `when` the same way.

## By rank

```toml
# conditions.toml
[is_vip]
conditions = ["%pumboperms_group% = vip"]

[vip_and_up]
conditions = ["permission:myserver:vip"]
```

- `is_vip` holds for the main group `vip` only.
- `vip_and_up` holds for every group that has the permission: `/pp group vip permission set myserver:vip`.
- A new rank shows within 5 seconds.

## At low health

`%player_health%` comes from PumpkinPIE. 20 is full health.

```toml
# conditions.toml
[health]
conditions = ["%player_health% <= 6"]
true = "&c&l%player_health%"
false = "&f%player_health%"
```

```toml
# scoreboard.toml
lines = [" &7Health <img:heart>%condition:health%"]
```

## In the first minute

`%tabasco_time_online%` reads `42s`, `4m 12s`, `3h 4m` or `2d 5h`. In the first minute it has no `m`, `h` or `d`:

```toml
# conditions.toml
[newcomer]
conditions = ["%tabasco_time_online% !<- m", "%tabasco_time_online% !<- h", "%tabasco_time_online% !<- d"]
```

```toml
# scoreboard.toml, above the main board
[[boards]]
when = "newcomer"
title = "&6&lWelcome!"
lines = [" &7Hold &fTab&7 for the list", " &7Type &f@nick&7 to mention"]
```

## Three outcomes

Let `false` hand over to a second condition:

```toml
# conditions.toml
[ping]
conditions = ["%tabasco_ping% < 80"]
true = "&#5BE37D%tabasco_ping%"
false = "%condition:ping_slow%"

[ping_slow]
conditions = ["%tabasco_ping% < 200"]
true = "&#FFD54F%tabasco_ping%"
false = "&#FF5A4F%tabasco_ping%"
```

`&7Ping %condition:ping% &7ms` shows the ping in green, yellow or red.

## Good to know

- In a name, a name tag and a chat format, a condition is about the player the text is about.
- An outcome may show an animation, an image or another condition.
- A condition that shows itself is an error of the reload.
- `/ui parse Steve %condition:ping%` shows the outcome for Steve.
