# Name tags and the scoreboard

The name tags and the scoreboard of the [showcase](../../examples/showcase/README.md).

## Name tags

A name tag is a prefix, the nick and a suffix:

```toml
# nametags.toml
prefix = "{prefix}"
suffix = " <img:heart>%condition:health%"
color = "white"
```

- **Prefix and suffix** take everything: colors, gradients, images, conditions, animations.
- **The nick** takes one of the 16 named colors, the same for all players.
- **At most one change a second.** An animation faster than that shows its `rest` text here, and a moving gradient with a shorter step stands; an animation of `interval-ms = 1000` plays.
- **Placeholders** are those of the player under the tag: you see their ping, not yours.
- **`disabled-worlds`** turns name tags off in a world: `disabled-worlds = ["the_end"]`.

`%tabasco_health%` is the health in half hearts, 20 when full, read at most once a second. To ask for it less often:

```toml
# config.toml
[placeholders.refresh]
tabasco_health = 5000
```

## The scoreboard

A title over up to 15 lines. Each player gets their own values.

```toml
# scoreboard.toml
[[boards]]
when = ""
title = "<img:pepper> &#F28C28&lMy server"
lines = [
  "&8&m                            ",
  " %condition:badge% &f{name}",
  "",
  " &#FFC27A▸ &7Health <img:heart>%condition:health%",
  " &#FFC27A▸ &7Ping %condition:ping% &7ms",
  " &#FFC27A▸ &7Online for &f%tabasco_time_online%",
  "",
  " &#FFC27A▸ &7Players &f%tabasco_online%&8/&7%tabasco_max_players%",
  "&8&m                            ",
  "<font:minecraft:uniform>&8/ui toggle scoreboard</font>",
]
```

| Trick | How |
| --- | --- |
| A divider | spaces struck through: `"&8&m          "`; their number sets the width of the board |
| An empty line | `""` |
| A margin | start the line with a space |
| Small print | `<font:minecraft:uniform>` |
| The nick | `{name}`, the player who sees the board |

- The red numbers on the right are hidden.
- A line that changes updates alone. The board never flickers.
- Animations here are cheap: a board goes to one player.

## Boards by condition

A player sees the first board whose `when` holds. See [Conditions](conditions.md#by-world).

## Let players hide it

`/ui toggle scoreboard` hides the board for the player who types it, and shows it again. The choice is saved.
