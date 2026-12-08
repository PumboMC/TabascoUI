# Guides

Short recipes for a look of your own. Every example comes from the [showcase](../../examples/showcase/README.md), a full set of files you can copy.

| Guide | What you build |
| --- | --- |
| [Rank badges](rank-badges.md) | your own images, and a badge for each rank |
| [Animations](animations.md) | animated titles, moving gradients, scrolling texts |
| [Conditions](conditions.md) | another look by world, rank, health or time online |
| [Nicks](nicks.md) | gradients over nicks, a color for each player |
| [Name tags and the scoreboard](nametags-and-scoreboard.md) | health with a heart, ping in colors, a board layout |
| [Chat](chat.md) | formats, hovers, clicks, mentions and links |
| [A GUI with a shader](shader-gui.md) | advanced: backgrounds drawn by a shader, Minecraft 26.3 only |

## How you work

1. Edit a file in `plugins/data/pumbotabasco/`.
2. Run `/ui reload`.
3. If it names an error, nothing changed. Fix that file and key.

Try a text before you save it:

```
/ui parse Steve &7Ping: %condition:ping% &7ms
```

## The pieces of a text

| Piece | Written as |
| --- | --- |
| Color and style codes | `&6`, `&l`, `&#F28C28` |
| Tags | `<red>`, `<bold>`, `<hover:show_text:'…'>` |
| Placeholders | `%pumbotabasco_ping%`, `%pumboperms_rank%` |
| A fallback | `%pumboperms_meta:title\|&7Guest%` |
| Slots | `{name}`, `{prefix}`, `{suffix}`, `{message}` |
| Images | `<img:coin>` |
| Animations | `%animation:title%` |
| Conditions | `%condition:ping%` |
| Gradients | `<gradient:#3FD0FF:#A855F7>…</gradient>` |
| A style from a value | `<style:%pumboperms_meta:namecolor%>…</style>` |

Three rules:

- **A value is text.** Tags, images and animations never come out of a placeholder. Write them in your files.
- **A color ends with its piece.** To color a value, put it inside the colored piece: `yes = "&c%player_health%"`.
- **Inside a tag, colors are tags.** In a hover write `<gray>`, not `&7`.

## Cost

- **Header, footer, scoreboard**: drawn for one player. Animations there are cheap.
- **Names and name tags**: every change goes to everyone, so animations there cost the most.

`/ui cpu` shows what waits.

## When something looks wrong

| You see | What to do |
| --- | --- |
| An empty box in place of an image | The player has no pack or an old one. Check the three keys in `pumpkin.toml`. |
| Nothing in place of an image | `resource-pack.url` in `config.toml` is empty. |
| The wrong image | Run `/ui pack` again and update the file and its `sha1`. |
| `%something%` as written | Nobody answers it. Check the spelling with `/ui parse`. |
| `<red>` or `<img:coin>` as written | The tag came from a value. Write tags in your files. |
| `&7` as written in a hover | Write `<gray>` there. |
| `{name}` as written | This text has no such slot. Use `%player_name%` of PumpkinPIE. |
| An animation that stands still in a name tag | Name tags change at most once a second. Use `interval-ms = 1000`. |
