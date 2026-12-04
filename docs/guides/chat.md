# Chat

PumboTabasco can write every chat line in a format of your own: a badge, the nick in its look, the message, with texts that show when a player hovers a part and actions when he clicks it.

Chat is off until you turn it on:

```toml
# config.toml
[features]
chat = true
```

With it on, PumboTabasco cancels the chat message of the server and sends the line itself. Keep one plugin that formats chat: with two, players get every line twice.

## The format

```toml
# chat.toml
[[formats]]
when = ""
format = "{prefix}&f{name}&7: &f{message}"
```

| Slot | What it is |
| --- | --- |
| `{name}` | the nick of the sender |
| `{message}` | what he wrote |
| `{prefix}`, `{suffix}` | his rank texts from PumboPerms, empty without it |

Placeholders, conditions and images in a format are about the sender: `%pumboperms_rank%` is his rank, `%condition:badge%` his badge.

A line is sent once and stays as it is. An animation in a format freezes on the frame of that moment, so use plain images and plain colors here.

Put `{message}` into the line itself, not inside a hover or a click.

### A format for a rank or a world

A message goes out in the first format whose condition holds for the sender. Special cases stand on top, the one for everyone last:

```toml
# chat.toml
[[formats]]
when = "vip_and_up"
format = "<img:vip> &a{name}&7: &f{message}"

[[formats]]
when = ""
format = "<img:player> &7{name}: {message}"
```

`vip_and_up` is a condition from `conditions.toml`; see [Conditions](conditions.md#for-a-rank). When only a small part differs, one format with a condition in it is shorter. The showcase has a single format, and its `»` changes color with the world:

```toml
# conditions.toml
[arrow]
all = ["%pumbotabasco_world% = the_nether"]
yes = "&#FF5A1F»"
no = "%condition:arrow_end%"

[arrow_end]
all = ["%pumbotabasco_world% = the_end"]
yes = "&#B98CFF»"
no = "&8»"
```

## Hovers

A hover is a text that shows while the mouse is over a part of the line:

```
<hover:show_text:'<gray>Ping <white>%pumbotabasco_ping% ms'>{name}</hover>
```

Everything between `<hover:…>` and `</hover>` is the part that reacts. The text of the hover stands in single quotes. Inside it:

- colors are tags, not `&` codes: `<gray>`, `<white>`, `<#F28C28>`, `<italic>`;
- `<br>` starts a new line;
- placeholders and `{name}` work;
- keep single quotes out of the text.

A card for the nick, as in the showcase:

```
<hover:show_text:'<white>{name}<br><gray>Ping <white>%pumbotabasco_ping% ms<br><gray>Online for <white>%pumbotabasco_time_online%<br><gray>World <white>%pumbotabasco_world%'>{name}</hover>
```

And one for the badge, with the rank from PumboPerms:

```
<hover:show_text:'<white>%pumboperms_rank%<br><gray>Weight <white>%pumboperms_weight%<br><gray>Groups <white>%pumboperms_groups%'>%condition:badge_still%</hover>
```

## Clicks

A click does something when the player clicks a part of the line:

| Tag | What a click does |
| --- | --- |
| `<click:suggest_command:'/msg {name} '>` | puts the text into the chat box of the player, ready to finish |
| `<click:run_command:'/ui toggle scoreboard'>` | runs the command as the player who clicks |
| `<click:copy_to_clipboard:'{name}'>` | copies the text |
| `<click:open_url:'https://example.com'>` | opens the address, after the game asks; `http` and `https` only |
| `<insert:{name}>` | on a shift-click, puts the text into the chat box |

Close them with `</click>` and `</insert>`. A hover and a click go together: say in the hover what the click does.

```
<hover:show_text:'<gray>Click to write to {name}'><click:suggest_command:'/msg {name} '>{name}</click></hover>
```

A sign that hides and shows the scoreboard of whoever clicks it:

```
<hover:show_text:'<gray>Click to hide or show your scoreboard'><click:run_command:'/ui toggle scoreboard'>&8»</click></hover>
```

`run_command` runs with the rights of the player who clicks. A click never gives him a command he may not use.

## The whole line of the showcase

Four parts, each with its own hover and click, then the message:

```toml
# chat.toml
[[formats]]
when = ""
format = "<hover:show_text:'<white>%pumboperms_rank%<br><gray>Weight <white>%pumboperms_weight%<br><gray>Groups <white>%pumboperms_groups%<br><br><dark_gray>Click to copy the nick'><click:copy_to_clipboard:'{name}'>%condition:badge_still%</click></hover> <hover:show_text:'<white>{name}<br><gray>Ping <white>%pumbotabasco_ping% ms<br><gray>Online for <white>%pumbotabasco_time_online%<br><gray>World <white>%pumbotabasco_world%<br><br><dark_gray>Click: /msg   Shift-click: insert'><click:suggest_command:'/msg {name} '><insert:{name}>%condition:nick%%condition:crown%</insert></click></hover> <hover:show_text:'<gray>Click to hide or show your scoreboard'><click:run_command:'/ui toggle scoreboard'>%condition:arrow%</click></hover> &7{message}"
```

| Part | Shows | Hover | Click |
| --- | --- | --- | --- |
| `%condition:badge_still%` | the badge of the rank | rank, weight, groups | copies the nick |
| `%condition:nick%%condition:crown%` | the nick in its look, and the crown | ping, time online, world | `/msg <nick> ` in the chat box; shift-click inserts the nick |
| `%condition:arrow%` | `»`, in the color of the world | what the click does | hides or shows the scoreboard |
| `&7{message}` | the message in gray | | |

A format is one line of the file. To keep it readable, build it part by part: write one part, reload, try it, then add the next. `/ui parse Steve <text>` in the game shows a part with its hover and click before you save it.

## Mentions

`@` and the nick of a player online mentions him.

```toml
# chat.toml
[mentions]
highlight = "&#F28C28"
others = "&f"
```

| Key | Who sees it |
| --- | --- |
| `highlight` | the mentioned player sees `@Steve` in these colors; `""` turns mentions off |
| `others` | everyone else, the sender too; `""` leaves the color of the message |

- The nick may be in any case and has to end there: `@steve,` mentions Steve, `@Steve2` does not.
- After `@` the chat box offers the nicks of the players online.
- A mention has no sound.
- Every player may mention. Take the right away with `/pp group default permission set pumbotabasco:chat.mention false`.

## Links

A player with `pumbotabasco:chat.link` can post a link that others click. Without the permission his link is plain text.

```toml
# chat.toml, at the top of the file
link-style = "<white><underlined>"
```

`link-style` is the look of such a link: colors and decorations, in tags or codes (`"&b&n"`). `""` gives it the look of the message around it.

## What players may write

A message is text. Tags a player writes show as written, and images are out of his reach. Color and style codes need a permission:

| Permission | What the player may write |
| --- | --- |
| `pumbotabasco:chat.color` | color codes: `&c`, `&#F28C28` |
| `pumbotabasco:chat.format` | style codes: `&l`, `&o`, `&n`, `&m`, `&k` |
| `pumbotabasco:chat.link` | links others can click |
| `pumbotabasco:chat.mention` | mentions; every player has it |

```
/pp group vip permission set pumbotabasco:chat.color
/pp group moderator permission set pumbotabasco:chat.format
/pp group admin permission set pumbotabasco:chat.link
```

A new permission works from the second message after you give it.

## Good to know

- The line goes to every player whose chat setting shows chat, in every world.
- The log gets `<chat> <nick>: <message>` for every line.
- A message that comes before the format has all its values, in the first second after a join, goes out the way the server sends it.
- PumboAuth, PumboFilter and PumboBans keep their say: the message of a player who is not logged in, is in the bot check or is muted never reaches the format.
