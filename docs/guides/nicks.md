# Nicks

`{name}` is a nick. In `name` of `tablist.toml`, in `nametags.toml` and in a chat format it is the player the text is about; in the header, the footer, the scoreboard and the action bar it is the player who sees it.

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

A gradient that flows, as in the [animations guide](animations.md#a-gradient-that-flows):

```toml
name = "<gradient:#FF5740:#FFB540:#FF5740:flow=2s>{name}</gradient>"
```

A moving nick in the list goes to every player with each step. Keep it for a few players.

## A look for each player

`<style:…>` puts the colors of a value over your text. With a meta key of PumboPerms each player or group has their own:

```toml
# tablist.toml
name = "<style:%pumboperms_meta:namecolor|&f%>{name}</style>"
```

```
/pp user Steve meta set namecolor "&#3FD0FF&l"
/pp user Alex meta set namecolor "<gradient:#3FD0FF:#A855F7>"
/pp user Nova meta set namecolor "<gradient:#FF5740:#FFB540:#FF5740:flow=2s>"
/pp group vip meta set namecolor "&a"
```

- The value takes color codes, color tags, decorations such as `<bold>` and one gradient, also one that flows.
- The meta of a player wins over the meta of the group.
- Everyone else gets the fallback after `|`.

## A sign after the nick

```toml
# conditions.toml
[crown]
conditions = ["%pumboperms_meta:crown%=yes"]
true = " %animation:crown%"
false = ""
```

```toml
# tablist.toml
name = "<style:%pumboperms_meta:namecolor|&f%>{name}</style>%condition:crown%"
```

```
/pp user Steve meta set crown yes
```

## Where it works

| Place | What works |
| --- | --- |
| Player list (`name` in `tablist.toml`) | everything on this page |
| Chat (`parts` or `format` in `chat.toml`) | everything; animations and moving gradients stand still |
| Above the head | the nick takes one of the 16 colors (`color` in `nametags.toml`); prefix and suffix take everything |
| Scoreboard, header, footer, action bar | everything; `{name}` is the player who sees it |
