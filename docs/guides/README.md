# Guides

These pages show how to build a look of your own with PumboTabasco, step by step. The [configuration page](../configuration.md) lists every key; the guides show how the keys work together.

The examples come from one working set of files, the [showcase](../../examples/showcase/README.md). You can copy it whole and change it, or take single pieces from the guides.

| Guide | What you build |
| --- | --- |
| [Rank badges](rank-badges.md) | your own PNG images in texts, and a badge for each rank |
| [Animations](animations.md) | animated titles, scrolling texts, moving gradients, badges made of several images |
| [Conditions](conditions.md) | another look in the nether and in the end, for a rank, at low health, in the first minute |
| [Nicks](nicks.md) | gradients over nicks, and a color each player gets with one command |
| [Name tags and the scoreboard](nametags-and-scoreboard.md) | health with a heart, the ping in colors, the layout of the showcase |
| [Chat](chat.md) | the format of a line, hovers, clicks, mentions and links |
| [A GUI of your own with a shader](shader-gui.md) | advanced: backgrounds drawn by a shader, for players on 26.3 only |

## How you work

1. Change a text in a file in `plugins/data/pumbotabasco/`.
2. Run `/ui reload`. The new texts show at once, without a restart.
3. If the reload names an error, nothing changed: fix the file and key it names and reload again.

`/ui parse <player> <text>` shows a text the way that player sees it, before you put it into a file:

```
/ui parse Steve &7Ping: %condition:ping% &7ms
```

It fills in placeholders, shows the frame of an animation at that moment and the outcome of a condition for that player, and lists the placeholders nobody answered. It shows a text without its images.

## The pieces

Every text of every file is built from the same pieces. You can put any of them into any text: a header line, a name, a name tag, a scoreboard line, a chat format, a frame of an animation, an outcome of a condition.

| Piece | Written as | What it is |
| --- | --- | --- |
| Color and style codes | `&6`, `&l`, `&#F28C28` | a color or a style from here to the next code |
| Tags | `<red>`, `<bold>`, `<font:minecraft:uniform>`, `<hover:show_text:'…'>` | the same and more, with an end: `</bold>` |
| Placeholders | `%pumbotabasco_ping%`, `%pumboperms_rank%` | a value of the player, asked again and again |
| A fallback | `%pumboperms_meta:title\|&7Guest%` | the text after `\|` shows while the placeholder has no value |
| Slots | `{name}`, `{prefix}`, `{suffix}`, `{message}` | the nick, the rank texts of PumboPerms, the chat message; each file says which ones it has |
| Images | `<img:coin>` | the file `images/coin.png` |
| Animations | `%animation:title%` | texts shown in turn, from `animations.toml` |
| Conditions | `%condition:ping%` | one text or another, from `conditions.toml` |
| Gradients | `<gradient:#3FD0FF:#A855F7>…</gradient>` | colors that run along the text |
| A style from a value | `<style:%pumboperms_meta:namecolor%>…</style>` | the colors and decorations of a value over your text |

Three rules save time:

- **A value is text.** What a placeholder brings shows its `&` codes as colors, and nothing else: a `<` in a value is a plain character. So a tag, an image or an animation never comes out of a placeholder. They are written in your files.
- **A color ends with its piece.** The color of a value, of a frame or of an outcome stays inside it. To color a value, put the value inside the colored piece: `yes = "&c%player_health%"`, not `yes = "&c"` followed by the value.
- **Inside a tag, colors are tags.** In `<hover:show_text:'…'>` write `<gray>`, not `&7`. The reload warns about a code inside a tag.

## What costs what

The header, the footer and the scoreboard are drawn for one player. An animation there costs one small update for each player who sees it.

The name of a player in the list and his name tag are the same for everyone who sees him. Each change goes to all of them, so with 100 players one new frame in every name is 100 times 100 updates. The reload warns when such a text changes more often than every 5 seconds, and a name tag changes at most once a second on a client whatever you write. PumboTabasco never lets this slow the server: it works for at most `performance.max-ms-per-tick` in a tick and lets name tags fall behind first. `/ui cpu` shows what waits.

So put the fast animations into the header, the footer and the scoreboard, and keep names and name tags calm on a big server.

## When something looks wrong

| You see | Why | What to do |
| --- | --- | --- |
| An empty box where an image should be | the player has no pack, or an old one | check the three keys in `pumpkin.toml`, the file at the address and its `sha1`; the player has to accept the pack |
| Nothing where an image should be | `resource-pack.url` in `config.toml` is empty | put the address there and reload |
| The wrong image | `images/` changed after the last `/ui pack` | run `/ui pack`, host the new file, set the new `sha1`, restart |
| `%something%` as written | nobody answers this placeholder | check the spelling with `/ui parse`; a placeholder of PumpkinPIE needs PumpkinPIE |
| `<red>` or `<img:coin>` as written | the tag came from a value, or the client would refuse it | write tags in your files; read the warning of the reload |
| `&7` as written inside a hover | a code inside a tag | write `<gray>` there |
| `{name}` as written | this text has no such slot | the scoreboard, the header and the footer have no `{name}`; use `%player_name%` of PumpkinPIE |
| An animation that does not move in a name tag | name tags change at most once a second | use an interval of 1000 ms or more there |
| A text that does not show at all | a value in it has no answer yet | wait a second; then check with `/ui parse` |
