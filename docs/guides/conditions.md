# Conditions

A condition looks at the values and permissions of a player and gives one text or another. Write it in `conditions.toml`. It has two uses:

- **In a text**: `%condition:<name>%` shows its `yes` or its `no` text.
- **As a switch**: `when = "<name>"` picks a header, a scoreboard or a chat format.

```toml
# conditions.toml
[slow]
all = ["%pumbotabasco_ping% >= 150"]
yes = "&cslow"
no = "&afast"
```

```toml
# tablist.toml
footer = ["&7Your connection is %condition:slow%"]
```

| Key | What it does |
| --- | --- |
| `all` | expressions that all have to hold |
| `any` | expressions of which one has to hold |
| `yes` | the text while the condition holds; may be left out |
| `no` | the text while it does not; may be left out |

## Expressions

| Written as | Holds when |
| --- | --- |
| `%pumbotabasco_ping% >= 150` | the left side is a number of at least 150; also `>`, `<=`, `<` |
| `%pumbotabasco_world% = the_nether` | both sides are the same text; `!=` for not the same |
| `%pumboperms_groups% <- vip` | the left side contains the right side; `!<-` for does not |
| `%player_name% \|- Admin_` | the left side starts with the right side; `!\|-` for does not |
| `%player_name% -\| _YT` | the left side ends with the right side; `!-\|` for does not |
| `permission:myserver:vip` | the player has the permission; `!permission:…` for has not |

Both sides are compared without colors. Capitals count.

## By world

`%pumbotabasco_world%` is `overworld`, `the_nether` or `the_end`.

```toml
# conditions.toml
[in_nether]
all = ["%pumbotabasco_world% = the_nether"]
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
lines = ["&7Players here: &f%pumbotabasco_world_online%"]

[[boards]]
when = ""
title = "&6&lMy server"
lines = ["&7Online: &f%pumbotabasco_online%"]
```

- The first one that holds wins. Put the special cases on top and `when = ""` last.
- Chat formats in `chat.toml` take `when` the same way.

## By rank

```toml
# conditions.toml
[is_vip]
all = ["%pumboperms_group% = vip"]

[vip_and_up]
all = ["permission:myserver:vip"]
```

- `is_vip` holds for the main group `vip` only.
- `vip_and_up` holds for every group that has the permission: `/pp group vip permission set myserver:vip`.
- A new rank shows within 5 seconds.

## At low health

`%player_health%` comes from PumpkinPIE. 20 is full health.

```toml
# conditions.toml
[health]
all = ["%player_health% <= 6"]
yes = "&c&l%player_health%"
no = "&f%player_health%"
```

```toml
# scoreboard.toml
lines = [" &7Health <img:heart>%condition:health%"]
```

## In the first minute

`%pumbotabasco_time_online%` reads `42s`, `4m 12s`, `3h 4m` or `2d 5h`. In the first minute it has no `m`, `h` or `d`:

```toml
# conditions.toml
[newcomer]
all = ["%pumbotabasco_time_online% !<- m", "%pumbotabasco_time_online% !<- h", "%pumbotabasco_time_online% !<- d"]
```

```toml
# scoreboard.toml, above the main board
[[boards]]
when = "newcomer"
title = "&6&lWelcome!"
lines = [" &7Hold &fTab&7 for the list", " &7Type &f@nick&7 to mention"]
```

## Three outcomes

Let `no` hand over to a second condition:

```toml
# conditions.toml
[ping]
all = ["%pumbotabasco_ping% < 80"]
yes = "&#5BE37D%pumbotabasco_ping%"
no = "%condition:ping_slow%"

[ping_slow]
all = ["%pumbotabasco_ping% < 200"]
yes = "&#FFD54F%pumbotabasco_ping%"
no = "&#FF5A4F%pumbotabasco_ping%"
```

`&7Ping %condition:ping% &7ms` shows the ping in green, yellow or red.

## Good to know

- In a name, a name tag and a chat format, a condition is about the player the text is about.
- An outcome may show an animation, an image or another condition.
- A condition that shows itself is an error of the reload.
- `/ui parse Steve %condition:ping%` shows the outcome for Steve.
