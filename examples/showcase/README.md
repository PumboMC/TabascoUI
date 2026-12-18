# The showcase

A whole configuration to copy: a player list with a logo, rank badges, nicks in colors and gradients, name tags with health, a scoreboard that changes with the world, and a chat line you can hover and click. The [guides](../../docs/guides/README.md) explain each part.

| File | What is in it |
| --- | --- |
| `config.toml` | all features on, chat too |
| `tablist.toml` | header with the logo and an animated title, footer with the ping, another look in the nether and in the end |
| `nametags.toml` | the badge before the nick, a heart and the health after it |
| `scoreboard.toml` | four boards: the nether, the end, the first minute, the main one |
| `chat.toml` | one format in four parts with hovers and clicks, mentions in orange |
| `animations.toml` | every animation the other files use |
| `conditions.toml` | the badge, the crown and the colors, by rank, meta, world, ping and health |
| `images/` | 69 PNG files: badges, the crown, the logo, a pepper, a heart |

## What it needs

- TabascoUI on Pumpkin 0.3.0.
- [PumboPerms](https://github.com/PumboMC/PumboPerms) 1.1.0 or newer, for the ranks.
- A place to host one file, the resource pack.

## Copy it

1. Keep a copy of your own files.
2. Copy the seven `.toml` files and the `images` folder into `plugins/data/tabasco/`, or unpack `TabascoUI-showcase-<version>.zip` from [the release](https://github.com/PumboMC/TabascoUI/releases/latest) there.
3. Put the address of the pack into `resource-pack.url` in `config.toml`.
4. Start the server (or run `/ui reload`), then run `/ui pack`.
5. Upload `pack/tabasco.zip` to the address. Set the three printed keys under `[resource_pack.java]` in `pumpkin.toml` and restart.
6. Join and accept the pack.

`/ui pack` warns that the logo images are taller than a line. That is meant.

## Ranks

The badges go by the name of the group: `owner`, `admin`, `moderator`, `vip`, and `player` for everyone else. Run these in the console:

```
pp creategroup vip
pp group vip setweight 40
pp group vip setdisplayname VIP
pp group vip permission set tabasco:chat.color
pp creategroup moderator
pp group moderator setweight 60
pp group moderator setdisplayname Moderator
pp group moderator parent add vip
pp group moderator permission set minecraft:command.kick
pp group moderator permission set tabasco:chat.format
pp creategroup admin
pp group admin setweight 80
pp group admin setdisplayname Admin
pp group admin parent add moderator
pp group admin permission set tabasco:reload
pp group admin permission set tabasco:chat.link
pp creategroup owner
pp group owner setweight 100
pp group owner setdisplayname Owner
pp group owner permission set *
pp group default setdisplayname Player
```

The prefix of each group is its badge, above heads and in chat:

```
pp group owner meta setprefix 100 "<img:owner> "
pp group admin meta setprefix 80 "<img:admin> "
pp group moderator meta setprefix 60 "<img:mod> "
pp group vip meta setprefix 40 "<img:vip> "
pp group default meta setprefix 1 "<img:player> "
```

In the list and on the scoreboard `badge` of `conditions.toml` shows the badge with its light. A new rank needs both: a prefix and a case in `badge`.

Try the looks on a player:

```
pp user Steve parent set admin
pp user Steve meta set crown yes
pp user Steve meta set namecolor "&#3FD0FF&l"
pp user Steve meta set namecolor "<gradient:#3FD0FF:#A855F7>"
pp user Steve meta set namecolor "<gradient:#FF5740:#FFB540:#FF5740:flow=2s>"
```

`namecolor` takes color codes, a color tag or a gradient, also one that flows. Without it the nick is white.

## Warnings at the reload

`/ui reload` prints fourteen warnings with these files. They are expected: the showcase animates names, the header and the titles.

- `tablist.toml: name` and `nametags.toml: suffix` change more often than every 5 s.
- Lines 4 to 6 of the header, line 4 of both designs, the titles of the four boards and the badge line of three of them change more often than every 250 ms.

To make it lighter, take the motion out of names and the health out of name tags:

```toml
# tablist.toml
name = "{prefix}{name}"
```

```toml
# config.toml, under [placeholders.refresh]
tabasco_health = 5000
```

Give the other animations an `interval-ms` of 250 or more.

## Make it yours

- Replace `images/logo.png`, `logo_hop1.png` and `logo_hop2.png` with your logo.
- Change the words in the `title` and `tips` animations.
- Draw your own badges: [Rank badges](../../docs/guides/rank-badges.md).
- After any change in `images/`, run `/ui pack` again and update the file and its `sha1`.
