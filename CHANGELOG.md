# Changelog

All notable changes to TabascoUI, one section per release. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Before a release the section below gets the version and the date.

## [0.1.0-beta] - 2026-12-18

First release: the player list, name tags, the scoreboard, the action bar, chat, images, and export and import of the configuration, for Pumpkin 0.3.0 (Minecraft 26.4).

### Added

- Header and footer of the player list, each line a text with colors, fonts, clicks and hovers, and designs that replace them for the players a condition holds for.
- Names in the list with the rank prefix and suffix from PumboPerms (`{prefix}{name}`), bare nicks without it.
- The order of the list by the weight of the rank, then by nick.
- Ping bars that follow the real ping.
- Names that come back within a second after a world change or a respawn.
- `disabled-worlds` for worlds that keep the list of the server.
- `[advanced]` in `config.toml` for what most servers never change: `max-ms-per-tick`, the work of the plugin in one tick, and `clean-stale-entries`, which removes the players of the old world from the list of a player who changed world.
- Name tags: prefix, suffix and the color of the nick above heads, in teams of their own next to the teams of other plugins.
- The scoreboard: a title over up to 15 lines for each player, the board chosen by a condition. `/ui toggle scoreboard` hides it for the player who types it, and the choice lasts across restarts.
- The action bar (off until `features.actionbar = true`): a line above the hotbar chosen by condition, sent again every 1.5 seconds so it never fades, and exactly as written, so a core shader of a resource pack can find it and move it for a HUD. Nothing is sent when it ends. `/ui toggle actionbar` hides it.
- Chat, on in the shipped file: a format chosen by a condition, as one line or in `parts` with a hover, a click and a shift-click text each, with the rank texts and values of the sender, sent as one line to every player whose chat setting shows chat. The shipped `chat.toml` uses parts.
- Color codes, style codes and clickable links in chat, each with a permission of its own; tags a player writes stay text, and the characters servers draw rank badges with need the permission of styles.
- Links in chat have a look of their own, white and underlined in the shipped file, whatever the color of the message; `link-style` in `chat.toml` changes it.
- Mentions with `@`: the mentioned player sees the mention highlighted, without a sound. `others` in `[mentions]` gives the mention colors of its own for everyone else, and with `suggestions = true` `@` offers the nicks of the players online.
- The message of a player who has not logged in (PumboAuth), who is in the bot check (PumboFilter) or who is muted (PumboBans) is left to that plugin.
- Values straight from PumboPerms and from PumpkinPIE, each at its own interval; texts wait for their values instead of showing raw placeholders.
- Own placeholders for the players online and in a world, the player limit, the ping, the world, the nick, the health, the time online (also in seconds), TPS, MSPT, the Pumpkin version, the uptime and the memory of the machine; other plugins get them through PumpkinPIE. The shipped header, footer and scoreboard need no other plugin.
- `{name}` in every text: in names, name tags and chat the player the text is about, in the header, the footer, the scoreboard and the action bar the player who sees it.
- Short forms for the values written most: `{online}`, `{ping}`, `{world}`, `{rank}` and `{group}`, next to `{name}`, `{prefix}` and `{suffix}`.
- `%placeholder|fallback%`: a text of its own for a placeholder without a value. A meta key PumboPerms does not have for a player shows nothing instead of the raw placeholder.
- Rank texts of PumboPerms (`{prefix}`, `{suffix}`, `%pumboperms_*%`) bring their images, color tags, decorations and gradients; clicks, hovers and other tags in them show as written.
- `<style:%placeholder%>…</style>`: the colors, decorations and gradient of a value over the text that follows, such as a nick in the color of a meta of PumboPerms.
- Color codes work inside hover texts: `<hover:show_text:'&7Click &fhere'>`.
- Gradients in any text, over nicks and values too. `flow=2s` moves one along the text, and `sweep=0.9s` with `every=2.7s` runs a light through it.
- Animations for any text, the same frame for every player at a time: `pause-ms` shows a `rest` text between runs, `{1..9}` in a frame makes a frame for each number, and `scroll` moves a plain text through a window of `width` characters. A chat line shows the `rest` text, and so does a name tag for an animation faster than a second.
- Conditions for any text and for `when`: expressions under `conditions`, joined by `type = "AND"` or `"OR"`, with a text for `true` and one for `false`. A condition can ask for another one by the text it shows (`%condition:name%=true` for one without texts of its own), and `cases` with `else` give several outcomes in one table. Expressions take their signs with or without spaces (`%tabasco_ping%>=150`), nothing on the right asks for an empty value, and `contains`, `starts` and `ends` work as words.
- `when` of a design, a board, a bar and a chat format takes expressions in one line too: `%tabasco_world%=the_nether;%tabasco_ping%<100`, with `;` for all of them and `|` for one of them.
- Images in texts: `<img:name>` shows `images/name.png` through a resource pack. `/ui pack` builds the pack, writes its files loose too and prints the three keys for `pumpkin.toml`.
- An image keeps its character in `pack/glyphs.json` while others are added or removed, so a player with an older pack misses only the new image.
- The first start writes `images/` with an example image and `pack/`, each with a `README.txt` that says what goes there.
- `/ui`, short for `/tabasco`, lists the commands a player may use in one panel: hover one for its details, click it to type it. `/ui version`, `/ui reload`, `/ui parse`, `/ui dump`, `/ui resync`, `/ui cpu`, `/ui toggle`, `/ui pack`, `/ui export` and `/ui import`.
- Every line of a panel of `/ui` starts with `[UI]`, and a reply of one line, like what a player hides or shows for himself, starts with a dot or with the server's own `prefix`. `/ui version`, `/ui dump` and `/ui cpu` answer in panels, and a reload with warnings answers in one line.
- `/ui cpu`: where the time of the plugin goes, as a meter for each part of the work, and what waits to be sent.
- Every player has `tabasco:command` and `tabasco:toggle`, so `/ui`, `/ui version` and `/ui toggle` are open to all players; the other commands stay with operators of level 3, and `/ui export` and `/ui import` with operators of level 4.
- `commands.aliases` in `config.toml`: the short names of `/tabasco`, `/ui` in the shipped file. Change the list or clear it; `/tabasco` always works. A change applies after a server restart.
- Tab completes `/ui`: the subcommands, `scoreboard` and `actionbar` after `toggle`, and the nicks of the players online where a command takes a player; a selector such as `@a` works in place of a player.
- `/ui export` writes the whole configuration, with the schema of every file and the characters of the images, to one file in `export/`. `/ui import` checks such a file whole, keeps the old files in `backup/` and writes the new ones with a comment above every key.
- Every message of the plugin in `lang/en.toml` and `lang/pl.toml` of the data folder, the prefix of replies too (`prefix = ""` drops it). An update adds new messages at the end of the file and keeps the texts you changed.
- `actionbar-pause` for other plugins: TabascoUI leaves the action bar of a player alone for some seconds while another plugin shows its own.
- Under load animations drop frames instead of the tick running late, and `/ui cpu` says how many were shown. The reload warns about an animation or a moving gradient faster than 250 ms in a header, a footer, a scoreboard or an action bar, and about names and name tags that change more often than every 5 s.

[0.1.0-beta]: https://github.com/PumboMC/TabascoUI/releases/tag/v0.1.0-beta
