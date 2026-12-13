# Conditions

A condition looks at the values and permissions of a player and gives one text or another. Write it in `conditions.toml`. It has two uses:

- **In a text**: `%condition:<name>%` shows its `true` or its `false` text.
- **As a switch**: `when = "<name>"` picks a header, a scoreboard, an action bar or a chat format.

```toml
# conditions.toml
[slow]
conditions = ["%tabasco_ping%>=150"]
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
| `true` | the text while the condition holds; the word `true` without it |
| `false` | the text while it does not; the word `false` without it |

## Expressions

| Written as | Holds when |
| --- | --- |
| `%tabasco_ping%>=150` | the left side is a number of at least 150; also `>`, `<=`, `<` |
| `%tabasco_world%=the_nether` | both sides are the same text; `!=` for not the same |
| `%pumboperms_meta:title%=` | the value is empty; `%pumboperms_meta:title%!=` for not empty |
| `%pumboperms_groups%<-vip` | the left side contains the right side; `!<-` for does not |
| `%tabasco_name%\|-Admin_` | the left side starts with the right side; `!\|-` for does not |
| `%tabasco_name%-\|_YT` | the left side ends with the right side; `!-\|` for does not |
| `%tabasco_world% contains nether` | the same in words: `contains`, `starts`, `ends`, `!contains`, `!starts`, `!ends` |
| `permission:myserver:vip` | the player has the permission; `!permission:…` for has not |

- Spaces around a sign are optional. A word needs a space on each side.
- Both sides are compared without colors. Capitals count.

## By world

`%tabasco_world%` is `overworld`, `the_nether` or `the_end`. A `when` takes expressions in one line too:

```toml
# tablist.toml
[[designs]]
when = "%tabasco_world%=the_nether"
header = ["<gradient:#FFB030:#E03020><bold>The Nether</bold></gradient>"]
footer = ["&#FF5A1F&oCareful, it is hot."]
```

```toml
# scoreboard.toml
[[boards]]
when = "%tabasco_world%=the_nether"
title = "&c&lNether"
lines = ["&7Players here: &f%tabasco_world_online%"]

[[boards]]
when = ""
title = "&6&lMy server"
lines = ["&7Online: &f%tabasco_online%"]
```

- `;` stands between expressions that all have to hold, `|` between expressions of which one has to: `when = "%tabasco_world%=the_end|%tabasco_world%=the_nether"`.
- The first one that holds wins. Put the special cases on top and `when = ""` last.
- Chat formats in `chat.toml` and bars in `actionbar.toml` take `when` the same way.

## By rank

```toml
# conditions.toml
[is_vip]
conditions = ["%pumboperms_group%=vip"]

[vip_and_up]
conditions = ["permission:myserver:vip"]
```

- `is_vip` holds for the main group `vip` only.
- `vip_and_up` holds for every group that has the permission: `/pp group vip permission set myserver:vip`.
- A new rank shows within 5 seconds.

## At low health

`%tabasco_health%` is the health in half hearts: 20 is full.

```toml
# conditions.toml
[health]
conditions = ["%tabasco_health%<=6"]
true = "&c&l%tabasco_health%"
false = "&f%tabasco_health%"
```

```toml
# scoreboard.toml
[[boards]]
lines = [" &7Health <img:heart>%condition:health%"]
```

## In the first minute

```toml
# scoreboard.toml, above the main board
[[boards]]
when = "%tabasco_time_online_seconds%<60"
title = "&6&lWelcome!"
lines = [" &7Hold &fTab&7 for the list", " &7Type &f@nick&7 to mention"]
```

## Three outcomes

Cases, checked from the top, give one condition more outcomes:

```toml
# conditions.toml
[ping]
cases = [
  { if = "%tabasco_ping%<80", show = "&#5BE37D%tabasco_ping%" },
  { if = "%tabasco_ping%<200", show = "&#FFD54F%tabasco_ping%" },
]
else = "&#FF5A4F%tabasco_ping%"
```

`&7Ping %condition:ping% &7ms` shows the ping in green, yellow or red.

- The first case whose `if` holds shows its `show`. `else` shows when none does.
- `if` takes one expression, or a list of them that all have to hold.
- A chain works too: `false = "%condition:ping_slow%"` hands over to a second condition.

## AND and OR together

A condition can ask for another one:

```toml
# conditions.toml
[staff]
type = "OR"
conditions = ["permission:tabasco:reload", "permission:minecraft:command.kick"]

[staff_in_nether]
conditions = ["%condition:staff%=true", "%tabasco_world%=the_nether"]
```

## Good to know

- In a name, a name tag and a chat format, a condition is about the player the text is about.
- An outcome may show an animation, an image or another condition.
- A condition that shows itself is an error of the reload.
- `/ui parse Steve %condition:ping%` shows the outcome for Steve.
