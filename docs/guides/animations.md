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

A number after the colors moves a gradient. An animation gives the number:

```toml
# animations.toml
[flow]
interval-ms = 200
frames = ["0", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9"]
```

```toml
# scoreboard.toml
title = "<gradient:#FF5740:#FFB540:#FF5740:%animation:flow%><bold>My server</bold></gradient>"
```

`0` is the gradient as written, `1` the same backwards, `2` as written again. End the gradient in the color it starts with and it flows without a jump.

## A light that runs over the title

```toml
# animations.toml
[sweep]
interval-ms = 90
frames = ["2.2", "2", "1.8", "1.6", "1.4", "1.2", "1", "0.8", "0.6", "0.6"]

[title]
interval-ms = 900
frames = [
  "<gradient:#FFF1D6:#F28C28:#F28C28:#F28C28:%animation:sweep%><bold>My server</bold></gradient>",
  "&#F28C28&lMy server",
  "&#F28C28&lMy server",
]
```

The light runs once, then the title rests for two frames.

## Play once, then rest

Use two animations instead of a long list of the same frame:

- **Inner**: the motion, `n` frames of `t` ms.
- **Outer**: frames of `n × t` ms. One frame is the inner animation, the others are the resting text.

Above, `[sweep]` is 10 frames of 90 ms, so a frame of `[title]` is 900 ms.

## A scrolling text

Cut the same text one letter further in each frame:

```toml
# animations.toml
[news]
interval-ms = 250
frames = [
  "Vote daily ", "ote daily V", "te daily Vo", "e daily Vot", " daily Vote", "daily Vote ",
  "aily Vote d", "ily Vote da", "ly Vote dai", "y Vote dail", " Vote daily",
]
```

## An animated badge

Draw the frames as separate images and show them in turn:

```toml
# animations.toml
[shine_owner]
interval-ms = 80
frames = ["<img:owner_shine1>", "<img:owner_shine2>", "<img:owner_shine3>"]

[badge_owner]
interval-ms = 240
frames = ["%animation:shine_owner%", "<img:owner>", "<img:owner>", "<img:owner>"]
```

- All frames should have the same size.
- After you add images, [build the pack](rank-badges.md#2-build-the-pack) again.

## Limits

- **Name tags** change at most once a second. Use `interval-ms = 1000` there.
- **Names and name tags** go to every player. The reload warns when they change more often than every 5 seconds.
- **Chat lines do not move.** A sent line keeps the frame it got.
- An animation that shows itself is an error of the reload.
