# Name tags and the scoreboard

This page builds the name tags and the scoreboard of the [showcase](../../examples/showcase/README.md): a badge before the nick, a heart with the health after it, and a board with the ping in colors.

## Name tags

A name tag has three parts: a prefix, the nick, a suffix.

```toml
# nametags.toml
prefix = "%condition:badge_tag% "
suffix = " <img:heart>%condition:health%"
color = "white"
```

Above a head this reads: the badge of the rank, the nick, a heart and the health.

### The heart and the health

`<img:heart>` is `images/heart.png`, a heart of 8 by 8 pixels. A new data folder gets one as an example, and the showcase has its own; [Rank badges](rank-badges.md) explains images and the pack.

`%player_health%` comes from PumpkinPIE and counts half hearts, so full health is 20. The condition gives it a color:

```toml
# conditions.toml
[health]
all = ["%player_health% <= 6"]
yes = "&c&l%player_health%"
no = "&f%player_health%"
```

For hearts in place of half hearts there is no placeholder; show the number as it is, or leave the number out and color the heart by a condition with two images, `<img:heart>` and `<img:heart_low>`.

The health in a name tag is asked every second, and each change goes to every player who sees the tag. The reload warns about it. On a big server ask less often:

```toml
# config.toml
[placeholders.refresh]
player_health = 5000
```

### The ping above a head

```toml
suffix = " %condition:ping% &7ms"
```

with `[ping]` from the [conditions guide](conditions.md#three-colors-for-one-number). In a name tag the placeholders are those of the player under the tag: you see his ping, not yours.

### What a name tag can and cannot do

- **The prefix and the suffix take everything**: colors, gradients, images, conditions, animations.
- **The nick takes one color**, one of the 16 named ones, the same for all players: `color = "white"`. The game draws the nick in the color of its team. A gradient or a color for a single player is not possible there. Put the rank into the prefix.
- **A name tag changes at most once a second** on each client. Write animations for it with `interval-ms = 1000`:

  ```toml
  # animations.toml: the badge is brighter for one second in five
  [badge_tag_owner]
  interval-ms = 1000
  frames = ["<img:owner>", "<img:owner>", "<img:owner>", "<img:owner>", "<img:owner_bright>"]
  ```

- **`disabled-worlds`** switches the name tags of PumboTabasco off in a world: `disabled-worlds = ["the_end"]`.
- A player whom another plugin or `/team` puts into a team shows that team. He is back in his own name tag within 5 seconds after he leaves it.

## The scoreboard

A board is a title over up to 15 lines. Each player gets his own, with his own values.

```toml
# scoreboard.toml
[[boards]]
when = ""
title = "<img:pepper> &#F28C28&lMy server"
lines = [
  "&8&m                            ",
  " %condition:badge% &f%player_name%",
  "",
  " &#FFC27A▸ &7Health <img:heart>%condition:health%",
  " &#FFC27A▸ &7Ping %condition:ping% &7ms",
  " &#FFC27A▸ &7Online for &f%pumbotabasco_time_online%",
  "",
  " &#FFC27A▸ &7Players &f%pumbotabasco_online%&8/&7%server_max_players%",
  "&8&m                            ",
  "<font:minecraft:uniform>&8/ui toggle scoreboard</font>",
]
```

How the layout is made:

- **Divider lines.** `&m` strikes text through. A struck-through row of spaces is a line across the board: `"&8&m                            "`. The number of spaces sets the width of the whole board, since the board is as wide as its widest line.
- **Empty lines.** `""` is an empty line. Use as many as you like; PumboTabasco keeps them apart.
- **A margin.** Lines that start with a space stand a little away from the edge.
- **A marker.** `▸` in an accent color before each row. Other characters work the same way: `•`, `»`.
- **Small print.** `<font:minecraft:uniform>` is the thin font of the game, good for a hint in the last line.
- **Values in white, labels in gray.** `&7Ping` then the value in its color.
- **No numbers on the right.** PumboTabasco hides the red score numbers.
- **The nick.** The scoreboard has no `{name}`; `%player_name%` of PumpkinPIE gives the nick.

Every placeholder on a board is about the player who looks at it.

### The title

The title takes an image, an animation or a gradient like any text:

```toml
title = "%animation:pepper% %animation:title%"
```

In the showcase a small pepper hops next to a title with a light running over it; both are in the [animations guide](animations.md). Animations on the scoreboard are cheap: a board goes to one player.

### Boards by condition

A player sees the first board whose `when` holds. The showcase has four: the nether, the end, the first minute, and the main one. See [Conditions](conditions.md#another-look-in-the-nether-and-in-the-end).

A line that changes is updated alone; the board never flickers.

### Let players hide it

`/ui toggle scoreboard` hides the board for the player who types it, and shows it again. The choice lasts across restarts. Tell players about it on the board itself, as the last line above does, or make it a click in chat: see [Chat](chat.md#clicks).

## The player list goes with them

The same pieces build `name` in `tablist.toml`:

```toml
name = "%condition:badge% %condition:nick%%condition:crown%"
sort-by = "%pumboperms_weight%"
```

Players stand in the order of the weight of their rank, then by nick. The ping bars at the right of each name follow the real ping; you do not set them.
