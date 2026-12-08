# Configuration

The files live in `plugins/data/pumbotabasco/` and are written in [TOML](https://toml.io). Change them and run `/ui reload`. A reload applies all files or none: an error names the file and the key, and the running configuration stays. A key PumboTabasco does not know is a warning in the log.

This page lists every key. The [guides](guides/README.md) show how to build a look with them, and the [showcase](../examples/showcase/README.md) is a whole set of files to copy.

Three rules of TOML matter here:

- Every text stands in quotes. `&` codes, `#`, `%` and `{` need no escaping. A text with a backslash goes in single quotes (`'…'`).
- A key written under a `[table]` belongs to that table. Keys of the whole file stay at the top, before the first table; the log hints at it when you put one below.
- A key with a colon goes in quotes: `"pumboperms_meta:rank" = 5000`.

At the start, a file with an error gives way to the last set of files that worked (`config.last-good/`). Without one, the feature of the broken file stays off until `/ui reload`.

## Texts

Texts take `&` color codes (`&6`, `&l`, `&#f28c28`) and tags: `<red>`, `<#f28c28>`, `<bold>`, `<font:minecraft:uniform>`, `<click:run_command:'/spawn'>`, `<click:open_url:'https://example.com'>`, `<hover:show_text:'text'>` and more. A tag a client would refuse stays as written, and the reload warns about it with the file and the key: a link that is not `http` or `https`, `open_file`, a command with control characters, a font name with capitals.

Placeholders are written `%namespace_key%` or `%namespace_key:argument%`. Values never bring tags of their own: a value shows its `&` codes as colors and every `<` as text.

`%namespace_key|fallback%` shows the fallback when the placeholder has no value: when its value is empty or nobody answers it. `%pumbotabasco_tps|?%`, `%pumboperms_meta:title|&7Guest%`, and `%namespace_key|%` for nothing at all. A fallback is text like the rest, with codes, tags and `{name}`, but without `%`; the first `|` starts it. The log and `/ui parse` still name a placeholder nobody answers.

A meta key that neither the player nor his groups have in PumboPerms (`%pumboperms_meta:<key>%`) is empty. Any other placeholder nobody answers, a typo for example, stays as written so you see it, or is left out with `placeholders.unresolved = "hide"`.

### A style from a value

`<style:%placeholder%>…</style>` gives the text up to `</style>` the colors and decorations of a value. With the meta `namecolor` of PumboPerms set to `&#3fd0ff&l`, `<style:%pumboperms_meta:namecolor%>{name}</style>` shows the nick in that color, bold. Only the `&` codes of the value count, those in force at its end; its text does not show, and a value never brings a click, a hover or a font. A fallback counts the same way: `<style:%pumboperms_meta:namecolor|&f%>` gives white to players without the meta. Without `</style>` the style lasts to the end of the text.

### Gradients

`<gradient:#3fd0ff:#a855f7>…</gradient>` colors the characters between the tags from the first color to the last. More colors may stand between them, and colors may have names: `<gradient:red:gold:green>`. A gradient covers whatever stands between the tags once the text is filled in, values and `{name}` too: `<gradient:#3fd0ff:#a855f7>{prefix}{name}</gradient>`. Inside a gradient other colors do not show; bold and the other decorations do, those of `<style:…>` too, and images keep their own colors. `<reset>` ends a gradient, and a gradient with fewer than two colors stays as written.

A number after the colors moves the gradient along the text: `0` is the gradient as written, `1` the same gradient backwards, `2` as written again. An animation can give the number, and the gradient moves:

```toml
# animations.toml
[shimmer]
interval-ms = 250
frames = ["0", "0.2", "0.4", "0.6", "0.8", "1", "1.2", "1.4", "1.6", "1.8"]
```

`<gradient:#3fd0ff:#a855f7:%animation:shimmer%>{name}</gradient>`

Every character of a gradient gets a color of its own, so the text a client gets grows. A text that would pass 8 KiB that way shows each gradient in its first color. A name in the player list or above a head that changes more often than every 5 seconds gets a warning at the reload, a moving gradient too.

## Own placeholders

PumboTabasco answers these itself, without PumpkinPIE and without a message to another plugin:

| Placeholder | Value |
| --- | --- |
| `%pumbotabasco_online%` | How many players are on the server. |
| `%pumbotabasco_ping%` | The ping of the player in milliseconds. PumboTabasco reads every ping every 5 seconds; before the first reading it is 0. |
| `%pumbotabasco_world%` | The world of the player: `overworld`, `the_nether`, `the_end`. |
| `%pumbotabasco_world_online%` | How many players are in that world. |
| `%pumbotabasco_tps%` | Ticks per second, at most 20, with one decimal. |
| `%pumbotabasco_mspt%` | Milliseconds a tick takes on average, with one decimal. |
| `%pumbotabasco_machine_memory_used_mb%` | Memory in use on the whole machine, in MB: every program on it, not the server alone. In a container, the numbers of the host. |
| `%pumbotabasco_machine_memory_total_mb%` | The memory of the whole machine, in MB. |
| `%pumbotabasco_pumpkin_version%` | The Pumpkin version, `0.2.1+26.3-26.51`. |
| `%pumbotabasco_uptime%` | How long PumboTabasco has been running: the uptime of the server when the plugin starts with it. `42s`, `4m 12s`, `3h 4m`, `2d 5h`. |
| `%pumbotabasco_time_online%` | How long the player has been online, in the same form. A player who was online before the plugin loaded counts from the load. |

The shipped files show the players online and the ping with these two, so they work without PumpkinPIE.

Pumpkin reads the memory by looking at every process of the machine, which takes it tens of milliseconds, so PumboTabasco reads it at most once a minute and only while a text shows it. The two memory placeholders need the permission `sys.info.ram` (see the installation).

## Images

`<img:name>` in any text shows the image `images/name.png` of the data folder: `<img:coin>` is `images/coin.png`. Players see images through a resource pack that PumboTabasco builds:

1. Put PNG files with transparency (RGBA) into `images/`, at most 256 pixels each way. A name takes lower case letters, digits and `_ . -`. An image is as tall as its file; one taller than 9 pixels reaches into the lines around it, and `/ui pack` warns about it.
2. Put the address where you will host the pack into `resource-pack.url` and run `/ui reload`.
3. Run `/ui pack`. It writes `pack/pumbotabasco.zip`, and the same files loose in `pack/files/`, and prints the three keys of `[resource_pack.java]` for `pumpkin.toml`: `enabled = true`, `url` and `sha1`.
4. Put `pack/pumbotabasco.zip` at the address, set the three keys in `pumpkin.toml` in place of the ones there, and restart the server. Pumpkin offers the pack to every player who joins.

Each image is a character of the font `pumbotabasco:img`, given in the order of the names, so a new or removed image moves the others: after any change in `images/`, run `/ui pack`, put the new file at the address and set the new `sha1` before the next restart. A server with a resource pack of its own copies `pack/files/` into it instead. With `force = true` in `[resource_pack.java]` the server kicks a player who declines the pack; PumboTabasco cannot tell who declined it.

The first start writes `images/` with a `README.txt` and an example, `heart.png` (`<img:heart>`), and `pack/` with a `README.txt` about what `/ui pack` writes there. The example goes into the pack like your own images, so delete it when you do not need it. An example you deleted, a whole folder too, does not come back, and a folder that is already there gets no example.

An empty `resource-pack.url` turns images off: `<img:name>` shows nothing. A name that is not in `images/` is an error with its file and key, also without an address. `/ui parse` shows a text without its images.

## Export and import

`/ui export` writes the running configuration to one JSON file, `export/pumbotabasco-<date>-<time>.json` (the time in UTC). It holds every config file as a tree of its keys (`files`), the JSON schema of each file with the description and the default of every key (`schema`), and the name and SHA-1 of each image (`images`). The images themselves are not in it: copy `images/` along, and run `/ui pack` on the other server.

To bring such a file in, put it into `import/` and run `/ui import <file>`; `.json` may be left out. PumboTabasco checks the whole file first, like a reload, against the images now in `images/`:

- A file with an error changes nothing, and the reply names the file and the key.
- Otherwise the config files go to `backup/<date>-<time>/` as they are, and the files of the document take their place: keys in alphabetical order, each under its description. Comments you wrote yourself are only in the backup.
- A config file the document lacks gets its shipped template.
- The new files are read like `/ui reload`: players get only what changed.

A document of another plugin, of another format or with a file PumboTabasco does not know is refused.

## config.toml

| Key | Default | What it does |
| --- | --- | --- |
| `language` | `"en"` | The language of messages: `en` or `pl`. Their texts are in `lang/en.toml` and `lang/pl.toml`, see [Messages](#messages). |
| `features.tablist` | `true` | Header, footer, names and order in the player list (`tablist.toml`). |
| `features.nametags` | `true` | Prefix, suffix and the color of the nick above heads (`nametags.toml`). |
| `features.scoreboard` | `true` | The scoreboard on the right of the screen (`scoreboard.toml`). |
| `features.actionbar` | `false` | A line above the hotbar that stays on the screen (`actionbar.toml`). |
| `features.chat` | `false` | The format of chat lines (`chat.toml`). Off in the shipped file: with it on, PumboTabasco sends every chat line itself. |
| `placeholders.refresh-ms` | `1000` | How often a value is asked again, in milliseconds; at least 50. |
| `placeholders.global` | `[]` | Placeholders with one value for all players, next to every `server_*`. |
| `placeholders.unresolved` | `"keep"` | A placeholder nobody answers and without a fallback: `keep` shows it as written, `hide` leaves it out. |
| `placeholders.refresh` | `player_ping`, `pumboperms_prefix`, `pumboperms_suffix`, `pumboperms_weight` at `5000` | How often single placeholders are asked again, in milliseconds. |
| `resource-pack.url` | `""` | Where you host `pack/pumbotabasco.zip`, the pack of the images. Empty: images show nothing. See [Images](#images). |
| `performance.max-ms-per-tick` | `2` | Work per tick in milliseconds, from 1 to 10; the rest waits for the next tick. `/ui cpu` shows where the time goes. |
| `commands.aliases` | `["ui"]` | Short names of `/pumbotabasco`. Change the list or clear it; `/pumbotabasco` always works. A name is lowercase letters and digits; one with other characters, `pumbotabasco` itself, a name given twice and a name of a command of Pumpkin or of another Pumbo plugin are left out with a warning. Pumpkin does not tell which commands other plugins registered, so do not use their names here. A change applies after a server restart: until then `/ui reload` keeps the commands of the start and says so in a warning. |

Switching `features.tablist` off and reloading gives every player the list the server sends.

## tablist.toml

| Key | Default | What it does |
| --- | --- | --- |
| `header` | two lines | Lines above the player list, one text per line. |
| `footer` | one line | Lines below the player list. |
| `name` | `"{prefix}{name}"` | The name of every player in the list. `{name}` is the nick, `{prefix}` and `{suffix}` the rank texts from PumboPerms, empty without it. An empty `name` gives the plain nick back. |
| `sort-by` | `"%pumboperms_weight%"` | A placeholder that orders the list: higher first, then by nick. A text that is no number counts as 0, so the list goes by nick when nobody answers it. Empty: 0 for everyone. |
| `disabled-worlds` | `[]` | Worlds where the list keeps what the server sends: `"the_nether"` or `"minecraft:the_nether"`. |
| `clean-stale-entries` | `false` | Pumpkin 0.2.1 and 0.2.2 leave the players of the old world in the list of a player who changed world, also after they leave the server. With `true`, PumboTabasco removes them 3 seconds after the world change. It does that through a call that waits for a client: a player whose connection stalls holds every plugin for about 50 seconds, and the log names him when a removal takes longer than 250 ms. It is a stopgap until Pumpkin keeps one list for the whole server: turn it on only with players you trust. On a Pumpkin that fixes the list it does nothing. |
| `designs` | none | Header and footer by condition, as a list of `[[designs]]` tables. The first design whose `when` holds for a player replaces `header` and `footer` for him; without one, he sees `header` and `footer`. |

Each design has three keys:

| Key | Default | What it does |
| --- | --- | --- |
| `when` | `""` | The name of a condition in `conditions.toml`; empty: always. |
| `header` | `[]` | Lines above the player list while the condition holds. |
| `footer` | `[]` | Lines below it. |

```toml
[[designs]]
when = "slow"
header = ["&cYour connection is slow"]
footer = ["&7Ping: &f%pumbotabasco_ping% ms"]
```

A design stands below the keys of the whole file: in TOML a key written after `[[designs]]` belongs to that design. A player sees the header of a design once every value its conditions need has an answer, and gets another design as soon as a value changes the choice.

`name` goes to every player of a world with each change, so the reload warns when it shows an animation or a placeholder asked more often than every 5 seconds; give such a placeholder `placeholders.refresh` of 5000 or more.

`{prefix}` and `{suffix}` never write to the log, and neither does `sort-by`, so a server without PumboPerms shows bare nicks and keeps a clean log. A placeholder for the rank from another plugin goes into `name` as it is: `name = "%ranks_prefix%{name}"`.

A value of `%pumboperms_prefix%` like `&c[Admin] ` keeps its color and its space. The name of a player is the same for every player in its world: that is how the list of Pumpkin works.

## nametags.toml

What every player sees above the heads of the others. PumboTabasco keeps one team per player on the scoreboard of each player, named `tb_n` and the nick in lower case.

| Key | Default | What it does |
| --- | --- | --- |
| `prefix` | `"{prefix}"` | The text before the nick. `{prefix}` and `{suffix}` are the rank texts from PumboPerms, empty without it, and `{name}` is the nick. |
| `suffix` | `"{suffix}"` | The text after the nick. |
| `color` | `"white"` | The color of the nick, one of the 16 named colors: `black`, `dark_blue`, `dark_green`, `dark_aqua`, `dark_red`, `dark_purple`, `gold`, `gray`, `dark_gray`, `blue`, `green`, `aqua`, `red`, `light_purple`, `yellow`, `white`. The colors of a prefix stay in the prefix: the client draws the nick in this color. |
| `disabled-worlds` | `[]` | Worlds whose players have no name tag of PumboTabasco: `"the_nether"` or `"minecraft:the_nether"`. |

A change of `prefix` or `suffix` goes to every player on the server, so the reload warns when one shows an animation or a placeholder asked more often than every 5 seconds, like for `name` in `tablist.toml`. A name tag changes at most once a second on each client; a change in between goes with the next one. When there is more work than time, name tags are the first to wait, and `/ui cpu` shows how many.

With name tags on, players with the same order in the player list still stand by nick: the client orders them by the name of their team, and the team carries the nick.

## scoreboard.toml

The board on the right of the screen: a title over up to 15 lines. Each player gets his own, as the objective `tb_sb` in the sidebar slot of his client, with a team `tb_l0`, `tb_l1`, … per line.

| Key | Default | What it does |
| --- | --- | --- |
| `disabled-worlds` | `[]` | Worlds whose players see no scoreboard: `"the_nether"` or `"minecraft:the_nether"`. |
| `boards` | one board | The boards, as a list of `[[boards]]` tables. A player sees the first board whose `when` holds for him; when none holds, he sees no scoreboard. |

Each board has three keys:

| Key | Default | What it does |
| --- | --- | --- |
| `when` | `""` | The name of a condition in `conditions.toml`; empty: always. |
| `title` | `""` | The text above the lines. |
| `lines` | `[]` | Up to 15 texts, the top one first. `""` is an empty line. A board without lines shows no scoreboard. |

```toml
[[boards]]
when = "slow"
title = "&cLag"
lines = ["&7Ping: &f%pumbotabasco_ping% ms"]

[[boards]]
title = "&6&lMy server"
lines = ["&7Rank: &f{prefix}", "", "&7Online: &f%pumbotabasco_online%"]
```

A board stands below the keys of the whole file, like a design in `tablist.toml`. `{prefix}` and `{suffix}` are the rank texts of the player who looks, from PumboPerms, empty without it. A line whose text changes stays where it is: the client gets the new text of that line and nothing else.

Builds before the first release with it called the scoreboard the sidebar. A `sidebar.toml` left in the folder is not read, and the log names it at the start and at `/ui reload`; `features.sidebar` in `config.toml` gets a warning that names `features.scoreboard`.

## actionbar.toml

A line above the hotbar that stays on the screen, for a HUD of your own: placeholders, conditions, images, animations and gradients, like any text. Off in the shipped file; `features.actionbar = true` turns it on.

| Key | Default | What it does |
| --- | --- | --- |
| `bars` | one bar | The lines, as a list of `[[bars]]` tables. A player sees the first bar whose `when` holds for him; when none holds, he sees no action bar. |

Each bar has two keys:

| Key | Default | What it does |
| --- | --- | --- |
| `when` | `""` | The name of a condition in `conditions.toml`; empty: always. |
| `text` | `""` | The line. An empty text shows no action bar. |

```toml
[[bars]]
when = "slow"
text = "&cPing: %pumbotabasco_ping% ms"

[[bars]]
text = "<img:heart> <#fffffe>%pumbotabasco_online% online"
```

A client fades the action bar 2 seconds after it got it, so PumboTabasco sends the same line again every 1.5 seconds, and a changed line at once. When the line ends (the player hides it, no bar holds, the feature goes off), nothing is sent: the client lets it fade within a second. Another plugin that shows its own action bar to a player can pause this one for some seconds (`INTEGRATION.md`).

The text goes to the client exactly as written: no space, code or reset is added. A core shader of your resource pack can therefore find the line by a color of its own, such as `#fffffe` above, and move it anywhere on the screen. Images keep their own colors, as in every text. Players hide the line with `/ui toggle actionbar`.

## chat.toml

The lines of chat, while `features.chat` is on. PumboTabasco cancels the message of the player and sends the line itself, to every player whose chat setting shows chat, in every world. The log gets `<chat> <nick>: <message>` for every message PumboTabasco sends. Keep one plugin that formats chat: with two, players get two lines.

| Key | Default | What it does |
| --- | --- | --- |
| `link-style` | `"<white><underlined>"` | The look of a link a player may click, in codes or tags: `"&b&n"`, `"<#55ffff><bold>"`. Only its colors and decorations count; a click, a hover or a font in it is left out, so a link always opens its address. Without a color a link takes the color of the text around it; `""` gives it the look of that text. Put it at the top of the file, above the tables. |
| `formats` | one format | The formats of a chat line, as a list of `[[formats]]` tables. A message goes out in the first format whose `when` holds for the sender; when none holds, the server sends the line itself. |
| `mentions` | a table | How a mentioned player sees the mention. |

Each format has two keys:

| Key | Default | What it does |
| --- | --- | --- |
| `when` | `""` | The name of a condition in `conditions.toml`; empty: always. |
| `format` | `""` | The line. `{name}` is the nick of the sender and `{message}` the message. `{prefix}` and `{suffix}` are the rank texts of the sender from PumboPerms, empty without it. Placeholders show the values of the sender. |

```toml
[[formats]]
when = "vip"
format = "&6[VIP] &f{name}&7: &f{message}"

[[formats]]
format = "{prefix}{name}{suffix}&7: &f{message}"
```

The shipped format adds a hover and a click to the name: the click puts `/msg <nick> ` into the chat box. A format is ready once every value it shows has an answer; a message that comes before that goes out the way the server sends it. Put `{message}` in the text of the line, not inside a tag. A format without `{message}` gets a warning.

`[mentions]` has two keys:

| Key | Default | What it does |
| --- | --- | --- |
| `highlight` | `"&e"` | The color codes a mentioned player sees the mention in: `&e`, `&e&l`, `&#f28c28`. `""` turns mentions off: no highlight, no look for the others and no suggested nicks. |
| `others` | `""` | The color codes everyone else sees the mention in, the sender too: `&f` shows `@Steve` white to all while Steve keeps the highlight. `""`: the color of the message. |

`@` and the nick of a player online mentions him, in any case, when the nick ends there or before a sign that is no letter, digit or `_`: `@Steve,` mentions Steve, `@Steve2` does not. The mentioned player gets the same line with the mention in the highlight; the others see it in `others`, or as written when it is empty. A line that mentions two players shows each of them his own mention in the highlight and the other in `others`. The sender needs `pumbotabasco:chat.mention`. A mention has no sound: playing one from a plugin stops the plugin on the Pumpkin releases of today.

After `@` the chat box offers the nicks of the players online, as `@<nick>`. PumboTabasco sends each player his list after a join or a leave, one player per tick, through a call that waits for the client: a player whose connection stalls holds every plugin for about 50 seconds, the same risk as `clean-stale-entries`, and the log names him when it takes longer than 250 ms. With chat off, or with `highlight = ""`, nothing is sent.

### What players may write

A message is text: tags a player writes show as written. Permissions give more:

| Permission | Who has it | What it gives |
| --- | --- | --- |
| `pumbotabasco:chat.mention` | every player | Mentions with `@`. |
| `pumbotabasco:chat.color` | nobody until you give it | Color codes: `&c`, `&#f28c28`. |
| `pumbotabasco:chat.format` | nobody until you give it | Style codes (`&l`, `&o`, `&n`, `&m`, `&k`) and the characters of the private use areas of Unicode. |
| `pumbotabasco:chat.link` | nobody until you give it | A link that starts with `http://` or `https://` can be clicked and shows in `link-style`. A link a client would refuse stays text. |

With PumboPerms: `/pp group vip permission set pumbotabasco:chat.color`.

`&r` works with either code permission. Without both, every `&` shows as written.

The private use areas are U+E000–U+F8FF and the planes 15 and 16. Servers draw rank badges and logos with these characters in the default font, so a message loses them unless its sender has `pumbotabasco:chat.format`. That way nobody shows a badge that is not his.

The section sign and control characters never get through. PumboTabasco asks the server for these permissions when a player joins, and again after he writes when the last answer is older than 5 seconds. A player who does not write is not asked. A new permission works from the second message after it.

The message of a player that PumboAuth or PumboFilter holds (not logged in, in the bot check) or that PumboBans has muted goes to that plugin, which keeps it from everyone; see `INTEGRATION.md`.

## Messages

Every message of the plugin is in `lang/en.toml` and `lang/pl.toml`; `language` in `config.toml` picks the file. The first start writes both, with every text in that language: the replies of the commands and the help, the messages every Pumbo plugin shares included. Change a text and run `/ui reload`. A message you leave out of the file, or delete, keeps its built-in text, and `""` turns a message off.

`prefix` starts every reply: `"&#f28c28PumboTabasco &8» "` in the shipped file, and `prefix = ""` gives replies without it. Texts take `&` codes; `{0}`, `{1}`, … are the values of a message and `{nl}` starts a new line.

```toml
prefix = ""
command-no-permission = "&cYou can't do that here."
```

When an update brings new messages, the next start adds them at the end of your file under a comment with the version, and leaves the texts you wrote as they are. A file you never changed follows the new version whole. A key the plugin no longer has, or one with a typo, is a warning in the log at the start and at `/ui reload`. A file with an error works like any other config file: `/ui reload` changes nothing, and a start uses the last file that worked.

## animations.toml

Each table is an animation: texts shown in turn. Use it in any text as `%animation:<name>%`.

| Key | Default | What it does |
| --- | --- | --- |
| `interval-ms` | `1000` | How long one frame shows, in milliseconds; at least 50. |
| `frames` | none | The texts, one after another. A frame takes placeholders and other animations like any text. |

```toml
[welcome]
interval-ms = 400
frames = ["&6Welcome", "&eWelcome", "&fWelcome"]
```

Every player sees the same frame at the same time, whenever he joined. A text with a placeholder in a frame waits for its value like any other, also in the frames not shown yet, so a new frame never shows a raw placeholder. Each new frame goes to every player who sees the text: an animation in a header with an interval of 400 ms is two and a half updates per second for each player. The server builds a header, a footer, a scoreboard and an action bar for each player on his own, so the reload warns when an animation in one of them, also through another animation or a condition, is faster than 250 ms: with many players such frames drop to keep the tick on time, and `/ui cpu` says how many were shown. An animation that shows itself, also through another one, is an error of the reload.

## conditions.toml

Each table is a condition: expressions about values and permissions, and a text for each outcome. Use it in any text as `%condition:<name>%`.

| Key | Default | What it does |
| --- | --- | --- |
| `all` | `[]` | Expressions that all have to hold. |
| `any` | `[]` | Expressions of which one has to hold, when there are any. |
| `yes` | `""` | The text while the condition holds. |
| `no` | `""` | The text while it does not. |

```toml
[slow]
all = ["%pumbotabasco_ping% >= 150"]
yes = "&cslow"
no = "&afast"
```

An expression compares two texts with placeholders the way a player reads them: without colors and without the spaces around.

| Operator | Holds when the left side |
| --- | --- |
| `>=` `>` `<=` `<` | is a number at least, above, at most or below the number on the right; a text that is no number never holds |
| `=` `!=` | is the same text as the right side, or not; capitals count |
| `<-` `!<-` | contains the right side, or not |
| `\|-` `!\|-` | starts with the right side, or not |
| `-\|` `!-\|` | ends with the right side, or not |

`permission:<node>` holds while the player has the permission, `!permission:<node>` while he has not: `permission:pumbotabasco:vip`. PumboTabasco asks the server every 5 seconds, from the tick task only. A condition without expressions always holds.

A text with a condition waits until every value of the condition has an answer, the texts of both outcomes included, so nobody sees the wrong outcome at the join. A text of an outcome may show another condition or an animation, and an expression may compare one: `%condition:vip% = yes`. A condition that shows itself, also through another one, is an error of the reload.
