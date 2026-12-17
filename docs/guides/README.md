# Guides

Short recipes for a look of your own. Every example comes from the [showcase](../../examples/showcase/README.md), a full set of files you can copy.

| Guide | What you build |
| --- | --- |
| [Rank badges](rank-badges.md) | your own images, and a badge for each rank |
| [Animations](animations.md) | animated titles, gradients that flow, a light that sweeps, scrolling texts |
| [Conditions](conditions.md) | another look by world, rank, health or time online |
| [Nicks](nicks.md) | a color or a gradient for each player |
| [Name tags and the scoreboard](nametags-and-scoreboard.md) | health with a heart, ping in colors, a board layout |
| [Chat](chat.md) | a line in parts with hovers and clicks, mentions and links |
| [A GUI with a shader](shader-gui.md) | advanced: backgrounds drawn by a shader, Minecraft 26.4 and 26.3 |

## How you work

1. Edit a file in `plugins/data/tabasco/`.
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
| Placeholders | `%tabasco_ping%`, `%pumboperms_rank%` |
| A fallback | `%pumboperms_meta:title\|&7Guest%` |
| Slots | `{name}`, `{prefix}`, `{suffix}`, `{message}` |
| Images | `<img:coin>` |
| Animations | `%animation:title%` |
| Conditions | `%condition:ping%` |
| Gradients | `<gradient:#3FD0FF:#A855F7>…</gradient>` |
| A gradient that flows | `<gradient:#FF5740:#FFB540:#FF5740:flow=2s>…</gradient>` |
| A style from a value | `<style:%pumboperms_meta:namecolor%>…</style>` |

Three rules:

- **A value is text.** Tags in it show as written. Only the rank texts of PumboPerms (`{prefix}`, `{suffix}`, `%pumboperms_*%`) bring their colors, gradients and images, because an admin writes them.
- **A color ends with its piece.** To color a value, put it inside the colored piece: `true = "&c%tabasco_health%"`.
- **Some places stand still.** A chat line shows the `rest` text of each animation, and a name tag does so for an animation faster than a second. Gradients that move stand there too.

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
| `<red>` or `<img:coin>` as written | The tag came from a value of another plugin. Write tags in your files, or in a rank text of PumboPerms. |
| Nothing in place of an image in a prefix | `images/` has no such file. The log names it once. |
| An animation that stands still in a name tag | It is faster than a second, so the tag shows its `rest`. Use `interval-ms = 1000`. |
