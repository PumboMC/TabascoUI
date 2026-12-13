# Features

What TabascoUI does. Each part has its own file: see [Configuration](configuration.md).

## Player list

- **Header and footer** with colors, hovers, clicks and placeholders.
- **Designs by condition**: another header and footer for staff, for a world, for a slow connection.
- **Names with the rank**: the prefix from PumboPerms before the nick, with its badge image, colors and gradients.
- **Order by rank**: higher weight first, then by nick.
- **Ping bars** that follow the real ping.
- **Names after a world change**: Pumpkin 0.2.1 and 0.2.2 lose them, TabascoUI sends them again within a second.

## Name tags

- **Prefix and suffix** above heads, with everything a text takes.
- **Nick color**: one of the 16 named colors.
- **Other teams stay**: `/team` and other plugins keep working.
- **At most one change a second** for each name tag; a faster animation shows its `rest` text there.

## Scoreboard

- **A title and up to 15 lines**, with the values of the player who looks.
- **Boards by condition**.
- **No flicker**: only the changed line updates.
- **Players hide it** with `/ui toggle scoreboard`.

## Action bar

Off by default: `features.actionbar = true`.

- **A line above the hotbar that stays**.
- **Lines by condition**.
- **Made for a HUD**: a shader of your resource pack can move it anywhere.
- **Players hide it** with `/ui toggle actionbar`.

## Chat

On by default. Turn it off with `features.chat = false`.

- **A format per rank or condition**, in parts with a hover and a click of their own.
- **Colors, styles and links by permission**.
- **Mentions** with `@nick`.
- **Works next to PumboAuth, PumboFilter and PumboBans**.

## In every text

| Piece | Written as |
| --- | --- |
| Animations | `%animation:<name>%` |
| Conditions | `%condition:<name>%` |
| Gradients | `<gradient:#3fd0ff:#a855f7>…</gradient>` |
| Gradients that move | `flow=2s`, `sweep=0.9s:every=2.7s` |
| Images | `<img:name>` |
| The nick | `{name}` |
| Placeholders, with a fallback | `%pumboperms_rank\|Guest%` |

- **Own placeholders**: players online, the player limit, ping, world, health, nick, time online, TPS, MSPT, uptime, memory. No other plugin needed.
- **Ranks from PumboPerms**, with the images, colors and gradients of their texts. The placeholders of other plugins come from PumpkinPIE. Both are optional.
- **Animations** rest between runs, make a frame for each number of a range and scroll a text through a window.
- **Conditions** join expressions with AND or OR and show a text for true and for false; `cases` gives one condition more outcomes. A `when` takes expressions in one line too.
- **No raw placeholders**: a text shows once all its values have an answer.

## More

- **`/ui reload`** applies all files or none.
- **`/ui export` and `/ui import`** move a whole configuration in one file.
- **Images keep their characters**: a new image moves no other, so a player with an older pack misses only the new one.
- **A work budget per tick** keeps the server smooth; `/ui cpu` shows it.
- **Worlds of their own**: `disabled-worlds` keeps a world as the server sends it.
- **Bedrock players** get chat and the action bar. The rest stays as the server sends it. Not tested with a Bedrock client yet.
