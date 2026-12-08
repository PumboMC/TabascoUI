# Features

## The player list

- **Header and footer.** Each line is its own text with colors, fonts, click actions and hover texts. A line ends its own colors, so the next one starts plain. Placeholders show the values of each player: `%pumbotabasco_ping%` in the footer is the ping of the player who reads it.
- **Header and footer by condition.** A design in `tablist.toml` gives its own header and footer to the players for whom its condition holds, for example the staff or players with a slow connection.
- **Names with the rank.** `name = "{prefix}{name}"` shows the rank prefix from PumboPerms before the nick. Without PumboPerms, or for a player with no prefix, you see the bare nick, without a space in front.
- **Order by rank.** Players with a higher weight stand higher; players with the same weight stand by nick. Without PumboPerms the whole list goes by nick.
- **Ping bars.** Pumpkin sends the ping of a player only when the player joins. PumboTabasco reads it every 5 seconds and sends it again when the client would draw other bars.
- **Names after a world change.** Pumpkin loses the names in the list when a player changes world or respawns in another world. PumboTabasco sends them again within a second.
- **Players of the old world, on request.** Pumpkin 0.2.1 and 0.2.2 leave the players of the old world in the list of a player who changed world. With `clean-stale-entries = true` PumboTabasco removes them 3 seconds after the change. It is off: read [what it costs](configuration.md#tablisttoml) first.
- **Worlds of their own.** A world in `disabled-worlds` keeps the list the server sends: no header, no footer, plain names.

## Name tags

- **Prefix, suffix and color above heads.** `nametags.toml` puts a prefix and a suffix around the nick, the rank texts of PumboPerms by default, and gives the nick one of the 16 named colors.
- **Teams of their own.** Each player has a team named `tb_n` and his nick on the scoreboard of every player. The board of the world, which `/team` uses, stays untouched.
- **Teams of others stay.** A player whom an admin or another plugin puts into a team stays in it and shows that team; he is back in his own team within 5 seconds after he leaves it.
- **At most one change a second** for each name tag on each client. A change in between goes with the next one.
- **The order stays.** With name tags on, players with the same weight still stand by nick in the list.
- **Worlds of their own.** Players in a world in `disabled-worlds` have no name tag of PumboTabasco.

## The scoreboard

- **A title over up to 15 lines** on the right of the screen. Each player gets his own, with his values.
- **Boards by condition.** A player sees the first board whose condition holds for him, and no scoreboard when none does.
- **No flicker.** A changed line updates that line alone; the scoreboard is never built again for a change.
- **Built again after a rejoin**, and repaired with `/ui resync`.
- **Players hide it** with `/ui toggle scoreboard`. The choice lasts across restarts.

## The action bar

Off in the shipped file; `features.actionbar = true` turns it on.

- **A line above the hotbar that stays.** The client fades an action bar after 2 seconds; PumboTabasco sends the same line again every 1.5 seconds, so it never fades, and a changed line at once.
- **Lines by condition.** A player sees the first bar whose condition holds for him, with his values, images, animations and gradients.
- **Made for a HUD.** The text goes out exactly as written, so a core shader of the resource pack can find it by a color of its own and move it anywhere on the screen.
- **No empty line at the end.** When the line ends, nothing is sent and the client lets it fade.
- **Room for other plugins.** A plugin that shows its own action bar to a player asks PumboTabasco to pause his for some seconds (`INTEGRATION.md`); after the pause the line comes back at once.
- **Players hide it** with `/ui toggle actionbar`. The choice lasts across restarts.

## Chat

Off in the shipped file; `features.chat = true` turns it on.

- **A format per rank or condition.** A message goes out in the first format of `chat.toml` whose condition holds for the sender, with his rank texts and his values, and with hovers and clicks: the shipped one puts `/msg <nick> ` into the chat box of whoever clicks the name.
- **One line for everyone**, sent as a line of the server to every player whose chat setting shows chat, in every world. Players with "commands only" or "hidden" chat get nothing.
- **What players may write.** A message is text: tags a player writes show as written. Color codes, style codes and clickable links each need a permission. The characters servers draw rank badges with need the permission of styles, so nobody shows a badge that is not his.
- **Links stand out.** A link in chat is white and underlined in the shipped file, whatever the color of the message; `link-style` in `chat.toml` changes it.
- **Mentions.** `@` and the nick of a player online mentions him: he sees the mention highlighted, the others see it as written or in colors of their own. No sound. After `@` the chat box offers the nicks of the players online.
- **Next to PumboAuth, PumboFilter and PumboBans.** The message of a player who has not logged in, who is in the bot check or who is muted is left to the plugin that holds him, whichever plugin loads first.
- **The chat handler waits for nothing.** It calls nothing that waits for a client and asks no permission: the permissions of a player are asked when he joins and again after he writes. Only the suggested nicks go through a call that waits for a client, from the tick task, one player at a time.

## Animations and conditions

- **Animations** in `animations.toml` show texts in turn. Every player sees the same frame at the same time. Write `%animation:<name>%` in any text.
- **Conditions** in `conditions.toml` compare values and check permissions, and show one text or another. Write `%condition:<name>%` in any text; designs and boards choose by them with `when`.
- **No raw placeholders.** A text with an animation or a condition waits until every value it may show has an answer, so a new frame or a new outcome never shows a placeholder as written.
- **Gradients.** `<gradient:…>` colors a text character by character, nicks and values included, and an animation can move it along the text.

## Values of placeholders

- **Ranks straight from PumboPerms.** Rank, prefix, suffix, meta and the weight of the group come from PumboPerms in one message per player, with or without PumpkinPIE.
- **Everything else from PumpkinPIE**, one line per placeholder and player, so a value never adds a click or a hover to your text.
- **Own placeholders.** The players online, the ping of a player, the world of a player and the players in it, TPS, MSPT, the version of Pumpkin, the uptime, the time a player has been online and the memory of the machine, without PumpkinPIE and without a message to another plugin. PumboTabasco registers them with PumpkinPIE too, so other plugins can show them.
- **Without them** your texts still work and a placeholder stays as you wrote it, or disappears with `unresolved = "hide"`. The log says once which placeholder nobody answers.
- **Fallbacks.** `%placeholder|fallback%` shows the fallback while the placeholder has no value. A meta the player lacks in PumboPerms shows nothing, not the raw placeholder.
- **A style from a value.** `<style:%pumboperms_meta:namecolor%>{name}</style>` gives the nick the colors and decorations of a meta, so each player can have his own.
- **No flicker.** A player sees a text only when every value in it has an answer, so nobody sees `%pumboperms_rank%` turn into `Admin` at the join.
- **Only what you use.** PumboTabasco asks only for placeholders your texts show, each at its own interval: 1 second, 5 seconds for ping and ranks.

## Work under load

- **A budget per tick.** Each tick PumboTabasco works for at most `performance.max-ms-per-tick` and leaves the rest for the next tick.
- **What waits first.** When there is more work than time, name tags fall behind first, then names in the list. What a joining player gets first, his own header, scoreboard and name tag included, and the screen of each player go before them.
- **`/ui cpu`** shows where the time goes and what waits, class by class.

## Reloads and repairs

- **`/ui reload`** applies all files or none. An error names the file and the key, and the running configuration stays.
- **No flicker on reload.** A player keeps what he sees until the new texts have all their values, at most 2 seconds, and then gets only what changed.
- **A broken file at the start** gives way to the last set that worked.
- **`/ui parse`** shows a text the way a player sees it and lists what nobody answered.
- **`/ui dump`** and **`/ui resync`** show and repair what a client holds.

## Players on Bedrock

The player list, the name tags and the scoreboard of a Bedrock player stay as the server sends them. A Bedrock player gets the action bar and the lines of chat, as the server turns them into text for his client. Nobody tested this with a Bedrock client yet.

## Images

- **Images in any text.** `<img:coin>` in a text of the files shows `images/coin.png`: in the header and footer, names, name tags, the scoreboard and the formats of chat.
- **A pack built for you.** `/ui pack` builds the resource pack of `images/` and prints the three keys for `pumpkin.toml`. Pumpkin offers the pack to every player who joins.
- **Or in your own pack.** `pack/files/` holds the same files, to copy into the resource pack of the server.
- **The color of the picture.** An image keeps its own colors in any colored text.
- **Only your texts.** A player cannot show an image in chat: images use a font of their own.
- **Off without an address.** With `resource-pack.url` empty, an image shows nothing.

## Export and import

- **The whole configuration in one file.** `/ui export` writes every config file and its schema into one JSON file in `export/`, with the name and SHA-1 of each image.
- **Checked before anything changes.** `/ui import` checks the whole file first, like a reload. A file with an error changes nothing and the reply names the file and the key.
- **A backup of the old files.** The files an import replaces go to `backup/`, a folder per import.
- **Comments at every key.** The imported files get the description of each key above it.
- **Only the difference on the screen.** Players get only what the import changed, as after a reload.
- **For the owner.** Both commands are for operators of level 4.
