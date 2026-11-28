# Features

## The player list

- **Header and footer.** Each line is its own text with colors, fonts, click actions and hover texts. A line ends its own colors, so the next one starts plain. Placeholders show the values of each player: `%player_ping%` in the footer is the ping of the player who reads it.
- **Names with the rank.** `name = "{prefix}{name}"` shows the rank prefix from PumboPerms before the nick. Without PumboPerms, or for a player with no prefix, you see the bare nick, without a space in front.
- **Order by rank.** Players with a higher weight stand higher; players with the same weight stand by nick. Without PumboPerms the whole list goes by nick.
- **Ping bars.** Pumpkin sends the ping of a player only when the player joins. PumboTabasco reads it every 5 seconds and sends it again when the client would draw other bars.
- **Names after a world change.** Pumpkin loses the names in the list when a player changes world or respawns in another world. PumboTabasco sends them again within a second.
- **Worlds of their own.** A world in `disabled-worlds` keeps the list the server sends: no header, no footer, plain names.

## Values of placeholders

- **Ranks straight from PumboPerms.** Rank, prefix, suffix, meta and the weight of the group come from PumboPerms in one message per player, with or without PumpkinPIE.
- **Everything else from PumpkinPIE**, one line per placeholder and player, so a value never adds a click or a hover to your text.
- **Without them** your texts still work and a placeholder stays as you wrote it, or disappears with `unresolved = "hide"`. The log says once which placeholder nobody answers.
- **No flicker.** A player sees a text only when every value in it has an answer, so nobody sees `%pumboperms_rank%` turn into `Admin` at the join.
- **Only what you use.** PumboTabasco asks only for placeholders your texts show, each at its own interval: 1 second, 5 seconds for ping and ranks.

## Reloads and repairs

- **`/pt reload`** applies all files or none. An error names the file and the key, and the running configuration stays.
- **No flicker on reload.** A player keeps what he sees until the new texts have all their values, at most 2 seconds, and then gets only what changed.
- **A broken file at the start** gives way to the last set that worked.
- **`/pt parse`** shows a text the way a player sees it and lists what nobody answered.
- **`/pt dump`** and **`/pt resync`** show and repair what a client holds.

## Players on Bedrock

The player list of a Bedrock player stays as the server sends it. Nobody tested this with a Bedrock client yet.

## Coming later

Name tags, the scoreboard, the action bar, chat formats and images follow in later releases. The switches for them are in `config.toml` already and change nothing in this release.
