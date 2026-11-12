# Conditions

A condition looks at values and permissions of a player and gives one text or another. You write it once in `conditions.toml` and use it in two ways:

- **in a text**, as `%condition:<name>%`: it shows its `yes` text or its `no` text;
- **as a switch**, by its name in `when`: a whole header, a whole scoreboard or a chat format for the players it holds for.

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

A condition with both `all` and `any` holds when everything in `all` holds and at least one of `any`.

## Expressions

An expression compares two texts, or asks for a permission.

| Written as | Holds when |
| --- | --- |
| `%pumbotabasco_ping% >= 150` | the left side is a number of at least 150; also `>`, `<=`, `<` |
| `%pumbotabasco_world% = the_nether` | both sides are the same text; `!=` for not the same |
| `%pumboperms_groups% <- vip` | the left side contains the right side; `!<-` for does not contain |
| `%player_name% \|- Admin_` | the left side starts with the right side; `!\|-` for does not |
| `%player_name% -\| _YT` | the left side ends with the right side; `!-\|` for does not |
| `permission:myserver:vip` | the player has the permission; `!permission:…` for has not |

Both sides are compared the way a player reads them: without colors and without spaces around. Capitals count. A side that is no number never holds in `>=`, `>`, `<=` and `<`.

## Another look in the nether and in the end

`%pumbotabasco_world%` is the world of the player: `overworld`, `the_nether` or `the_end`.

```toml
# conditions.toml
[in_nether]
all = ["%pumbotabasco_world% = the_nether"]

[in_end]
all = ["%pumbotabasco_world% = the_end"]
```

These two have no texts. They are switches for `when`.

**The player list.** A design replaces the header and the footer while its condition holds:

```toml
# tablist.toml, below the keys of the whole file
[[designs]]
when = "in_nether"
header = ["<gradient:#FFB030:#E03020><bold>The Nether</bold></gradient>", "&7Players down here: &f%pumbotabasco_world_online%"]
footer = ["&#FF5A1F&oCareful, it is hot."]

[[designs]]
when = "in_end"
header = ["<gradient:#E0C0FF:#8A5CFF><bold>The End</bold></gradient>"]
footer = ["&d&oMind the void."]
```

**The scoreboard.** A player sees the first board whose condition holds:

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

**Chat.** A message goes out in the first format whose condition holds for the sender:

```toml
# chat.toml
[[formats]]
when = "in_nether"
format = "&c[Nether] &f{name}&7: &f{message}"

[[formats]]
when = ""
format = "&f{name}&7: &f{message}"
```

The order decides. The first one that holds wins, so put the special cases on top and the one with `when = ""` last. Without a last one that always holds, a player for whom nothing holds sees the plain header and footer, no scoreboard, or the chat line of the server.

The change comes by itself when the player walks through the portal.

## For a rank

By the group of PumboPerms:

```toml
[is_vip]
all = ["%pumboperms_group% = vip"]
```

That holds for players whose main group is `vip`, not for the ranks above it. For "this rank and everyone above", ask for a permission that the higher groups inherit:

```toml
[vip_and_up]
all = ["permission:myserver:vip"]
```

```
/pp group vip permission set myserver:vip
```

The showcase shows TPS and MSPT in the footer to staff only: to players who may reload PumboTabasco or kick.

```toml
# conditions.toml
[staff_stats]
any = ["permission:pumbotabasco:reload", "permission:minecraft:command.kick"]
yes = "  &8•  &7TPS &f%pumbotabasco_tps%  &8•  &7MSPT &f%pumbotabasco_mspt%"
```

```toml
# tablist.toml
footer = ["&7Ping %pumbotabasco_ping% ms%condition:staff_stats%"]
```

There is no `no`, so everyone else sees nothing in that place.

PumboTabasco asks the server for a permission every 5 seconds, so a new rank shows within 5 seconds.

## At low health

`%player_health%` comes from PumpkinPIE. It counts half hearts: 20 is full health, 6 is three hearts.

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

The number is white, and red and bold at three hearts and below. The value stands inside each outcome, because the color of an outcome ends with it.

A whole board for low health:

```toml
# conditions.toml
[low_health]
all = ["%player_health% <= 6"]
```

```toml
# scoreboard.toml, above the other boards
[[boards]]
when = "low_health"
title = "&4&lLow health!"
lines = ["<img:heart>&c&l%player_health%", "", "&7Eat something"]
```

## In the first minute

`%pumbotabasco_time_online%` is how long the player has been online, written as `42s`, `4m 12s`, `3h 4m` or `2d 5h`. In the first minute it has no `m`, no `h` and no `d`:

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

After a minute the board gives way to the next one that holds. For the first hour, leave out the line with `m`.

## Three colors for one number

One condition has two outcomes. For three, let `no` hand over to a second condition:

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

`&7Ping %condition:ping% &7ms` now shows the ping in green below 80, in yellow below 200 and in red from there on. The same chain picks the [badge of a rank](rank-badges.md#a-badge-for-each-rank).

## Good to know

- A text with a condition waits until every value of the condition has an answer, so nobody sees the wrong outcome at the join.
- An outcome may show an animation, an image or another condition. An expression may compare the text of another condition: `%condition:slow% = slow`.
- In a name, a name tag and a chat format, a condition is about the player the text is about, not about the one who looks.
- A condition that shows itself, also through another one, is an error of the reload.
- `/pt parse Steve %condition:ping%` shows the outcome for Steve.
