# L21: rank texts from a real PumboPerms 1.1.0, set with the commands of
# `examples/showcase/README.md` as they are written there, on the shipped files
# with the nick in the color of the meta `namecolor` and the badges of the
# showcase as images. PumboPerms takes every command. The prefix
# `<img:vip> ` shows the glyph of the image in the font `tabasco:img`, white,
# then the space, in the name in the list, in the prefix of the name tag team
# and in the chat line. A prefix with `<click:…>` shows as written and brings no
# click; `<img:nope>` shows nothing and gives one line in the log. `namecolor`
# colors the letters of the nick: a code with bold, a gradient, and a gradient
# that flows, which moves the name in the list about every 200 ms while the
# name tag and the chat line stand. A prefix longer than 256 bytes is refused
# by PumboPerms and changes nothing.
#
#   PUMBOPERMS_WASM=... python3 l21.py <version> <port> [work dir]
import asyncio, glob, json, os, re, shutil, statistics, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, now, plain, texts  # noqa: E402

PERMS = os.environ.get('PUMBOPERMS_WASM', '')
EXTRA = '\n[plugins.overrides.pumboperms]\nenabled = true\nallowed_permissions = ["fs.read.data", "fs.write.data"]\nblocked_permissions = []\n'
SHOWCASE = os.path.join(live.REPO, 'examples/showcase')
ASSETS = os.path.join(live.REPO, 'plugins/tabasco-pumpkin/assets')
STYLE = '<style:%pumboperms_meta:namecolor|&f%>{name}</style>'
BADGES = ['owner', 'admin', 'mod', 'vip', 'player']
CLICK = '<click:run_command:/say hi>[C] '


def readme_commands():
    """The three blocks of commands under "Ranks" in the README of the showcase, as written."""
    text = open(os.path.join(SHOWCASE, 'README.md')).read()
    ranks = text[text.index('## Ranks'):text.index('## Warnings')]
    return [block.strip().splitlines() for block in re.findall(r'```\n(.*?)```', ranks, re.S)]


def list_names(bot, uuid, since=0.0):
    """(time, name) of every name in the list of `uuid` the bot got since `since`."""
    return [(t, e.get('display')) for t, n, f in bot.since(since, 'player_info_update') if f['actions'] & 0x20
            for e in f['entries'] if e['uuid'] == uuid]


def list_name(bot, uuid):
    got = list_names(bot, uuid)
    return got[-1][1] if got else None


def team_updates(bot, nick, since=0.0):
    """The creates and updates of the name tag team of `nick` the bot got since `since`."""
    return [f for t, n, f in bot.since(since, 'set_player_team') if f['team'] == 'tb_n' + nick.lower()
            and f['method'] in (0, 2)]


def team_prefix(bot, nick):
    got = team_updates(bot, nick)
    return got[-1]['prefix'] if got else None


def chat_line(bot, since, needle):
    got = [f['content'] for t, n, f in bot.since(since, 'system_chat') if needle in plain(f['content'])]
    return got[-1] if got else None


def glyph_ok(content, glyph):
    """The glyph in the font of the pack, white, followed by a space."""
    nodes = [st for text, st in texts(content) if text == glyph]
    return bool(nodes) and all(st.get('font') == 'tabasco:img' and st.get('color') == 'white' for st in nodes) \
        and glyph + ' ' in plain(content)


def letters(content, word):
    """(character, color, bold) of each character of `word` in a text."""
    chars = [(ch, str(st.get('color', '')).lower(), bool(st.get('bold'))) for text, st in texts(content) for ch in text]
    at = ''.join(ch for ch, _, _ in chars).find(word)
    return chars[at:at + len(word)] if at >= 0 else []


def clicks(content):
    return [st['click_event'] for _, st in texts(content) if st.get('click_event')]


async def run(s, line, show=True):
    """A console command and the lines it gave, without the debug lines of plugins."""
    pos = s.mark()
    await s.cmd(line)
    await asyncio.sleep(0.2)
    got = [l for l in s.text()[pos:].splitlines() if l.strip() and 'DEBUG' not in l]
    if show:
        print(f'  > {line}\n    ' + '\n    '.join(got[:4]))
    return got


async def main():
    version, port, work = live.args()
    if not os.path.exists(PERMS):
        sys.exit('PUMBOPERMS_WASM must name a PumboPerms build')
    groups, prefixes, looks = readme_commands()
    s = live.Server(f'l21-{version}', version, port, [live.PLUGIN, PERMS], work, extra=EXTRA)
    checks = live.Checks()
    bots = []
    await s.start()
    try:
        data = os.path.dirname(glob.glob(os.path.join(s.dir, '**', 'tabasco', 'config.last-good'), recursive=True)[0])
        for badge in BADGES:
            shutil.copy(os.path.join(SHOWCASE, 'images', badge + '.png'), os.path.join(data, 'images'))
        url = f'http://127.0.0.1:{port + 1}/tabasco.zip'
        # The meta namecolor every 5 s, as in the showcase.
        config = open(os.path.join(ASSETS, 'config.toml')).read().replace('url = ""', f'url = "{url}"', 1).replace(
            'pumboperms_weight = 5000\n', 'pumboperms_weight = 5000\n"pumboperms_meta:namecolor" = 5000\n', 1)
        open(os.path.join(data, 'config.toml'), 'w').write(config)
        tablist = re.sub(r'^name = .*$', lambda _: f'name = "{{prefix}}{STYLE}"', open(os.path.join(ASSETS, 'tablist.toml')).read(), count=1, flags=re.M)
        open(os.path.join(data, 'tablist.toml'), 'w').write(tablist)
        nametags = re.sub(r'^suffix = .*$', lambda _: 'suffix = " <style:%pumboperms_meta:namecolor|&f%>[tag]</style>"',
                          open(os.path.join(ASSETS, 'nametags.toml')).read(), count=1, flags=re.M)
        open(os.path.join(data, 'nametags.toml'), 'w').write(nametags)
        chat = open(os.path.join(ASSETS, 'chat.toml')).read().replace('"{prefix}&f{name}{suffix}"', f'"{{prefix}}{STYLE}{{suffix}}"', 1)
        open(os.path.join(data, 'chat.toml'), 'w').write(chat)
        pos = s.mark()
        await s.cmd('ui reload')
        checks.add('the files with the badges reload', await s.found('Configuration reloaded', 10, pos))
        glyphs = {name: chr(int(code, 16)) for name, code in json.load(open(os.path.join(data, 'pack', 'glyphs.json'))).items()}
        print(f'  glyphs: { {k: hex(ord(v)) for k, v in glyphs.items()} }')
        checks.add('pack/glyphs.json holds the five badges', all(b in glyphs for b in BADGES))

        # The commands of the README, as written.
        refused = []
        for line in groups + prefixes:
            got = await run(s, line, show=line in prefixes)
            if not got or any(re.search(r'(?i)usage|unknown|not allowed|error|invalid|cannot|could not|refus', l) for l in got):
                refused.append((line, got[:2]))
        checks.add(f'PumboPerms takes the commands of the README {refused}', not refused)
        info = await run(s, 'pp group vip meta info')
        checks.add('the prefix of vip is stored with its tag', any('<img:vip>' in l for l in info))

        bots = await join(port, 'Steve', 'TbVip', 'TbPlain')
        steve, vip, plain_bot = bots
        await run(s, 'pp user TbVip parent set vip')
        for line in looks[:2]:  # parent set admin, meta set crown yes
            await run(s, line)
        await asyncio.sleep(6.5)

        # The badge of each rank: in the list, the name tag team and the chat line.
        for bot, badge, viewer in [(vip, 'vip', plain_bot), (steve, 'admin', plain_bot), (plain_bot, 'player', steve)]:
            name = list_name(viewer, bot.uuid)
            checks.add(f'{bot.name}: the list shows <img:{badge}> and a space {plain(name)!r}',
                       glyph_ok(name, glyphs[badge]) and plain(name) == glyphs[badge] + ' ' + bot.name)
            prefix = team_prefix(viewer, bot.name)
            checks.add(f'{bot.name}: the name tag prefix shows <img:{badge}> and a space {plain(prefix)!r}',
                       glyph_ok(prefix, glyphs[badge]) and plain(prefix) == glyphs[badge] + ' ')
            t0 = now()
            bot.chat(f'hello from {bot.name}')
            await bot.w.drain()
            await asyncio.sleep(1.2)
            line = chat_line(viewer, t0, f'hello from {bot.name}')
            checks.add(f'{bot.name}: the chat line shows <img:{badge}> and a space {plain(line)!r}',
                       glyph_ok(line, glyphs[badge]) and plain(line).startswith(glyphs[badge] + ' ' + bot.name))

        # A click in a rank text shows as written and does nothing.
        got = await run(s, f'pp user TbPlain meta setprefix 5 "{CLICK}"')
        await asyncio.sleep(6.5)
        name, prefix = list_name(steve, plain_bot.uuid), team_prefix(steve, 'TbPlain')
        t0 = now()
        plain_bot.chat('click me')
        await plain_bot.w.drain()
        await asyncio.sleep(1.2)
        line = chat_line(steve, t0, 'click me')
        checks.add(f'a prefix with <click:…> shows as written in the list {plain(name)!r} and the name tag {plain(prefix)!r}',
                   plain(name) == CLICK + 'TbPlain' and plain(prefix) == CLICK)
        checks.add(f'... and in chat {plain(line)!r}', plain(line).startswith(CLICK + 'TbPlain'))
        events = clicks(name) + clicks(prefix) + clicks(line)
        checks.add(f'... with no click of its own {events}',
                   events == [{'action': 'suggest_command', 'command': '/msg TbPlain '}] * len(events)
                   and all(e.get('action') != 'run_command' for e in events))
        await run(s, 'pp user TbPlain meta removeprefix 5')

        # An image without a file: nothing shows and the log has one line.
        pos = s.mark()
        await run(s, 'pp user TbPlain meta setprefix 6 "<img:nope> "')
        await asyncio.sleep(12)
        logged = s.lines_since(pos, r'a rank text shows <img:nope>, and images/ has no nope\.png')
        name = list_name(steve, plain_bot.uuid)
        checks.add(f'<img:nope> shows nothing {plain(name)!r} and the log has one line in 12 s {logged}',
                   plain(name) == ' TbPlain' and len(logged) == 1)
        await run(s, 'pp user TbPlain meta removeprefix 6')

        # The nick in the color of the meta namecolor.
        code, gradient, flow = looks[2:5]
        await run(s, code)
        await asyncio.sleep(6.5)
        got = letters(list_name(plain_bot, steve.uuid), 'Steve')
        checks.add(f'namecolor "&#3FD0FF&l": the letters of the nick in the list {got}',
                   len(got) == 5 and all(c == '#3fd0ff' and bold for _, c, bold in got))
        await run(s, gradient)
        await asyncio.sleep(6.5)
        got = letters(list_name(plain_bot, steve.uuid), 'Steve')
        colors = [c for _, c, _ in got]
        checks.add(f'namecolor gradient: the letters of the nick go from #3fd0ff to #a855f7 {colors}',
                   len(colors) == 5 and colors[0] == '#3fd0ff' and colors[-1] == '#a855f7' and len(set(colors)) == 5)
        ups = team_updates(plain_bot, 'Steve')
        tag = [c for _, c, _ in letters(ups[-1]['suffix'], '[tag]')] if ups else []
        checks.add(f'... and in the name tag suffix {tag}', len(tag) == 5 and len(set(tag)) > 1)
        await run(s, flow)
        await asyncio.sleep(6.5)
        t0 = now()
        await asyncio.sleep(4)
        names = list_names(plain_bot, steve.uuid, t0)
        gaps = [round((b[0] - a[0]) * 1000) for a, b in zip(names, names[1:])]
        looks_seen = {tuple(c for _, c, _ in letters(n, 'Steve')) for _, n in names}
        print(f'  flow: {len(names)} names in 4 s, gaps {gaps[:12]} ms, {len(looks_seen)} different')
        checks.add(f'flow=2s: the name in the list changes about every 200 ms ({len(names)} in 4 s, median gap '
                   f'{statistics.median(gaps) if gaps else None} ms)',
                   15 <= len(names) <= 25 and gaps and 150 <= statistics.median(gaps) <= 250 and len(looks_seen) >= 8)
        tags = team_updates(plain_bot, 'Steve', t0)
        checks.add(f'... the name tag stands ({len(tags)} team updates in 4 s)', len(tags) <= 1)
        lines = []
        for i in range(2):
            t0 = now()
            steve.chat(f'flowing {i}')
            await steve.w.drain()
            await asyncio.sleep(0.9)
            lines.append([c for _, c, _ in letters(chat_line(plain_bot, t0, f'flowing {i}'), 'Steve')])
        checks.add(f'... the chat line stands: the same colors 0.9 s apart {lines}',
                   len(lines[0]) == 5 and lines[0] == lines[1] and len(set(lines[0])) > 1)

        # A rank text longer than 256 bytes.
        before = plain(list_name(steve, plain_bot.uuid))
        got = await run(s, 'pp user TbPlain meta setprefix 7 "' + '&a' * 150 + '"')
        await asyncio.sleep(6.5)
        after = plain(list_name(steve, plain_bot.uuid))
        checks.add(f'a prefix of 300 bytes: PumboPerms refuses it {got[:1]} and the name stays {after!r}',
                   any('256' in l for l in got) and after == before)

        flagged = [(b.name, b.violations) for b in bots if b.violations]
        checks.add(f'no packet a vanilla client rejects {flagged}', not flagged)
        gone = [(b.name, b.closed) for b in bots if b.closed]
        checks.add(f'every bot stayed connected {gone}', not gone)
    finally:
        for b in bots:
            b.close()
        checks.add('stop ends the server within 30 s', await s.stop())
    errors = s.errors()
    checks.add(f'no ERROR line in the log {errors[:3]}', not errors)
    checks.done()


asyncio.run(main())
