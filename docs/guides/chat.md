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

A line in parts, each with a hover and a click of its own:

```toml
# chat.toml
[[formats]]
when = ""
parts = [
  { text = "{prefix}", hover = ["&f%pumboperms_rank%", "&7Weight &f%pumboperms_weight%"], copy = "{name}" },
  { text = "&f{name}", hover = "&7Click to write to {name}", suggest = "/msg {name} ", insert = "{name}" },
  { text = " &8» &7{message}" },
]
```

| Key of a part | What it does |
| --- | --- |
| `text` | the text of the part; its colors and tags end with it |
| `hover` | a text shown while the mouse is over the part, or a list of lines |
| `suggest` | a click puts this into the chat box |
| `run` | a click runs this command as the player who clicks |
| `copy` | a click copies this |
| `url` | a click opens this address; `http` and `https` only |
| `insert` | a shift-click puts this into the chat box |

| Slot | What it is |
| --- | --- |
| `{name}` | the nick of the sender |
| `{message}` | the message |
| `{prefix}`, `{suffix}` | the rank texts from PumboPerms |

- A part takes one click: `suggest`, `run`, `copy` or `url`.
- `{message}` stands in the `text` of a part without a hover, a click or `insert`.
- A message goes out in the first format whose `when` holds for the sender. Put `when = ""` last.
- Placeholders and conditions are about the sender.
- A sent line stays as it is: animations show their `rest` text and gradients stand still.

## One line

`format` writes the whole line as one text, with tags for hovers and clicks:

```toml
# chat.toml
[[formats]]
when = "vip_and_up"
format = "<hover:show_text:'&7Ping &f%tabasco_ping% ms'>{prefix}&a{name}</hover>&7: &f{message}"
```

- In a hover, color codes work. `&&` shows a `&`, and `<br>` starts a new line.
- A value in the quotes of a tag may hold `'`. A `'` you write there yourself takes a backslash, `\\'` in a TOML string.

| Tag | What a click does |
| --- | --- |
| `<click:suggest_command:'/msg {name} '>` | puts the text into the chat box |
| `<click:run_command:'/ui toggle scoreboard'>` | runs the command as the player who clicks |
| `<click:copy_to_clipboard:'{name}'>` | copies the text |
| `<click:open_url:'https://example.com'>` | opens the address; `http` and `https` only |
| `<insert:{name}>` | on a shift-click, puts the text into the chat box |

Close them with `</click>` and `</insert>`. The line of the showcase is in [`examples/showcase/chat.toml`](../../examples/showcase/chat.toml).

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

A player with `tabasco:chat.link` can post a link others can click. `link-style` at the top of `chat.toml` is its look:

```toml
link-style = "<white><underlined>"
```

## What players may write

A message is text: tags a player writes show as written.

| Permission | What the player may write |
| --- | --- |
| `tabasco:chat.mention` | mentions; every player has it |
| `tabasco:chat.color` | color codes: `&c`, `&#F28C28` |
| `tabasco:chat.format` | style codes: `&l`, `&o`, `&n`, `&m`, `&k` |
| `tabasco:chat.link` | links others can click |

```
/pp group vip permission set tabasco:chat.color
```

A new permission works from the second message.

## Good to know

- The line goes to every player whose chat setting shows chat, in every world.
- The log gets `<chat> <nick>: <message>` for every line.
- PumboAuth, PumboFilter and PumboBans keep their say: a player who is not logged in, is in the bot check or is muted does not reach the format.
