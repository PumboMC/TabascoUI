# L15: chat (test T4 with the real plugin), next to PumboAuth, PumboFilter and
# PumboBans, in both load orders. With chat on, a message reaches every bot as
# one system line (no line of the server), the line carries the hover and the
# click of the shipped format, a mentioned bot gets the mention highlighted, a
# bot in "commands only" or "hidden" chat gets nothing, six messages in a row
# keep everyone connected, and the console gets `<chat>`. The message of a bot
# that has not logged in (PumboAuth), of one in the bot check (PumboFilter)
# and of a muted one (PumboBans) reaches nobody and is not written as
# `<chat>`; with TabascoUI first it names the plugin that holds it, and
# after `plugin unload pumboauth` PumboFilter alone holds the bot in the check.
# A mention of a bot whose client stopped reading leaves `tick gap max` below
# 200 ms. With TabascoUI first, a format in parts brings a hover of two lines
# with codes, a copy, an insertion, a command and an address with `&`, and a
# message with `'` and `<` stays as written.
#
#   PUMBOAUTH_WASM=... PUMBOFILTER_WASM=... PUMBOBANS_WASM=... python3 l15.py <version> <port> [work dir]
#
# Two servers on <port> and <port>+1. In the first TabascoUI starts with the
# server and the three others come with `plugin load`, so its chat handler runs
# first; in the second it is the other way round. Pumpkin runs blocking
# handlers in the order the plugins loaded.
import asyncio, glob, os, re, shutil, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, now, plain, texts  # noqa: E402
from stall import StallBot  # noqa: E402

OTHERS = {name: os.environ.get(var, '') for name, var in
          [('pumboauth', 'PUMBOAUTH_WASM'), ('pumbofilter', 'PUMBOFILTER_WASM'), ('pumbobans', 'PUMBOBANS_WASM')]}
EXTRA = ''.join(f'\n[plugins.overrides.{name}]\nenabled = true\nallowed_permissions = ["fs.read.data", "fs.write.data"]\n'
                f'blocked_permissions = []\n' for name in OTHERS)
PASSWORD = 'Kq7mZ2xw'
# Bots that pass PumboFilter and log in with PumboAuth; TbGamma passes the
# filter and never logs in; TbFilt stays in the bot check.
FREE = ['TbAlfa', 'TbBeta', 'TbDelta', 'TbEcho']
FILTER_CONFIG = 'filter:\n  whitelist: [{}]\nclient-check:\n  enabled: false\n'.format(
    ', '.join(f'"{n}@127.0.0.1"' for n in FREE + ['TbGamma', 'TbStall']))
AUTH_CONFIG = 'auth:\n  ip-registrations-max: 50\n'
CHAT = ('system_chat', 'disguised_chat', 'player_chat')
ASSETS = os.path.join(live.REPO, 'plugins/tabasco-pumpkin/assets')
SHIPPED = open(os.path.join(ASSETS, 'config.toml')).read()


def lines(bot, t0, needle=''):
    """(packet, visible text, fields) of every chat packet since `t0` that holds `needle`."""
    out = []
    for t, n, f in bot.since(t0, *CHAT):
        content = f.get('content') if n == 'system_chat' else f.get('message') or f.get('unsigned')
        text = plain(content) if not isinstance(content, str) else content
        if needle in text:
            out.append((n, text, f))
    return out


def name_node(content, nick):
    """The style of the node of the nick in a line: its click and its hover."""
    for text, st in texts(content):
        if text == nick:
            return st.get('click_event') or {}, st.get('hover_event') or {}
    return {}, {}


PARTS = '''
[[formats]]
parts = [
  { text = "&f{name}", hover = ["&6Line one &lbold", "&7Line two"], copy = "copied {name}", insert = "{name}" },
  { text = " [run]", run = "/ui toggle scoreboard" },
  { text = " [url]", url = "https://example.com/?a=1&ref=2" },
  { text = " &8» &7{message}" },
]
'''


def styled(c, style=None):
    """(text, style inherited from the parents, insertion too) of every node of a component."""
    style = dict(style or {})
    if isinstance(c, list):
        for x in c:
            yield from styled(x, style)
        return
    if not isinstance(c, dict):
        yield str(c), style
        return
    style.update({k: c[k] for k in ('color', 'bold', 'click_event', 'hover_event', 'insertion') if k in c})
    yield str(c.get('text', c.get('', ''))), style
    for x in c.get('extra', []):
        yield from styled(x, style)


def at(content, text):
    """The style of the first node whose text is `text`."""
    return next((st for t, st in styled(content) if t == text), {})


def yellow(content):
    return [text for text, st in texts(content) if str(st.get('color', '')).lower() in ('yellow', '#ffff55')]


async def say(bot, message, wait=1.0):
    t0 = now()
    bot.chat(message)
    await bot.w.drain()
    await asyncio.sleep(wait)
    return t0


async def run(checks, version, port, work, tabasco_first):
    tag = 'TabascoUI first' if tabasco_first else 'TabascoUI last'
    others = list(OTHERS.values())
    at_start, later = ([live.PLUGIN], others) if tabasco_first else (others, [live.PLUGIN])
    s = live.Server(f"l15-{'a' if tabasco_first else 'b'}-{version}", version, port, at_start, work, extra=EXTRA)
    for plugin, text in [('pumbofilter', FILTER_CONFIG), ('pumboauth', AUTH_CONFIG)]:
        os.makedirs(os.path.join(s.dir, 'plugins', 'data', plugin), exist_ok=True)
        open(os.path.join(s.dir, 'plugins', 'data', plugin, 'config.yml'), 'w').write(text)
    for p in later:
        shutil.copy(p, s.dir)
    await s.start()
    bots = []
    try:
        for p in later:
            pos = s.mark()
            await s.cmd(f'plugin load {os.path.basename(p)}')
            name = 'tabasco' if p == live.PLUGIN else next(n for n, f in OTHERS.items() if f == p)
            checks.add(f'{tag}: plugin load {name}', await s.found(f'Loaded {name} (', 15, pos))
        data = os.path.dirname(glob.glob(os.path.join(s.dir, '**', 'tabasco', 'config.last-good'), recursive=True)[0])
        open(os.path.join(data, 'config.toml'), 'w').write(SHIPPED.replace('chat = false', 'chat = true '))
        pos = s.mark()
        await s.cmd('ui reload')
        checks.add(f'{tag}: chat turned on with /ui reload', await s.found('Configuration reloaded', 5, pos))

        bots = await join(port, *FREE, 'TbGamma')
        alfa, beta, delta, echo, gamma = bots
        stall = StallBot('TbStall', port)
        stall.task = asyncio.ensure_future(stall.run())
        await asyncio.wait_for(stall.in_game.wait(), 60)
        bots.append(stall)
        for b in [alfa, beta, delta, echo, stall]:
            b.command(f'register {PASSWORD} {PASSWORD}')
            await b.w.drain()
        await asyncio.sleep(3)
        filt = await join(port, 'TbFilt')
        bots.append(filt)
        free = [alfa, beta, delta, echo, stall]
        receivers = free + [gamma, filt]

        # A message of a free bot: one system line for every free bot, with the hover and the click of the format.
        pos = s.mark()
        t0 = await say(alfa, 'hello <b>bold</b> &cred')
        got = {b.name: lines(b, t0, 'hello <b>') for b in receivers}
        system = [b.name for b in free if [n for n, _, _ in got[b.name]] == ['system_chat']]
        print(f'  held bots got: {[(b.name, [n for n, _, _ in got[b.name]]) for b in (gamma, filt)]}')
        checks.add(f'{tag}: every free bot gets one system line and no line of the server {sorted(system)}',
                   len(system) == len(free))
        text = got['TbBeta'][0][1] if got['TbBeta'] else ''
        checks.add(f'{tag}: the line as written {text!r}', text == 'TbAlfa » hello <b>bold</b> &cred')
        click, hover = name_node(got['TbBeta'][0][2]['content'], 'TbAlfa') if got['TbBeta'] else ({}, {})
        checks.add(f'{tag}: the name carries the click and the hover of the format {click} {plain(hover.get("value"))!r}',
                   click.get('action') == 'suggest_command' and click.get('command') == '/msg TbAlfa '
                   and hover.get('action') == 'show_text' and plain(hover.get('value')) == 'Click to write to TbAlfa')
        checks.add(f'{tag}: the console gets <chat>', bool(s.lines_since(pos, r'<chat> TbAlfa: hello <b>bold</b> &cred')))

        # A mention: the mentioned bot sees it highlighted, the others do not.
        t0 = await say(alfa, 'hey @tbdelta look')
        marked = {b.name: yellow(l[0][2]['content']) for b in free for l in [lines(b, t0, 'hey @')] if l}
        checks.add(f'{tag}: only the mentioned bot sees the mention highlighted {marked}',
                   len(marked) == len(free) and marked.get('TbDelta') == ['@tbdelta']
                   and all(not v for k, v in marked.items() if k != 'TbDelta'))

        # The chat setting of a receiver (T4).
        for mode, label in [(1, 'commands only'), (2, 'hidden')]:
            delta.set_chat_mode(mode)
            await delta.w.drain()
            await asyncio.sleep(0.5)
            t0 = await say(alfa, f'not for delta {mode}')
            checks.add(f'{tag}: a bot in "{label}" chat gets nothing, the others do',
                       not lines(delta, t0, 'not for delta') and len(lines(echo, t0, 'not for delta')) == 1)
        delta.set_chat_mode(0)
        await delta.w.drain()
        await asyncio.sleep(0.5)
        t0 = now()
        for i in range(6):
            alfa.chat(f'burst {i}')
            await alfa.w.drain()
            await asyncio.sleep(0.25)
        await asyncio.sleep(1)
        burst = [text for _, text, _ in lines(delta, t0, 'burst')]
        checks.add(f'{tag}: six messages in a row, six lines {len(burst)}', len(burst) == 6)

        # Held players: nothing reaches anybody, nothing is written as <chat>.
        await s.cmd('mute TbBeta')
        await asyncio.sleep(1)
        for bot, who, secret in [(gamma, 'not logged in', 'gamma secret'), (filt, 'in the bot check', 'filt secret'),
                                 (beta, 'muted', 'beta secret')]:
            pos = s.mark()
            t0 = await say(bot, secret, 1.5)
            leaked = [b.name for b in receivers if b is not bot and lines(b, t0, secret)]
            logged = s.lines_since(pos, f'<chat> .*{secret}')
            left = s.lines_since(pos, f'chat message of {bot.name} is left to')
            print(f'  {who}: {left[-1:] or "TabascoUI saw the event cancelled already"}')
            checks.add(f'{tag}: the message of a bot {who} reaches nobody {leaked} and is not written {logged}',
                       not leaked and not logged)
            if tabasco_first:
                checks.add(f'{tag}: TabascoUI left the message of the bot {who} to the other plugin', bool(left))
        if tabasco_first:
            # PumboAuth answers first for every bot it does not know; without it PumboFilter has to. PumboFilter
            # takes the message for an answer to its CAPTCHA and closes the connection of the bot.
            await s.cmd('plugin unload pumboauth')
            await asyncio.sleep(1)
            pos = s.mark()
            t0 = await say(filt, 'filt again', 1.5)
            leaked = [b.name for b in receivers if b is not filt and lines(b, t0, 'filt again')]
            left = s.lines_since(pos, 'chat message of TbFilt is left to pumbofilter')
            checks.add(f'{tag}: without PumboAuth, PumboFilter holds the bot in the bot check {left[-1:]}, '
                       f'nothing reaches anybody {leaked}', bool(left) and not leaked)

        if tabasco_first:
            # A format in parts with every kind of click.
            open(os.path.join(data, 'chat.toml'), 'w').write(PARTS)
            pos = s.mark()
            await s.cmd('ui reload')
            reply = s.lines_since(pos, r'Configuration reloaded|Reloaded with|TabascoUI: chat')
            checks.add(f'{tag}: a format in parts with every click reloads without a warning {reply}',
                       any('Configuration reloaded' in l for l in reply))
            message = "it's <b>x</b> 'q' \\ & <3"
            t0 = await say(alfa, message)
            got = lines(beta, t0, "it's")
            content = got[0][2]['content'] if got else None
            text = plain(content) if content else ''
            checks.add(f'{tag}: the line in parts {text!r}', text == f'TbAlfa [run] [url] » {message}')
            name = at(content, 'TbAlfa')
            hover = name.get('hover_event') or {}
            shown = [(t, str(st.get('color', '')).lower(), bool(st.get('bold'))) for t, st in styled(hover.get('value')) if t]
            print(f'  name: click {name.get("click_event")}, insertion {name.get("insertion")!r}, hover {shown}')
            checks.add(f'{tag}: the hover of two lines with codes {plain(hover.get("value"))!r}',
                       plain(hover.get('value')) == 'Line one bold\nLine two'
                       and ('Line one ', 'gold', False) in shown and ('bold', 'gold', True) in shown
                       and any(t.endswith('Line two') and c == 'gray' for t, c, _ in shown))
            click = name.get('click_event') or {}
            checks.add(f'{tag}: copy and insertion on the nick {click} {name.get("insertion")!r}',
                       click.get('action') == 'copy_to_clipboard' and 'copied TbAlfa' in click.values()
                       and name.get('insertion') == 'TbAlfa')
            run_click = at(content, ' [run]').get('click_event') or {}
            url_click = at(content, ' [url]').get('click_event') or {}
            checks.add(f'{tag}: a command and an address with & {run_click} {url_click}',
                       run_click.get('action') == 'run_command' and '/ui toggle scoreboard' in run_click.values()
                       and url_click.get('action') == 'open_url' and 'https://example.com/?a=1&ref=2' in url_click.values())
            open(os.path.join(data, 'chat.toml'), 'w').write(open(os.path.join(ASSETS, 'chat.toml')).read())
            await s.cmd('ui reload')

        # A mention of a bot whose client stopped reading.
        stall.frozen = True
        pos = s.mark()
        for i in range(22):
            alfa.chat(f'hi @TbStall {i}')
            await alfa.w.drain()
            await asyncio.sleep(1)
        gaps = [int(g) for g in re.findall(r'tick gap max=(\d+) ms', s.text()[pos:])]
        checks.add(f'{tag}: a mention of a bot that stopped reading: tick gap max below 200 ms {gaps}',
                   len(gaps) >= 2 and max(gaps) < 200)
        stall.close()

        flagged = [(b.name, b.violations) for b in bots if b.violations]
        checks.add(f'{tag}: no packet a vanilla client rejects {flagged}', not flagged)
        gone = [(b.name, b.closed) for b in [alfa, delta, echo] if b.closed]
        checks.add(f'{tag}: the free bots stayed {gone}', not gone)
    finally:
        for b in bots:
            b.close()
            b.task.cancel()
        checks.add(f'{tag}: stop ends the server within 30 s', await s.stop())
    errors = s.errors()
    checks.add(f'{tag}: no ERROR line in the log {errors[:3]}', not errors)


async def main():
    version, port, work = live.args()
    missing = [n for n, f in OTHERS.items() if not os.path.exists(f)]
    if missing:
        sys.exit(f'name the files of {missing} in PUMBOAUTH_WASM, PUMBOFILTER_WASM and PUMBOBANS_WASM')
    checks = live.Checks()
    await run(checks, version, port, work, True)
    await run(checks, version, port + 1, work, False)
    checks.done()


asyncio.run(main())
