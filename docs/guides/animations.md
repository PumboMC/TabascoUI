# Animations

An animation is a list of texts shown in turn. You write it once in `animations.toml` and use it in any text as `%animation:<name>%`.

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

`interval-ms` is how long one frame shows, at least 50. After the last frame the first one comes again. Every player sees the same frame at the same moment, whenever he joined, so two animations with the same timing stay in step.

A frame is a text like any other: it takes colors, tags, placeholders, images, conditions and other animations.

Read [what costs what](README.md#what-costs-what) before you put an animation into a name or a name tag.

## An animated title

### Colors in turn

The example above: the same word in three colors. Good for a title that pulses.

### A gradient that flows

A gradient colors a text from one color to another. A number after the colors moves it along the text, and an animation can give that number:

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

The gradient goes from red to orange and back to red. Because it ends in the color it starts with, the numbers 0 to 0.9 carry it round without a jump: the colors seem to flow through the letters.

How the number works: `0` is the gradient as written. Up to `1` it slides along the text until it is the same gradient backwards, and up to `2` it slides on until it is as written again.

One `[flow]` serves every gradient of your files.

### A light that runs over the title

A gradient whose first color is light and whose other colors are all the same has one bright spot. The right numbers make that spot run from the first letter to the last:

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

At `2` the light is on the first letter, at `1` on the last one; `2.2` and `0.6` are outside the text, so the light comes in and leaves.

`[title]` shows the gradient for one frame and the plain title for two. Its frame lasts 900 ms, exactly one run of `[sweep]` (10 frames of 90 ms). So the light runs once, then the title rests for 1.8 seconds.

### A pause without long lists

That last trick works for every animation. To play something once and then rest, do not repeat the resting frame forty times. Make two animations:

- the inner one holds the motion: `n` frames of `t` ms;
- the outer one has a frame length of `n × t` ms. One of its frames is the inner animation, the others are the resting text.

Both count from the same clock, so the inner one starts its round exactly when the outer frame begins.

## A scrolling text

A text that scrolls is the same text cut at a new place in each frame. Take a window of a fixed length and move it along the text by one letter:

```toml
# animations.toml
[news]
interval-ms = 250
frames = [
  "Vote daily ",
  "ote daily f",
  "te daily fo",
  "e daily for",
  " daily for ",
  "daily for k",
  "aily for ke",
  "ily for key",
  "ly for keys",
  "y for keys ",
  " for keys  ",
  "for keys  V",
  "or keys  Vo",
  "r keys  Vot",
  " keys  Vote",
  "keys  Vote ",
  "eys  Vote d",
  "ys  Vote da",
  "s  Vote dai",
  "  Vote dail",
  " Vote daily",
]
```

```toml
# scoreboard.toml
lines = ["&e%animation:news%"]
```

Write the text once with a gap at its end (`Vote daily for keys  `), then copy a window of 11 characters, one step further each time, wrapping round at the end. A spreadsheet or a few lines of script do it for a long text.

The letters of the game's font have different widths, so the line gets a little wider and narrower as it scrolls. On the scoreboard that does not show while another line is wider. In the header, where lines stand in the middle, a short window looks calmer than a long one.

## A badge made of several images

An image cannot move, but an animation can show one image after another. Draw the frames as separate PNG files and name them in order.

The showcase has nine images per badge, `owner_shine1.png` to `owner_shine9.png`: the same badge with a band of light a few pixels further right in each one. To make them, copy the badge nine times and paint the band lighter in each copy. Then:

```toml
# animations.toml
[shine_owner]
interval-ms = 80
frames = ["<img:owner_shine1>", "<img:owner_shine2>", "<img:owner_shine3>", "<img:owner_shine4>", "<img:owner_shine5>", "<img:owner_shine6>", "<img:owner_shine7>", "<img:owner_shine8>", "<img:owner_shine9>"]

[badge_owner]
interval-ms = 720
frames = ["%animation:shine_owner%", "<img:owner>", "<img:owner>", "<img:owner>"]
```

`[shine_owner]` is the light: nine frames of 80 ms, 720 ms for one run. `[badge_owner]` plays it once and then shows the plain badge for three frames, the pause from above.

The badge of a rank is picked by a condition (see [Rank badges](rank-badges.md#a-badge-for-each-rank)); its outcome is now the animation:

```toml
# conditions.toml
[badge]
all = ["%pumboperms_group% = owner"]
yes = "%animation:badge_owner%"
no = "%condition:badge_admin%"
```

All frames of an animation should have the same size, or the text after the badge jumps.

Other motions work the same way:

- **A hop.** The same picture one pixel higher. An image always stands on its bottom row, so make the canvas a pixel taller and draw the picture at the bottom in one file and a pixel up in the other. The logo of the showcase does it: `logo.png`, `logo_hop1.png` and `logo_hop2.png` are all 34 pixels tall, with the logo 0, 1 and 2 pixels above the bottom.
- **A pulse.** The same picture a little brighter, for one frame in five: `owner_bright.png`.
- **A color that turns.** The crown of the showcase is 12 images, from gold to orange to pink and back.

After you add the frames to `images/`, do the [round of the pack](rank-badges.md#2-build-the-pack-and-host-it) again.

## Where animations slow down

- **Name tags** change at most once a second on each client. A faster animation there loses frames. Write one with `interval-ms = 1000` for name tags, as the showcase does with `[badge_tag_owner]` and `[crown_slow]`.
- **Names in the player list and name tags** go to every player, so the reload warns when they hold an animation faster than 5 seconds. It is a warning: the text works.
- **Chat lines do not move.** A sent line keeps the frame it got. Use the plain image there, not the animation.
- **A frame with a placeholder** waits until the value has an answer, like any text. That also holds for frames that do not show yet, so a new frame never shows a raw placeholder.
- An animation that shows itself, also through another one, is an error of the reload.
