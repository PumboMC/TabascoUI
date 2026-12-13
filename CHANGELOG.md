# Changelog

All notable changes to TabascoUI, one section per release. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Before a release the section below gets the version and the date.

## [Unreleased]

First release: the player list, name tags, the scoreboard, the action bar, chat, images, and export and import of the configuration.

### Added

- Header and footer of the player list, each line a text with colors, fonts, clicks and hovers.
- Names in the list with the rank prefix and suffix from PumboPerms (`{prefix}{name}`), bare nicks without it.
- The order of the list by the weight of the rank, then by nick.
- Ping bars that follow the real ping.
- Names that come back within a second after a world change or a respawn.
- Values straight from PumboPerms and from PumpkinPIE, each at its own interval; texts wait for their values instead of showing raw placeholders.
- `%placeholder|fallback%`: a text of its own for a placeholder without a value. A meta key PumboPerms does not have for a player shows nothing instead of the raw placeholder.
- `<style:%placeholder%>…</style>`: the colors and decorations of a value over the text that follows, such as a nick in the color of a meta of PumboPerms.
- `disabled-worlds` for worlds that keep the list of the server.
- `/pt reload`, `/pt parse`, `/pt dump`, `/pt resync` and `/pt version`.
- Name tags: prefix, suffix and the color of the nick above heads, in teams of their own next to the teams of other plugins.
- The scoreboard: a title over up to 15 lines for each player, the board chosen by a condition.
- Animations and conditions for any text, and header and footer chosen by a condition.
- Conditions: expressions under `conditions`, joined by `type = "AND"` or `"OR"`, with a text for `true` and one for `false`. A condition can ask for another one (`%condition:name%=true`), and `cases` with `else` give several outcomes in one table. Expressions take their signs with or without spaces (`%tabasco_ping%>=150`), nothing on the right asks for an empty value, and `contains`, `starts` and `ends` work as words.
- `when` of a design, a board, a bar and a chat format takes expressions in one line too: `%tabasco_world%=the_nether;%tabasco_ping%<100`, with `;` for all of them and `|` for one of them.
- Animations can rest between runs: `pause-ms` shows the `rest` text after the last frame, and `{1..9}` in a frame makes a frame for each number.
- `scroll` in an animation moves a plain text through a window of `width` characters.
- A chat line shows the `rest` text of its animations, and so does a name tag for an animation faster than a second.
- Gradients that move by themselves: `flow=2s` along the text, `sweep=0.9s` with `every=2.7s` as a light that runs through it.
- Gradients in any text, over nicks and values too, that an animation can move.
- Color codes work inside hover texts: `<hover:show_text:'&7Click &fhere'>`.
- A chat format can come in `parts`, each with a hover, a click and a shift-click text of its own; the shipped `chat.toml` uses them.
- Rank texts of PumboPerms (`{prefix}`, `{suffix}`, `%pumboperms_*%`) bring their images, color tags, decorations and gradients, into `<style:…>` too; clicks, hovers and other tags in them show as written.
- `{name}` in every text: in the header, the footer, the scoreboard and the action bar it is the nick of the player who sees it.
- Own placeholders for the nick, the seconds online, the player limit of the server and the health of a player: `%tabasco_name%`, `%tabasco_time_online_seconds%`, `%tabasco_max_players%`, `%tabasco_health%`.
- Own placeholders for the players online, the ping, the world and the players in it, TPS, MSPT, the Pumpkin version, the uptime, the time online and the memory of the machine; other plugins get them through PumpkinPIE.
- The shipped header, footer and scoreboard show the players online and the ping without PumpkinPIE.
- `/pt toggle scoreboard`: a player hides his scoreboard, and the choice lasts across restarts.
- The action bar (off until `features.actionbar = true`): a line above the hotbar chosen by condition, sent again every 1.5 seconds so it never fades, and exactly as written, so a core shader of a resource pack can find it and move it for a HUD. Nothing is sent when it ends. `/pt toggle actionbar` hides it.
- Every message of the plugin in `lang/en.toml` and `lang/pl.toml` of the data folder, the prefix of replies too (`prefix = ""` drops it). An update adds new messages at the end of the file and keeps the texts you changed.
- `actionbar-pause` for other plugins: TabascoUI leaves the action bar of a player alone for some seconds while another plugin shows its own.
- Every player has `tabasco:command` and `tabasco:toggle`, so `/pt`, `/pt version` and `/pt toggle` are open to all players; the other commands stay with operators of level 3, and `/pt export` and `/pt import` with operators of level 4.
- `/pt cpu`: where the time of the plugin goes and what waits to be sent.
- Under load animations drop frames instead of the tick running late, and `/ui cpu` says how many were shown. The reload warns about an animation faster than 250 ms in a header, a footer, a scoreboard or an action bar.
- `commands.aliases` in `config.toml`: the short names of `/tabasco`, `/pt` in the shipped file. Change the list or clear it; `/tabasco` always works. A change applies after a server restart.
- `clean-stale-entries` in `tablist.toml` removes the players of the old world from the list of a player who changed world; off, read the README first.
- Chat, on in the shipped file: a format chosen by a condition, with the rank texts and values of the sender, hovers and clicks, sent as one line to every player whose chat setting shows chat.
- Color codes, style codes and clickable links in chat, each with a permission of its own; tags a player writes stay text, and the characters servers draw rank badges with need the permission of styles.
- Links in chat have a look of their own, white and underlined in the shipped file, whatever the color of the message; `link-style` in `chat.toml` changes it.
- Mentions with `@`: the mentioned player sees the mention highlighted, without a sound. With `suggestions = true` in `[mentions]`, `@` offers the nicks of the players online.
- A mention can have colors of its own for everyone but the mentioned player, such as white for all while he keeps the highlight: `others` in `[mentions]` of `chat.toml`.
- The message of a player who has not logged in (PumboAuth), who is in the bot check (PumboFilter) or who is muted (PumboBans) is left to that plugin.
- Images in texts: `<img:name>` shows `images/name.png` through a resource pack. `/pt pack` builds the pack, writes its files loose too and prints the three keys for `pumpkin.toml`.
- An image keeps its character in `pack/glyphs.json` while others are added or removed, so a player with an older pack misses only the new image; `/ui export` and `/ui import` carry the characters.
- The first start writes `images/` with an example image and `pack/`, each with a `README.txt` that says what goes there.
- `/pt export` writes the whole configuration, with the schema of every file, to one file in `export/`. `/pt import` checks such a file whole, keeps the old files in `backup/` and writes the new ones with a comment above every key.
- Tab completes `/ui`: the subcommands, `scoreboard` and `actionbar` after `toggle`, and the nicks of the players online where a command takes a player; a selector such as `@a` works in place of a player.

### Changed

- New chat look, the same as the other Pumbo plugins in TabascoUI's own colours: replies to `/ui` start with `[UI]`, the help is one panel with the name in a flame, the version and `/ui`, and `/ui version` is a panel. What a player hides or shows for himself starts with a dot, or with the server's own `prefix` (empty by default).
- `/ui dump` is a panel with fields, and a reload with warnings answers in one line.
- `/ui cpu` is a panel: the share of each part of the work as a meter from yellow to red, and what waits by class, with the oldest in the hover.
- A new install gets `/ui` as the short name of `/tabasco` instead of `/pt`; a server whose `config.toml` already lists `pt` keeps `/pt` until the list changes.
