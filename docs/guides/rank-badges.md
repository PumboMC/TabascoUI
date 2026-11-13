# Rank badges

A badge is a small picture you draw yourself. You put the PNG file into `images/`, build the pack with `/ui pack`, and write `<img:name>` where the badge should stand. This page goes from an empty folder to a badge for each rank in the player list, above heads, on the scoreboard and in chat.

The files of this page are in the [showcase](../../examples/showcase/README.md): `images/owner.png`, `admin.png`, `mod.png`, `vip.png` and `player.png`.

## 1. Draw the image

Any image editor that saves PNG with transparency will do. The rules:

- **PNG with an alpha channel** (RGBA). A PNG without one is refused with its file name.
- **One pixel of the file is one pixel of the game's GUI.** The game does not scale your picture. At GUI scale 3 a pixel of the file covers 3 by 3 pixels of the screen, like a pixel of the game's own font.
- **A line of text is 9 pixels tall.** Capital letters are 7 pixels tall, and the eighth row is for the tails of letters like `g`.
- **At most 256 pixels each way.**
- **The name** takes lower case letters, digits and `_ . -`: `owner.png`, `vip_gold.png`. The name without `.png` is what you write in `<img:…>`.

For a badge that sits in a line like a word, use a canvas **8 pixels tall**, draw in the upper 7 rows and leave the bottom row empty. The width is free. The badges of the showcase are 27 by 8 pixels: a rounded bar of 7 rows with the name of the rank in a 3 by 5 pixel font.

```
.#########################.    row 0, with the corners cut
###O##O###O#O##O#OOO#OO####
##O#O#O###O#OO#O#O###O#O###
##O#O#O#O#O#O#OO#OO##OO####    rows 1 to 5: the letters
##O#O#OO#OO#O##O#O###O#O###
###O##O###O#O##O#OOO#O#O###
.#########################.    row 6
...........................    row 7: empty
```

Give all badges the same width, and the nicks after them line up.

Three more things about how the game places an image:

- **A taller image grows upward.** Its bottom row always sits one pixel below the feet of the letters, and the rest goes up. An image up to 9 pixels tall stays in its line. A taller one reaches into the lines above it, and `/ui pack` warns about it. That is how a logo covers several lines of the header: the logo of the showcase is 34 pixels tall, stands on the fourth line and has three empty lines above it.
- **Empty columns on the right do not count.** The game cuts them off and adds one pixel of space after every image. For more space, write a space in the text.
- **The image keeps its own colors**, whatever the color of the text around it. Styles do reach it: inside bold text the game draws the image twice, one pixel apart, and inside underlined text it gets a line. Put the image before the style code: `<img:coin>&l Shop`, not `&l<img:coin> Shop`.

## 2. Build the pack and host it

Players see images through a resource pack. PumboTabasco builds it; you host one file.

1. Put the PNG files into `plugins/data/pumbotabasco/images/`. The first start of the plugin made the folder, with one example in it, `heart.png`.
2. Choose where the pack will be: any web address that gives the file as a direct download, for example `https://example.com/pumbotabasco.zip`. Put it into `config.toml`:

   ```toml
   [resource-pack]
   url = "https://example.com/pumbotabasco.zip"
   ```

   Run `/ui reload`. While this address is empty, images are off and `<img:…>` shows nothing.
3. Run `/ui pack`. It writes `pack/pumbotabasco.zip` and prints three keys:

   ```toml
   enabled = true
   url = "https://example.com/pumbotabasco.zip"
   sha1 = "…"
   ```

4. Put `pack/pumbotabasco.zip` at the address.
5. In `pumpkin.toml`, set the three keys under `[resource_pack.java]`, in place of the ones there, and restart the server.

Pumpkin now offers the pack to every player who joins. A player who declines it sees an empty box in place of each image. With `force = true` in the same section the server kicks a player who declines.

**After every change in `images/`, do the round again**: `/ui pack`, the new file to the address, the new `sha1` into `pumpkin.toml`, a restart. Each image is a character of a font, given out in the order of the file names, so a new or removed image moves the ones after it. Players who still have the old pack would see the wrong pictures. A new image whose name sorts after all the others moves nothing: `zz_event.png` is safe to add on a running server, and shows after the next round.

If the server already has a resource pack of its own, do not host two. `pack/files/` holds the same files loose: copy that folder into your pack and build your pack as before.

## 3. Use the image in a text

```toml
# scoreboard.toml
lines = ["<img:heart> &7Health: &f%player_health%"]
```

```toml
# tablist.toml: the logo is 34 pixels tall, so three empty lines stand above it
header = ["", "", "", "<img:logo>", "&6&lMy server"]
```

`<img:name>` works in every text of the files: the header and footer, names, name tags, the scoreboard, chat formats, the frames of animations and the outcomes of conditions. A name that is not in `images/` is an error of the reload, with the file and the key, so a typo cannot slip through.

It does not work in a value. The prefix of a group in PumboPerms is a value, and so is a chat message: there `<img:owner>` shows as written. That keeps players from showing a badge that is not theirs.

## A badge for each rank

Since the prefix of PumboPerms cannot carry an image, the badge is picked in `conditions.toml`, by the group of the player:

```toml
# conditions.toml
[badge]
all = ["%pumboperms_group% = owner"]
yes = "<img:owner>"
no = "%condition:badge_admin%"

[badge_admin]
all = ["%pumboperms_group% = admin"]
yes = "<img:admin>"
no = "%condition:badge_moderator%"

[badge_moderator]
all = ["%pumboperms_group% = moderator"]
yes = "<img:mod>"
no = "%condition:badge_vip%"

[badge_vip]
all = ["%pumboperms_group% = vip"]
yes = "<img:vip>"
no = "<img:player>"
```

Read it from the top. `[badge]` asks: is the group `owner`? Then the text is the owner badge. If not, `no` hands over to the next condition, and so on. The last `no` is the badge of everyone else. A new rank is one more step in the chain.

`%pumboperms_group%` is the name of the main group of the player, as you typed it in `/pp creategroup`.

Now one name gives the right badge everywhere:

```toml
# tablist.toml
name = "%condition:badge% {name}"

# nametags.toml
prefix = "%condition:badge% "

# scoreboard.toml
lines = [" %condition:badge% &f%player_name%"]

# chat.toml
format = "%condition:badge% &f{name}&7: &f{message}"
```

In `name`, `prefix` and a chat format, the condition is about the player the text is about: each name in the list gets the badge of that player.

A player whose rank changes gets the new badge within 5 seconds, without a reload.

### Without PumboPerms

A condition can ask for a permission in place of a group:

```toml
[badge]
all = ["permission:myserver:badge.vip"]
yes = "<img:vip>"
no = "<img:player>"
```

Any plugin that gives permissions will do; PumboTabasco asks the server every 5 seconds.

### A text badge next to an image badge

Not every rank needs a picture. An outcome is a text like any other:

```toml
[badge_vip]
all = ["%pumboperms_group% = vip"]
yes = "&#6BA539&lVIP"
no = "&7Player"
```

## Order in the player list

The badge does not order the list. `sort-by = "%pumboperms_weight%"` in `tablist.toml` does: players of a group with a higher weight stand higher. Set the weights with `/pp group admin setweight 80`.

## Next

- A light that runs over the badge: [Animations](animations.md#a-badge-made-of-several-images).
- More about conditions: [Conditions](conditions.md).
