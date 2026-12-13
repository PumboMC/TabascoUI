# Rank badges

A badge is a small PNG you draw yourself and show with `<img:name>`. The files of this page are in the [showcase](../../examples/showcase/README.md).

## 1. Draw the image

- **PNG with transparency** (RGBA), at most 256 pixels each way.
- **Name**: lower case letters, digits and `_ . -`. `owner.png` is `<img:owner>`.
- **Size**: one pixel of the file is one pixel of the GUI. A line of text is 9 pixels tall.
- **A badge in a line**: 8 pixels tall, with the bottom row empty. The showcase uses 27 by 8.
- **The same width** for all badges keeps the nicks in line.
- **A taller image** grows upward into the lines above it.

## 2. Build the pack

1. Put the files into `plugins/data/tabasco/images/`.
2. Set the address of the pack in `config.toml` and run `/ui reload`:

   ```toml
   [resource-pack]
   url = "https://example.com/tabasco.zip"
   ```

3. Run `/ui pack`. It writes `pack/tabasco.zip` and prints three keys.
4. Upload the file to the address.
5. Set the three keys under `[resource_pack.java]` in `pumpkin.toml` and restart the server.

- **After every change in `images/`**, do steps 3 to 5 again.
- **Own resource pack?** Copy `pack/files/` into it instead of hosting two.
- A player who declines the pack sees an empty box in place of each image.

## 3. Use it

```toml
# scoreboard.toml
[[boards]]
lines = ["<img:heart> &7Health: &f%tabasco_health%"]
```

- `<img:name>` works in every text of the files, and in the rank texts of PumboPerms.
- A chat message and a value of another plugin show it as written.
- Put the image before a style code: `<img:coin>&l Shop`.

## A badge for each rank

The prefix of a group in PumboPerms can hold the badge. Set it once, in the console:

```
pp group owner meta setprefix 100 "<img:owner> "
pp group admin meta setprefix 80 "<img:admin> "
pp group vip meta setprefix 40 "<img:vip> "
pp group default meta setprefix 1 "<img:player> "
```

Every `{prefix}` shows it: the shipped files have it in the player list, above heads and in chat.

```toml
# tablist.toml
name = "{prefix}{name}"

# nametags.toml
prefix = "{prefix}"
```

- A new rank shows within 5 seconds, without a reload.
- A prefix may hold colors and gradients too: `"<img:vip> &6VIP "`.
- A badge name `images/` lacks shows nothing, and the log names it once.

## A badge with a light

A prefix shows one image. An [animation](animations.md#an-animated-badge) shows several in turn, and a condition picks it by the group:

```toml
# conditions.toml
[badge]
cases = [
  { if = "%pumboperms_group%=owner", show = "%animation:badge_owner%" },
  { if = "%pumboperms_group%=admin", show = "%animation:badge_admin%" },
  { if = "%pumboperms_group%=vip", show = "%animation:badge_vip%" },
]
else = "%animation:badge_player%"
```

```toml
# tablist.toml
name = "%condition:badge% {name}"
```

- The first case that holds wins; `else` is the badge of everyone else.
- A name tag and a chat line show the `rest` text of such an animation, the plain badge a prefix shows too. The showcase keeps the light in the list and on the scoreboard, and the prefix everywhere else.
- A new rank needs a case here and a prefix in PumboPerms.

### Without PumboPerms

Ask for a permission instead of a group:

```toml
[badge]
cases = [{ if = "permission:myserver:badge.vip", show = "<img:vip>" }]
else = "<img:player>"
```

## Order in the list

The badge does not order the list. `sort-by = "%pumboperms_weight%"` in `tablist.toml` does. Set a weight with `/pp group admin setweight 80`.
