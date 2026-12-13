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
lines = ["<img:heart> &7Health: &f%player_health%"]
```

- `<img:name>` works in every text of the files.
- It does not work in a value: a prefix of PumboPerms or a chat message shows it as written.
- Put the image before a style code: `<img:coin>&l Shop`.

## A badge for each rank

A condition picks the badge by the group of the player:

```toml
# conditions.toml
[badge]
conditions = ["%pumboperms_group% = owner"]
true = "<img:owner>"
false = "%condition:badge_admin%"

[badge_admin]
conditions = ["%pumboperms_group% = admin"]
true = "<img:admin>"
false = "%condition:badge_vip%"

[badge_vip]
conditions = ["%pumboperms_group% = vip"]
true = "<img:vip>"
false = "<img:player>"
```

Each `false` hands over to the next condition. The last `false` is the badge of everyone else.

Use it everywhere:

```toml
# tablist.toml
name = "%condition:badge% {name}"

# nametags.toml
prefix = "%condition:badge% "

# chat.toml
format = "%condition:badge% &f{name}&7: &f{message}"
```

A new rank shows within 5 seconds, without a reload.

### Without PumboPerms

Ask for a permission instead of a group:

```toml
[badge]
conditions = ["permission:myserver:badge.vip"]
true = "<img:vip>"
false = "<img:player>"
```

## Order in the list

The badge does not order the list. `sort-by = "%pumboperms_weight%"` in `tablist.toml` does. Set a weight with `/pp group admin setweight 80`.
