# The showcase

A whole configuration to copy: a player list with a logo, rank badges, nicks in gradients, name tags with health, a scoreboard that changes with the world, and a chat line you can hover and click. The [guides](../../docs/guides/README.md) explain each part.

| File | What is in it |
| --- | --- |
| `config.toml` | all features on, chat too |
| `tablist.toml` | header with the logo and an animated title, footer with the ping, another look in the nether and in the end |
| `nametags.toml` | the badge before the nick, a heart and the health after it |
| `scoreboard.toml` | four boards: the nether, the end, the first minute, the main one |
| `chat.toml` | one format with hovers and clicks, mentions in orange |
| `animations.toml` | every animation the other files use |
| `conditions.toml` | which badge, nick and color, by rank, meta, world and health |
| `images/` | 74 PNG files: badges, the crown, the logo, a pepper, a heart |

## What it needs

- TabascoUI on Pumpkin 0.2.1 or 0.2.2.
- [PumboPerms](https://github.com/PumboMC/PumboPerms) 1.1.0 or newer, for the ranks.
- PumpkinPIE, for `%player_health%`, `%player_name%` and `%server_max_players%`.
- A place to host one file, the resource pack.

## Copy it

1. Keep a copy of your own files.
2. Copy the seven `.toml` files and the `images` folder into `plugins/data/pumbotabasco/`.
3. Put the address of the pack into `resource-pack.url` in `config.toml`.
4. Start the server (or run `/ui reload`), then run `/ui pack`.
5. Upload `pack/pumbotabasco.zip` to the address. Set the three printed keys under `[resource_pack.java]` in `pumpkin.toml` and restart.
6. Join and accept the pack.

`/ui pack` warns that the logo images are taller than a line. That is meant.

## Ranks

The badges go by the name of the group: `owner`, `admin`, `moderator`, `vip`, and `player` for everyone else. Run these in the console:

```
pp creategroup vip
pp group vip setweight 40
pp group vip setdisplayname VIP
pp group vip permission set pumbotabasco:chat.color
pp creategroup moderator
pp group moderator setweight 60
pp group moderator setdisplayname Moderator
pp group moderator parent add vip
pp group moderator permission set minecraft:command.kick
pp group moderator permission set pumbotabasco:chat.format
pp creategroup admin
pp group admin setweight 80
pp group admin setdisplayname Admin
pp group admin parent add moderator
pp group admin permission set pumbotabasco:reload
pp group admin permission set pumbotabasco:chat.link
pp creategroup owner
pp group owner setweight 100
pp group owner setdisplayname Owner
pp group owner permission set *
pp group default setdisplayname Player
```

Try the looks on a player:

```
pp user Steve parent set admin
pp user Steve meta set nickstyle fire
pp user Steve meta set crown yes
pp user Steve meta set namecolor "&#3FD0FF&l"
```

`nickstyle` takes `fire` and `ice`. `namecolor` works for a player without a `nickstyle`.

## Warnings at the reload

`/ui reload` prints fifteen warnings with these files. They are expected: the showcase animates names, name tags and titles.

To make it lighter, take the motion out of names and name tags:

```toml
# tablist.toml
name = "%condition:badge_still% %condition:nick%"

# nametags.toml
prefix = "%condition:badge_still% "
suffix = " <img:heart>%condition:health%"
```

```toml
# config.toml, under [placeholders.refresh]
player_health = 5000
```

Give the other animations an `interval-ms` of 250 or more.

## Make it yours

- Replace `images/logo.png`, `logo_hop1.png` and `logo_hop2.png` with your logo.
- Change the words in the `title` and `tips` animations.
- Draw your own badges: [Rank badges](../../docs/guides/rank-badges.md).
- After any change in `images/`, run `/ui pack` again and update the file and its `sha1`.
