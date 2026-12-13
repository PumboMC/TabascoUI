# Nicks

`{name}` is the nick of a player. It stands in `name` of `tablist.toml`, in `nametags.toml` and in a chat format.

## One color

```toml
# tablist.toml
name = "{prefix}&b{name}"
```

## A gradient

```toml
# tablist.toml
name = "<gradient:#3FD0FF:#A855F7>{name}</gradient>"
```

- Two colors or more, also by name: `<gradient:red:gold>`.
- Styles inside it stay: `<gradient:#3FD0FF:#A855F7><bold>{name}</bold></gradient>`.

A gradient that moves, with `[flow]` from the [animations guide](animations.md#a-gradient-that-flows):

```toml
name = "<gradient:#FF5740:#FFB540:#FF5740:%animation:flow%>{name}</gradient>"
```

A moving nick in the list goes to every player with each frame. Keep it for a few players.

## A color for each player

`<style:…>` puts the colors of a value over your text. With a meta key of PumboPerms each player or group has their own:

```toml
# tablist.toml
name = "<style:%pumboperms_meta:namecolor|&f%>{name}</style>"
```

```
/pp user Steve meta set namecolor "&#3FD0FF&l"
/pp group vip meta set namecolor "&a"
```

- The value holds `&` codes only: a color and styles.
- The meta of a player wins over the meta of the group.
- Everyone else gets the fallback after `|`.

## Looks with names

A condition picks a look by a meta value:

```toml
# conditions.toml
[nick]
conditions = ["%pumboperms_meta:nickstyle% = fire"]
true = "<gradient:#FF5740:#FFB540:#FF5740:%animation:flow%>{name}</gradient>"
false = "%condition:nick_ice%"

[nick_ice]
conditions = ["%pumboperms_meta:nickstyle% = ice"]
true = "<gradient:#3FD0FF:#A855F7>{name}</gradient>"
false = "<style:%pumboperms_meta:namecolor|&f%>{name}</style>"
```

```toml
# tablist.toml
name = "%condition:badge% %condition:nick%"
```

```
/pp user Steve meta set nickstyle fire
```

## A sign after the nick

```toml
# conditions.toml
[crown]
conditions = ["%pumboperms_meta:crown% = yes"]
true = " %animation:crown%"
false = ""
```

```toml
# tablist.toml
name = "%condition:badge% %condition:nick%%condition:crown%"
```

```
/pp user Steve meta set crown yes
```

## Where it works

| Place | What works |
| --- | --- |
| Player list (`name` in `tablist.toml`) | everything on this page |
| Chat (`format` in `chat.toml`) | everything; a sent line keeps its colors |
| Above the head | the nick takes one of the 16 colors (`color` in `nametags.toml`); prefix and suffix take everything |
| Scoreboard, header, footer | no `{name}` there; use `%player_name%` of PumpkinPIE |
