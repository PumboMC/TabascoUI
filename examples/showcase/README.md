# The showcase

A whole configuration to copy: the player list with a logo that hops, rank badges with a light running over them, nicks in gradients, a crown, name tags with a heart and the health, a scoreboard that changes with the world, and a chat line you can hover and click. The [guides](../../docs/guides/README.md) explain every part of it.

| File | What is in it |
| --- | --- |
| `config.toml` | all four features on, chat too |
| `tablist.toml` | header with the logo, an animated title, a flowing bar and tips; footer with the ping in colors; another look in the nether and in the end |
| `nametags.toml` | the badge before the nick, the crown, a heart and the health after it |
| `scoreboard.toml` | four boards: the nether, the end, the first minute online, and the main one |
| `chat.toml` | one format with hovers and clicks, mentions in orange |
| `animations.toml` | every animation the other files use |
| `conditions.toml` | which badge, which nick, which color, by rank, meta, world and health |
| `images/` | 74 small PNG files: badges and their frames, the crown, the logo, a pepper, a heart |

## What it needs

- PumboTabasco on Pumpkin 0.2.1 or 0.2.2.
- [PumboPerms](https://github.com/PumboMC/PumboPerms) 1.1.0 or newer, for the ranks, the order in the list and the meta of the nicks.
- PumpkinPIE, for `%player_health%`, `%player_name%` and `%server_max_players%`.
- A place to host one file, the resource pack, at an address players can reach.

Without PumboPerms every player has the badge of `player` and a white nick. Without PumpkinPIE the health, the nick on the scoreboard and the number of slots are left out.

## Copy it

1. Stop the server, or be ready for `/ui reload`. Keep a copy of your own files.
2. Copy the seven `.toml` files and the `images` folder into `plugins/data/pumbotabasco/`, over the files there.
3. In `config.toml`, put the address where the pack will be into `resource-pack.url`, for example `https://example.com/pumbotabasco.zip`.
4. Start the server (or run `/ui reload`), then run `/ui pack`. It writes `pack/pumbotabasco.zip` and prints three keys.
5. Put `pack/pumbotabasco.zip` at the address. Set the three printed keys under `[resource_pack.java]` in `pumpkin.toml` and restart the server.
6. Join and accept the pack. Without it the images show as empty boxes.

`/ui pack` warns that the three logo images are taller than a line. That is meant: the logo covers four lines of the header.

## Ranks

The badges go by the name of the group: `owner`, `admin`, `moderator`, `vip`, and the badge of `player` for everyone else. These commands make the groups; run them in the console, or in the game with `/` in front:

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

Then give a rank and try the looks of a nick on a player, here Steve:

```
pp user Steve parent set admin
pp user Steve meta set nickstyle fire
pp user Steve meta set crown yes
pp user Steve meta set namecolor "&#3FD0FF&l"
```

`nickstyle` takes `fire` (a gradient that flows) and `ice` (a gradient that stands). `namecolor` works for a player without a `nickstyle`. A change shows within 5 seconds. `pp user Steve meta unset nickstyle` takes it back.

The showcase does not use the prefix of a group: the badge is an image, and a prefix from PumboPerms cannot carry one. See [Rank badges](../../docs/guides/rank-badges.md#a-badge-for-each-rank).

## The warnings at the reload

`/ui reload` prints fifteen warnings with these files:

| Key | Why |
| --- | --- |
| `tablist.toml: name` | the badge, the flowing nick and the crown are animations |
| `nametags.toml: prefix` | the badge is brighter for a second in five |
| `nametags.toml: suffix` | the crown turns once a second, and the health is asked once a second |
| `tablist.toml: header[3]`, `header[4]`, `header[5]`, and `header[3]` of both designs | the logo hops every 100 ms, a light runs over the title every 90 ms, the bar flows every 200 ms |
| `scoreboard.toml: title` of all four boards | the pepper hops every 100 ms, and on two boards a light runs over the title |
| `scoreboard.toml: lines[1]` of three boards | a light runs over the badge every 80 ms |

A name in the list and a name tag are the same for everyone who sees them, so each new frame goes to every player for every player. With 20 players that is fine. With 200 it is a lot of traffic, and PumboTabasco lets name tags and names fall behind to keep the server smooth (`/ui cpu` shows it). For a big server take the motion out of the name and the name tag:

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

```toml
# conditions.toml: the fire nick stands still
[nick]
all = ["%pumboperms_meta:nickstyle% = fire"]
yes = "<gradient:#FF5740:#FFB540:#FF5740>{name}</gradient>"
no = "%condition:nick_ice%"
```

The header, the footer and the scoreboard are another matter: the server builds them for each player on his own, so one frame is one text for each player. Frames faster than 250 ms are fine for a few dozen players. With more, PumboTabasco shows fewer of them to keep the tick on time, and `/ui cpu` says how many were shown; `performance.max-ms-per-tick` in `config.toml` gives them more time. For a big server give the animations of these texts an `interval-ms` of 250 or more; with the changes above, the reload is then free of warnings.

## Make it yours

- Replace `images/logo.png`, `logo_hop1.png` and `logo_hop2.png` with your logo, and the words in the `title` and `tips` animations with your own.
- Draw your own badges: [Rank badges](../../docs/guides/rank-badges.md).
- After any change in `images/`, run `/ui pack` again, put the new file at the address and set the new `sha1` before the next restart.
