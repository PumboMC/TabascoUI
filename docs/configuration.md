# Configuration

The files are in `plugins/data/tabasco/`, written in [TOML](https://toml.io). Edit them and run `/ui reload`.

- A reload applies all files or none. An error names the file and the key.
- Every text stands in quotes.
- Keys of the whole file go at the top, above the first `[table]`.
- A key with a colon goes in quotes: `"pumboperms_meta:rank" = 5000`.

The [guides](guides/README.md) show how to build a look, and the [showcase](../examples/showcase/README.md) is a full set of files to copy.

## Texts

Every text of every file takes the same pieces:

| Piece | Written as |
| --- | --- |
| Color and style codes | `&6`, `&l`, `&#f28c28` |
| Tags | `<red>`, `<#f28c28>`, `<bold>`, `<font:minecraft:uniform>` |
| Click | `<click:run_command:'/spawn'>`, `<click:open_url:'https://example.com'>` |
| Hover | `<hover:show_text:'text'>` |
| Placeholder | `%tabasco_ping%`, `%pumboperms_meta:title%` |
| Nick | `{name}` |
| Fallback | `%pumboperms_meta:title\|&7Guest%` |
| Image | `<img:coin>` |
| Animation | `%animation:<name>%` |
| Condition | `%condition:<name>%` |
| Gradient | `<gradient:#3fd0ff:#a855f7>…</gradient>` |
| Gradient that flows | `<gradient:#ff5740:#ffb540:#ff5740:flow=2s>…</gradient>` |
| Light that sweeps | `<gradient:#fff1d6:#f28c28:#f28c28:sweep=0.9s:every=2.7s>…</gradient>` |
| Style from a value | `<style:%pumboperms_meta:namecolor%>{name}</style>` |

- **`{name}`** is a nick. In names, name tags and chat it is the player of that name or line; in the header, footer, scoreboard and action bar the player who sees it. Such a text is made once for each player, like a text with a value of a player.
- **Values are text.** A value shows its `&` codes as colors. A tag in a value shows as written.
- **Rank texts are markup.** An admin writes the values of PumboPerms (`%pumboperms_*%`, `{prefix}`, `{suffix}`), so color tags, the decorations `<bold>`, `<italic>`, `<underlined>`, `<strikethrough>` and `<obfuscated>`, gradients, `<reset>` and images work in them too: a group prefix `<img:owner> ` shows the badge wherever `{prefix}` stands. Short forms such as `<b>`, clicks, hovers, fonts and every other tag show as written, and what a rank text opens ends with it.
- **Style from a value** takes the codes of the value, and from a rank text its color tags, decorations and one gradient: a meta `namecolor = "<gradient:#ff5740:#ffb540>"` writes the nick in a gradient. A gradient with `flow=` there moves; the reload does not warn about it, because the value comes while the server runs.
- **Hovers** take codes like any text: `<hover:show_text:'&7Click &fhere'>`. Write `&&` for a `&` that shows.
- **Values in quotes.** A value in the quoted text of a tag, such as `<hover:show_text:'Rank: %pumboperms_rank%'>`, may hold `'` and `\`. This holds for the quotes of the tag itself, not for those of a tag inside a hover text.
- **Fallback.** The text after `|` shows while the placeholder has no value.
- **Unanswered placeholders** stay as written, or are left out with `placeholders.unresolved = "hide"`.
- **Gradients** take two colors or more, also by name: `<gradient:red:gold:green>`. A number after the colors shifts the gradient, `<gradient:red:gold:0.5>`, and an animation may give the number. A gradient that cannot be read, like one with `flow=2` and no unit, is an error of the reload.
- **Moving gradients.** `flow=2s` moves the gradient along the text, one pass in 2 s. `sweep=0.9s` runs the first color through the text, run after run; with `every=2.7s` a run starts every 2.7 s and the text rests in the last color in between. Times are `900ms`, `0.9s` or `2s`; a pass has ten steps of at least 50 ms. A number before them still counts: `<gradient:red:gold:0.5:flow=2s>`. In chat a moving gradient stands, and above heads it stands while a step is shorter than a second.
- **A link** has to start with `http` or `https`. The reload warns about a tag a client would refuse.

## Placeholders

TabascoUI answers these itself:

| Placeholder | Value |
| --- | --- |
| `%tabasco_online%` | players on the server |
| `%tabasco_ping%` | ping of the player in ms |
| `%tabasco_world%` | `overworld`, `the_nether` or `the_end` |
| `%tabasco_world_online%` | players in that world |
| `%tabasco_tps%` | ticks per second |
| `%tabasco_mspt%` | milliseconds per tick |
| `%tabasco_machine_memory_used_mb%` | memory in use on the machine, in MB |
| `%tabasco_machine_memory_total_mb%` | memory of the machine, in MB |
| `%tabasco_pumpkin_version%` | the Pumpkin version |
| `%tabasco_uptime%` | uptime: `42s`, `4m 12s`, `3h 4m`, `2d 5h` |
| `%tabasco_time_online%` | how long the player has been online |
| `%tabasco_time_online_seconds%` | the same in seconds |
| `%tabasco_name%` | the nick of the player |
| `%tabasco_max_players%` | the most players the server takes |
| `%tabasco_health%` | health of the player in half hearts, `20` when full; read at most once a second |

Short forms for the values written most, the same values with shorter names:

| Short | Long |
| --- | --- |
| `{online}` | `%tabasco_online%` |
| `{ping}` | `%tabasco_ping%` |
| `{world}` | `%tabasco_world%` |
| `{rank}` | `%pumboperms_rank%` |
| `{group}` | `%pumboperms_group%` |
| `{prefix}`, `{suffix}` | `%pumboperms_prefix%`, `%pumboperms_suffix%` |

A short form without an answer, such as `{rank}` without PumboPerms, shows nothing. It takes no fallback; write the long form for `%pumboperms_rank|&7Guest%`.

`%pumboperms_*%` comes from PumboPerms and everything else from PumpkinPIE. The two memory placeholders need the permission `sys.info.ram`.

## config.toml

| Key | Default | What it does |
| --- | --- | --- |
| `language` | `"en"` | Language of the messages: `en` or `pl`. |
| `features.tablist` | `true` | The player list (`tablist.toml`). |
| `features.nametags` | `true` | Name tags (`nametags.toml`). |
| `features.scoreboard` | `true` | The scoreboard (`scoreboard.toml`). |
| `features.actionbar` | `false` | The action bar (`actionbar.toml`). |
| `features.chat` | `true` | Chat formats (`chat.toml`). Turn it off to leave chat to the server. |
| `placeholders.refresh-ms` | `1000` | How often values are asked again, in ms. At least 50. |
| `placeholders.refresh` | `tabasco_ping`, `pumboperms_prefix`, `pumboperms_suffix`, `pumboperms_weight`, `pumboperms_rank`, `pumboperms_group` at `5000` | The same for single placeholders. |
| `placeholders.global` | `[]` | Placeholders with one value for all players. |
| `placeholders.unresolved` | `"keep"` | An unanswered placeholder: `keep` shows it as written, `hide` leaves it out. |
| `resource-pack.url` | `""` | Address of the image pack. Empty: images are off. |
| `commands.aliases` | `["ui"]` | Short names of `/tabasco`. A change needs a server restart. |
| `advanced.max-ms-per-tick` | `2` | How long the plugin may work in one tick, in ms, from 1 to 10. The rest waits for the next tick. |
| `advanced.clean-stale-entries` | `false` | After a world change, takes the players of the old world out of the player list. |

`[advanced]` holds what most servers never change. `clean-stale-entries` works around a bug of Pumpkin: after a world change the list keeps showing the players of the old world.

## tablist.toml

| Key | Default | What it does |
| --- | --- | --- |
| `header` | two lines | Lines above the list. |
| `footer` | one line | Lines below the list. |
| `name` | `"{prefix}{name}"` | The name of each player. `{name}` is the nick, `{prefix}` and `{suffix}` the rank texts of PumboPerms. |
| `sort-by` | `"%pumboperms_weight%"` | A placeholder that orders the list: higher first, then by nick. |
| `disabled-worlds` | `[]` | Worlds that keep the list of the server: `"the_nether"`. |
| `designs` | none | Header and footer by condition. |

A design replaces `header` and `footer` for the players its condition holds for. The first one that holds wins.

| Key | What it does |
| --- | --- |
| `when` | A condition from `conditions.toml`, or [expressions in one line](#expressions-in-when). Empty: always. |
| `header` | Lines above the list. |
| `footer` | Lines below the list. |

```toml
[[designs]]
when = "slow"
header = ["&cYour connection is slow"]
footer = ["&7Ping: &f%tabasco_ping% ms"]
```

- `name` goes to every player with each change. Keep animations and fast placeholders out of it; the reload warns.

## nametags.toml

| Key | Default | What it does |
| --- | --- | --- |
| `prefix` | `"{prefix}"` | Text before the nick. |
| `suffix` | `"{suffix}"` | Text after the nick. |
| `color` | `"white"` | Color of the nick. |
| `disabled-worlds` | `[]` | Worlds without name tags of TabascoUI. |

- Colors: `black`, `dark_blue`, `dark_green`, `dark_aqua`, `dark_red`, `dark_purple`, `gold`, `gray`, `dark_gray`, `blue`, `green`, `aqua`, `red`, `light_purple`, `yellow`, `white`.
- A name tag changes at most once a second. An animation faster than that shows its `rest` text there, and a moving gradient with a shorter step stands.

## scoreboard.toml

| Key | Default | What it does |
| --- | --- | --- |
| `disabled-worlds` | `[]` | Worlds without the scoreboard. |
| `boards` | one board | The boards. A player sees the first one whose `when` holds. |

| Key | What it does |
| --- | --- |
| `when` | A condition from `conditions.toml`, or [expressions in one line](#expressions-in-when). Empty: always. |
| `title` | The text above the lines. |
| `lines` | Up to 15 texts. `""` is an empty line. |

```toml
[[boards]]
when = "slow"
title = "&cLag"
lines = ["&7Ping: &f%tabasco_ping% ms"]

[[boards]]
title = "&6&lMy server"
lines = ["&7Rank: &f{prefix}", "", "&7Online: &f%tabasco_online%"]
```

## actionbar.toml

Needs `features.actionbar = true`.

| Key | Default | What it does |
| --- | --- | --- |
| `bars` | one bar | The lines. A player sees the first one whose `when` holds. |

| Key | What it does |
| --- | --- |
| `when` | A condition from `conditions.toml`, or [expressions in one line](#expressions-in-when). Empty: always. |
| `text` | The line. Empty: no action bar. |

```toml
[[bars]]
text = "<img:heart> <#fffffe>%tabasco_online% online"
```

- The text goes out exactly as written, so a shader can find it by its color.
- Players hide it with `/ui toggle actionbar`.

## chat.toml

On by default (`features.chat`). Keep one plugin that formats chat, or players get every line twice.

| Key | Default | What it does |
| --- | --- | --- |
| `link-style` | `"<white><underlined>"` | The look of a link players can click. |
| `formats` | one format | The formats. A message goes out in the first one whose `when` holds for the sender. |
| `mentions` | a table | How a mention looks. |

A format:

| Key | What it does |
| --- | --- |
| `when` | A condition from `conditions.toml`, or [expressions in one line](#expressions-in-when). Empty: always. |
| `format` | The line as one text. `{name}` is the nick, `{message}` the message, `{prefix}` and `{suffix}` the rank texts. |
| `parts` | The line in parts, in place of `format`. |

A part:

| Key | What it does |
| --- | --- |
| `text` | The text of the part. Its colors and tags end with it. |
| `hover` | A text shown over the part, or a list of lines. |
| `suggest` | A click writes this into the chat box. |
| `run` | A click runs this command. |
| `copy` | A click copies this. |
| `url` | A click opens this address. |
| `insert` | A shift-click writes this into the chat box. |

- A part takes one of `suggest`, `run`, `copy` and `url`.
- `{message}` stands only in the `text` of a part without a hover, a click or `insert`.

```toml
[[formats]]
when = "vip"
format = "&6[VIP] &f{name}&7: &f{message}"

[[formats]]
parts = [
  { text = "{prefix}", hover = ["&f%pumboperms_rank%", "&7Weight &f%pumboperms_weight%"], copy = "{name}" },
  { text = "&f{name}", hover = "&7Click to write to {name}", suggest = "/msg {name} ", insert = "{name}" },
  { text = " &8» &7{message}" },
]
```

`[mentions]`:

| Key | Default | What it does |
| --- | --- | --- |
| `highlight` | `"&e"` | Colors the mentioned player sees `@nick` in. `""` turns mentions off. |
| `others` | `""` | Colors everyone else sees it in. `""`: the color of the message. |
| `suggestions` | `false` | `@` offers the nicks of the players online in the chat box. |

### Chat permissions

A message is text: tags a player writes show as written.

| Permission | Who has it | What it gives |
| --- | --- | --- |
| `tabasco:chat.mention` | every player | mentions with `@nick` |
| `tabasco:chat.color` | nobody until you give it | color codes: `&c`, `&#f28c28` |
| `tabasco:chat.format` | nobody until you give it | style codes: `&l`, `&o`, `&n`, `&m`, `&k` |
| `tabasco:chat.link` | nobody until you give it | links others can click |

With PumboPerms: `/pp group vip permission set tabasco:chat.color`. A new permission works from the second message.

## animations.toml

Each table is an animation. Use it as `%animation:<name>%`.

| Key | Default | What it does |
| --- | --- | --- |
| `interval-ms` | `1000`, `250` with `scroll` | How long one frame shows, in ms. At least 50. |
| `frames` | none | The texts, shown in turn. |
| `pause-ms` | `0` | How long `rest` shows after the last frame, in ms, before the first frame comes again. |
| `rest` | the first frame | The text while the animation stands: in its pause, in chat and above heads. |
| `scroll` | none | In place of `frames`: a plain text that moves through a window, one character a frame. |
| `width` | none | The width of the window of `scroll`, in characters, from 1 to 256. |
| `gap` | `2` | Spaces between the end of the scrolled text and its start. |

- `{1..9}` in a frame makes one frame for each number. `{9..1}` counts down, `{01..12}` keeps the zeros. One range in a frame, at most 256 numbers.
- A `scroll` text takes no codes, tags or placeholders; color it where it shows, like `&e%animation:news%`.

Where an animation plays:

| Place | What shows |
| --- | --- |
| Names in the list, header, footer, scoreboard, action bar | every frame |
| Name tags | every frame from `interval-ms = 1000`; a faster animation shows `rest` |
| Chat | `rest`: a line stays as it was sent |

```toml
[welcome]
interval-ms = 400
frames = ["&6Welcome", "&eWelcome", "&fWelcome"]

[shine]
interval-ms = 80
frames = ["<img:shine{1..9}>"]
pause-ms = 2000
rest = "<img:badge>"

[news]
scroll = "Vote daily for keys"
width = 11
```

## conditions.toml

Each table is a condition. Use it as `%condition:<name>%`, or by its name in `when`.

| Key | Default | What it does |
| --- | --- | --- |
| `conditions` | none | Expressions about values and permissions, at least one. |
| `type` | `"AND"` | `AND`: every expression has to hold. `OR`: one of them. |
| `true` | `"true"` | The text while the condition holds. |
| `false` | `"false"` | The text while it does not. |

```toml
[slow]
conditions = ["%tabasco_ping%>=150"]
true = "&cslow"
false = "&afast"
```

- Without `true` and `false` a condition shows the words `true` and `false`. `false = ""` shows nothing.
- AND and OR together: an expression asks for another condition by the text it shows, like `"%condition:slow%=slow"` for the one above, or `"%condition:<name>%=true"` for a condition without texts of its own.

| Expression | Holds when |
| --- | --- |
| `%a%>=10`, `>`, `<=`, `<` | both sides are numbers and the comparison is true |
| `%a%=text`, `%a%!=text` | the texts are the same, or not |
| `%a%=`, `%a%!=` | the value is empty, or not |
| `%a%<-text`, `%a%!<-text` | the left side contains the right side, or not |
| `%a%\|-text`, `%a%!\|-text` | the left side starts with the right side, or not |
| `%a%-\|text`, `%a%!-\|text` | the left side ends with the right side, or not |
| `%a% contains text`, `starts`, `ends`, `!contains`, `!starts`, `!ends` | the same in words, with a space on each side |
| `permission:<node>`, `!permission:<node>` | the player has the permission, or not |

- Spaces around a sign are optional: `%tabasco_ping% >= 150` is the same expression.
- Both sides are compared without colors. Capitals count.
- `%a%<-5` asks whether the value contains `5`. A number below −5 is `%a% < -5`, with the space.

### More outcomes

Three outcomes as a chain, `false` showing the next condition:

```toml
[ping]
conditions = ["%tabasco_ping%<80"]
true = "&a%tabasco_ping%"
false = "%condition:ping_slow%"

[ping_slow]
conditions = ["%tabasco_ping%<200"]
true = "&e%tabasco_ping%"
false = "&c%tabasco_ping%"
```

The same in one table, with cases checked from the top:

```toml
[ping]
cases = [
  { if = "%tabasco_ping%<80", show = "&a%tabasco_ping%" },
  { if = "%tabasco_ping%<200", show = "&e%tabasco_ping%" },
]
else = "&c%tabasco_ping%"
```

| Key | What it does |
| --- | --- |
| `cases` | In place of `conditions`, `type`, `true` and `false`: cases checked from the top. |
| `if` | The expression of a case, or a list of them that all have to hold. |
| `show` | The text while its case is the first one that holds. |
| `else` | The text while no case holds. Empty by default. |

- A table takes the keys of one of the two forms. Keys of both are an error of the reload.
- In `when` a condition with cases holds while one of its cases does.

### Expressions in `when`

A `when` takes the name of a condition, or expressions in one line: `;` between expressions that all have to hold, `|` between expressions of which one has to.

```toml
# scoreboard.toml
[[boards]]
when = "%tabasco_world%=the_nether;%tabasco_ping%<100"
title = "&cNether"
lines = ["&7Players here: &f%tabasco_world_online%"]
```

- A line takes `;` or `|`, not both. A condition of `conditions.toml` joins both.
- The `|` of `|-` and `-|`, and one inside a placeholder, belongs to its expression.

## Images

`<img:coin>` shows `images/coin.png`. Players get the images through a resource pack:

1. Put PNG files with transparency into `images/`. At most 256 pixels each way. Names: lower case letters, digits and `_ . -`.
2. Put the address of the pack into `resource-pack.url` and run `/ui reload`.
3. Run `/ui pack`. It writes `pack/tabasco.zip` and prints three keys.
4. Upload the file to the address.
5. Set the three keys under `[resource_pack.java]` in `pumpkin.toml` and restart the server.

- After every change in `images/`, do steps 3 to 5 again.
- Each image keeps its character in `pack/glyphs.json`, so a new image moves no other one: a player with the old pack misses only the new image. A removed image keeps its character until you delete the file; then the images are numbered from the start.
- A server with its own resource pack copies `pack/files/` into it instead.
- An image name that is not in `images/` is an error of the reload. In a rank text it shows nothing, and the log names it once.

## Export and import

- `/ui export` writes every config file to `export/tabasco-<date>-<time>.json`.
- `/ui import <file>` reads a file from `import/`. It checks the whole file first; a file with an error changes nothing.
- The old files go to `backup/<date>-<time>/`.
- Images are not in the file, their characters are: an import writes them to `pack/glyphs.json`, so one pack fits both servers. Copy `images/` along and run `/ui pack`.

## Messages

The messages of the plugin are in `lang/en.toml` and `lang/pl.toml`; `language` picks the file.

```toml
prefix = "&#7cc0ffSkyBlock &8» "
command-no-permission = "&cYou can't do that here."
```

- Every line of a panel of `/ui` starts with the `[UI]` tag; a reply of one line starts with a dot, like a message to a player.
- `prefix` stands before a message to a player about their own screen. `""` (the default) puts a dot there.
- `{0}`, `{1}` are the values of a message and `{nl}` starts a new line.
- `""` turns a message off.
