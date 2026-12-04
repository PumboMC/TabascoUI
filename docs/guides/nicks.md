# Nicks

The nick of a player is the slot `{name}`. It stands in `name` of `tablist.toml`, in the texts of `nametags.toml` and in a chat format, and you can dress it like any text: with a color, a gradient, or a look each player gets with one command.

## One color for everyone

```toml
# tablist.toml
name = "{prefix}&b{name}"
```

## A gradient

`<gradient:…>` colors the letters between its tags from the first color to the last:

```toml
# tablist.toml
name = "<gradient:#3FD0FF:#A855F7>{name}</gradient>"
```

- Two colors or more: `<gradient:#FF5740:#FFB540:#FF5740>`. Colors may have names: `<gradient:red:gold>`.
- The gradient runs over whatever stands between the tags once the text is filled in. `Steve` and `Maximilian_2011` both go from the first color to the last.
- Styles inside it stay: `<gradient:#3FD0FF:#A855F7><bold>{name}</bold></gradient>`. Other colors inside it do not show, and an image keeps its own colors.

### A gradient that moves

A number after the colors moves the gradient along the nick, and an animation can give the number. With `[flow]` from the [animations guide](animations.md#a-gradient-that-flows):

```toml
name = "<gradient:#FF5740:#FFB540:#FF5740:%animation:flow%>{name}</gradient>"
```

A moving nick in the player list changes five times a second for every player, and each change goes to everyone. Keep it for a few players, as shown below, or for chat, where a line is sent once.

## A color from PumboPerms, set with a command

`<style:%placeholder%>…</style>` takes the colors and decorations of a value and puts them over your text. With a meta key of PumboPerms each player, or each group, has his own:

```toml
# tablist.toml
name = "<style:%pumboperms_meta:namecolor|&f%>{name}</style>"
```

```
/pp user Steve meta set namecolor "&#3FD0FF&l"
/pp group vip meta set namecolor "&a"
```

Steve's nick is light blue and bold. Every VIP without a color of his own has a green nick. Everyone else gets the fallback after `|`, white. `/pp user Steve meta unset namecolor` takes it back.

- The value holds `&` codes only: a color (`&a`, `&#3FD0FF`) and styles (`&l`, `&o`, `&n`). Any text in it does not show.
- The meta of a player wins over the meta of his group.
- A change shows by itself. PumboTabasco asks for a meta value every second; `"pumboperms_meta:namecolor" = 5000` under `[placeholders.refresh]` in `config.toml` is enough and costs less.

Why not simply `%pumboperms_meta:namecolor%{name}`? Because the color of a value ends with the value. `<style:…>` is the piece that carries it over the nick.

## Looks with names

A gradient cannot come out of a value, but a condition can pick one. Give each look a name, and set the name as meta:

```toml
# conditions.toml
[nick]
all = ["%pumboperms_meta:nickstyle% = fire"]
yes = "<gradient:#FF5740:#FFB540:#FF5740:%animation:flow%>{name}</gradient>"
no = "%condition:nick_ice%"

[nick_ice]
all = ["%pumboperms_meta:nickstyle% = ice"]
yes = "<gradient:#3FD0FF:#A855F7>{name}</gradient>"
no = "<style:%pumboperms_meta:namecolor|&f%>{name}</style>"
```

```toml
# tablist.toml
name = "%condition:badge% %condition:nick%"
```

```
/pp user Steve meta set nickstyle fire
/pp user Alex meta set nickstyle ice
```

Steve's nick flows from red to orange, Alex has a blue and purple one, and everyone else keeps `namecolor` or white. A new look is one more step in the chain. You can sell looks, give them to a rank (`/pp group vip meta set nickstyle ice`) or keep them for staff.

## A sign after the nick

The crown of the showcase is one more condition:

```toml
# conditions.toml
[crown]
all = ["%pumboperms_meta:crown% = yes"]
yes = " %animation:crown%"
```

```toml
# tablist.toml
name = "%condition:badge% %condition:nick%%condition:crown%"
```

```
/pp user Steve meta set crown yes
```

The space stands inside `yes`, so a player without a crown has no space after his nick.

## Where a nick takes which look

| Place | What works |
| --- | --- |
| The player list (`name` in `tablist.toml`) | everything on this page |
| Chat (`format` in `chat.toml`) | everything; a sent line keeps the colors of the moment it was sent |
| Above the head | the nick itself takes one of the 16 named colors, the same for all players: `color` in `nametags.toml`. The game draws that nick, not PumboTabasco. The prefix and the suffix around it take everything. |
| The scoreboard, the header, the footer | there is no `{name}`; write `%player_name%` of PumpkinPIE in its place, inside the same tags |

In all of them the nick is about the player the text is about: in the player list each entry has the look of its own player.
