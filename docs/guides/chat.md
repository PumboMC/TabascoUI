# Chat

TabascoUI writes every chat line in your format, with hovers and clicks.

Chat is on by default. Turn it off with:

```toml
# config.toml
[features]
chat = false
```

Keep one plugin that formats chat, or players get every line twice.

## The format

```toml
# chat.toml
[[formats]]
when = "vip_and_up"
format = "<img:vip> &a{name}&7: &f{message}"

[[formats]]
when = ""
format = "{prefix}&f{name} &8» &7{message}"
```

| Slot | What it is |
| --- | --- |
| `{name}` | the nick of the sender |
| `{message}` | the message |
| `{prefix}`, `{suffix}` | the rank texts from PumboPerms |

- A message goes out in the first format whose `when` holds for the sender. Put `when = ""` last.
- Placeholders and conditions are about the sender.
- A sent line stays as it is: animations do not move in chat.
- Put `{message}` into the line itself, not inside a hover or a click.

## Hovers

A text that shows while the mouse is over a part of the line:

```
<hover:show_text:'<gray>Ping <white>%pumbotabasco_ping% ms'>{name}</hover>
```

- Inside a hover, colors are tags: `<gray>`, not `&7`.
- `<br>` starts a new line.
- Keep single quotes out of the text.

## Clicks

| Tag | What a click does |
| --- | --- |
| `<click:suggest_command:'/msg {name} '>` | puts the text into the chat box |
| `<click:run_command:'/ui toggle scoreboard'>` | runs the command as the player who clicks |
| `<click:copy_to_clipboard:'{name}'>` | copies the text |
| `<click:open_url:'https://example.com'>` | opens the address; `http` and `https` only |
| `<insert:{name}>` | on a shift-click, puts the text into the chat box |

Close them with `</click>` and `</insert>`. A hover and a click go together:

```
<hover:show_text:'<gray>Click to write to {name}'><click:suggest_command:'/msg {name} '>{name}</click></hover>
```

The full line of the showcase is in [`examples/showcase/chat.toml`](../../examples/showcase/chat.toml).

## Mentions

`@` and the nick of a player online mentions that player.

```toml
# chat.toml
[mentions]
highlight = "&#F28C28"
others = "&f"
```

| Key | Who sees it |
| --- | --- |
| `highlight` | the mentioned player; `""` turns mentions off |
| `others` | everyone else; `""` leaves the color of the message |
| `suggestions` | `true`: after `@` the chat box offers the nicks of the players online; off by default |

- `@steve,` mentions Steve. `@Steve2` does not.
- A mention has no sound.

## Links

A player with `pumbotabasco:chat.link` can post a link others can click. `link-style` at the top of `chat.toml` is its look:

```toml
link-style = "<white><underlined>"
```

## What players may write

A message is text: tags a player writes show as written.

| Permission | What the player may write |
| --- | --- |
| `pumbotabasco:chat.mention` | mentions; every player has it |
| `pumbotabasco:chat.color` | color codes: `&c`, `&#F28C28` |
| `pumbotabasco:chat.format` | style codes: `&l`, `&o`, `&n`, `&m`, `&k` |
| `pumbotabasco:chat.link` | links others can click |

```
/pp group vip permission set pumbotabasco:chat.color
```

A new permission works from the second message.

## Good to know

- The line goes to every player whose chat setting shows chat, in every world.
- The log gets `<chat> <nick>: <message>` for every line.
- PumboAuth, PumboFilter and PumboBans keep their say: a player who is not logged in, is in the bot check or is muted does not reach the format.
