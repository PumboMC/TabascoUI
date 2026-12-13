# Animations

An animation is a list of texts shown in turn. Write it in `animations.toml` and use it as `%animation:<name>%`.

```toml
# animations.toml
[welcome]
interval-ms = 400
frames = ["&6Welcome", "&eWelcome", "&fWelcome", "&eWelcome"]
```

```toml
# tablist.toml
header = ["%animation:welcome%"]
```

- `interval-ms` is how long one frame shows. At least 50.
- Every player sees the same frame at the same time.
- A frame takes everything a text takes: colors, placeholders, images, other animations.

## A gradient that flows

`flow=` after the colors moves a gradient along the text, one pass in the time you give:

```toml
# scoreboard.toml
[[boards]]
title = "<gradient:#FF5740:#FFB540:#FF5740:flow=2s><bold>My server</bold></gradient>"
```

- End the gradient in the color it starts with and it goes round without a jump. Any other gradient flows there and back.
- Times are `900ms`, `0.9s` or `2s`. A pass has ten steps of at least 50 ms.

## A light that runs over the title

```toml
# scoreboard.toml
[[boards]]
title = "<gradient:#FFF1D6:#F28C28:#F28C28:sweep=0.9s:every=2.7s><bold>My server</bold></gradient>"
```

The first color runs through the text in 0.9 s, then the text rests in the last color until 2.7 s are over. Without `every` the light starts again at once.

## Play once, then rest

`pause-ms` shows the `rest` text after the last frame, then the frames start again:

```toml
# animations.toml
[logo]
interval-ms = 100
frames = ["<img:logo_hop1>", "<img:logo_hop2>", "<img:logo_hop1>", "<img:logo>"]
pause-ms = 3500
rest = "<img:logo>"
```

Without `rest` the first frame stands in the pause.

## A frame for each number

`{1..9}` in a frame makes one frame for each number:

```toml
# animations.toml
[badge_owner]
interval-ms = 80
frames = ["<img:owner_shine{1..9}>"]
pause-ms = 2160
rest = "<img:owner>"
```

- `{9..1}` counts down, and `{01..12}` keeps the zeros.
- One range in a frame, at most 256 numbers.

## A scrolling text

```toml
# animations.toml
[news]
scroll = "Vote daily for keys"
width = 11
```

```toml
# tablist.toml
footer = ["&e%animation:news%"]
```

- The text moves through a window of `width` characters, one character a frame, every 250 ms unless `interval-ms` says otherwise.
- `gap` sets the spaces between its end and its start, 2 by default.
- The text takes no codes, tags or placeholders: color it where it shows.

## An animated badge

Draw the frames as separate images of one size, `owner_shine1.png` to `owner_shine9.png`, and show them with a range as in `[badge_owner]` above. After you add images, [build the pack](rank-badges.md#2-build-the-pack) again.

## Where an animation plays

| Place | What shows |
| --- | --- |
| Names in the list, header, footer, scoreboard, action bar | every frame |
| Name tags | every frame from `interval-ms = 1000`; a faster animation shows `rest` |
| Chat | `rest`: a line stays as it was sent |

A gradient with `flow=` or `sweep=` stands in chat, and above heads while a step is shorter than a second.

## Limits

- **Names and name tags** go to every player. The reload warns when they change more often than every 5 seconds.
- **Header, footer, scoreboard and action bar** go to each player on his own. The reload warns about frames faster than 250 ms there.
- An animation that shows itself is an error of the reload.
