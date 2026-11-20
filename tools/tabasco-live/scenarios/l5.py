# L5: header and footer reach only the right players, and a header line with a
# color, a font, a click and a hover inside a hover carries those fields in the
# packet; names reach arrivals within 1.5 s after a world change and after a
# respawn; `pt reload` of the same files sends nothing; a bot that stops
# reading does not slow the tick task; `plugin unload` takes header and names
# off the bots and `plugin load` brings them back without a flagged packet.
import asyncio, glob, os, re, shutil, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, now, plain  # noqa: E402
from stall import StallBot  # noqa: E402

NETHER, OVERWORLD = 'minecraft:the_nether', 'minecraft:overworld'
STYLED = ("<red><font:minecraft:uniform><click:run_command:'/spawn'>"
          "<hover:show_text:'<b>Go <hover:show_text:\\\\'deep\\\\'>mid</hover>'>Spawn")
TABLIST = '''header = [
  "&6&lL5 server",
  "{styled}",
]
footer = ["&7L5 footer"]
name = "&b[{{name}}]"
disabled-worlds = [{disabled}]
'''


def tablist(disabled=''):
    return TABLIST.format(styled=STYLED, disabled=disabled)


def texts(c, style=None):
    """(text, style inherited from the parents) of every node of a component."""
    style = dict(style or {})
    if isinstance(c, str):
        yield c, style
        return
    if isinstance(c, list):
        for x in c:
            yield from texts(x, style)
        return
    if not isinstance(c, dict):
        return
    for key in ('color', 'font', 'click_event', 'hover_event', 'bold'):
        if key in c:
            style[key] = c[key]
    yield str(c.get('text', c.get('', ''))), style
    for x in c.get('extra', []):
        yield from texts(x, style)


def styled_ok(header):
    """The styled line as the step plan of the driver builds it (2.9)."""
    for text, st in texts(header):
        if text != 'Spawn':
            continue
        click, hover = st.get('click_event') or {}, st.get('hover_event') or {}
        inner = [t for t, s in texts(hover.get('value')) if (s.get('hover_event') or {}).get('action') == 'show_text']
        deep = [plain(s['hover_event'].get('value')) for t, s in texts(hover.get('value')) if s.get('hover_event')]
        return (st.get('color') == 'red' and st.get('font') == 'minecraft:uniform'
                and click.get('action') == 'run_command' and click.get('command') == '/spawn'
                and hover.get('action') == 'show_text' and 'Go' in plain(hover.get('value'))
                and bool(inner) and 'deep' in deep)
    return False


def headers(bot, since=0.0):
    return [(t, f) for t, n, f in bot.log if n == 'tab_list' and t >= since]


def names(bot, since=0.0):
    """(time, uuid, display) of every display name the bot got."""
    out = []
    for t, n, f in bot.log:
        if n == 'player_info_update' and t >= since and f.get('actions', 0) & 0x20:
            out += [(t, e['uuid'], e.get('display')) for e in f['entries']]
    return out


def shown(bot, uuid):
    """The display name the bot holds for an entry now."""
    got = [d for _, u, d in names(bot) if u == uuid]
    return plain(got[-1]) if got and got[-1] is not None else None


def first(bot, name, since, pred=lambda f: True):
    return next((t for t, n, f in bot.log if n == name and t >= since and pred(f)), None)


async def name_after(bot, uuid, since, limit=1.5, entry=True):
    """Seconds from the entry (or `since`) to the display name of `uuid` at `bot`."""
    await asyncio.sleep(limit + 0.6)
    added = first(bot, 'player_info_update', since,
                  lambda f: f['actions'] & 0x01 and any(e['uuid'] == uuid for e in f['entries'])) if entry else since
    start = added if added is not None else since
    got = [t for t, u, d in names(bot, start) if u == uuid and d is not None]
    return (got[0] - start) if got else None


async def main():
    version, port, work = live.args()
    s = live.Server(f'l5-{version}', version, port, [live.PLUGIN], work)
    shutil.copy(live.PLUGIN, os.path.join(s.dir, 'PumboTabasco-26.3.wasm'))
    checks = live.Checks()
    bots, errors = [], []
    await s.start()
    try:
        bots = await join(port, 'TbAlfa', 'TbBeta', 'TbGamma', 'TbDelta')
        alfa, beta, gamma, delta = bots
        found = glob.glob(os.path.join(s.dir, '**', 'config.last-good'), recursive=True)
        data = os.path.dirname(found[0])
        open(os.path.join(data, 'tablist.toml'), 'w').write(tablist())
        pos = s.mark()
        await s.cmd('pt reload')
        checks.add('pt reload takes the new tablist.toml', await s.found('Configuration reloaded', 10, pos))
        await asyncio.sleep(1.5)
        for b in bots:
            got = headers(b)
            h, f = (plain(got[-1][1]['header']), plain(got[-1][1]['footer'])) if got else (None, None)
            checks.add(f'{b.name}: header and footer {h!r} {f!r}', h == 'L5 server\nSpawn' and f == 'L5 footer')
        checks.add('the styled line carries color, font, click and the hover in a hover', styled_ok(headers(alfa)[-1][1]['header']))
        checks.add('every bot shows every name', all(shown(b, o.uuid) == f'[{o.name}]' for b in bots for o in bots))

        # Four bots: Pumpkin 0.2.1 needs longer for their chunks before a
        # teleport into the nether completes.
        await s.settle()
        await asyncio.sleep(10)
        await s.cmd(f'execute in {NETHER} run tp TbDelta 0.5 120 0.5')
        await asyncio.sleep(3)
        t0 = now()
        await s.cmd(f'execute in {NETHER} run tp TbGamma 0.5 120 0.5')
        d1 = await name_after(gamma, delta.uuid, t0)
        d2 = await name_after(delta, gamma.uuid, t0)
        checks.add(f'teleport: names at the arrival within 1.5 s ({d1}, {d2})',
                   d1 is not None and d2 is not None and d1 <= 1.5 and d2 <= 1.5)
        t0 = now()
        await s.cmd('kill TbGamma')
        # Death, the respawn screen and the respawn take a few seconds.
        for _ in range(100):
            if first(gamma, 'respawn', t0) is not None:
                break
            await asyncio.sleep(0.1)
        back = first(gamma, 'respawn', t0) or t0
        d3 = await name_after(alfa, gamma.uuid, back)
        d4 = await name_after(gamma, alfa.uuid, back, entry=False)
        checks.add(f'respawn in the overworld: names within 1.5 s ({d3}, {d4})',
                   d3 is not None and d4 is not None and d3 <= 1.5 and d4 <= 1.5)

        await asyncio.sleep(2)
        t0 = now()
        pos = s.mark()
        await s.cmd('pt reload')
        await asyncio.sleep(3)
        quiet = [(b.name, n) for b in bots for t, n, f in b.log if t >= t0 and (
            n in ('tab_list', 'set_player_team', 'set_objective', 'set_score', 'set_display_objective')
            or (n == 'player_info_update' and f['actions'] & 0x20))]
        checks.add(f'pt reload of the same files sends nothing {quiet[:6]}',
                   await s.found('Configuration reloaded', 5, pos) and not quiet)

        open(os.path.join(data, 'tablist.toml'), 'w').write(tablist('"the_nether"'))
        t0 = now()
        await s.cmd('pt reload')
        await asyncio.sleep(2)
        hd = headers(delta, t0)
        checks.add('a disabled world: TbDelta in the nether gets an empty header',
                   len(hd) == 1 and plain(hd[0][1]['header']) == '')
        checks.add('the overworld keeps its header without a packet',
                   all(not headers(b, t0) for b in (alfa, beta, gamma)))
        checks.add('TbDelta has the plain name in the nether', shown(delta, delta.uuid) is None)

        stall = StallBot('TbStall', port)
        stall.task = asyncio.ensure_future(stall.run())
        await asyncio.wait_for(stall.in_game.wait(), 60)
        await asyncio.sleep(1)
        stall.frozen = True
        pos = s.mark()
        for i in range(5):
            open(os.path.join(data, 'tablist.toml'), 'w').write(tablist('"the_nether"' if i % 2 else ''))
            await s.cmd('pt reload')
            await s.cmd(f'execute in {NETHER if i % 2 else OVERWORLD} run tp TbBeta 0.5 120 0.5')
            await asyncio.sleep(5)
        gaps = [int(g) for g in re.findall(r'tick gap max=(\d+) ms', s.text()[pos:])]
        checks.add(f'a bot that stops reading: tick gap max below 200 ms {gaps}', len(gaps) >= 2 and max(gaps) < 200)
        stall.close()
        await asyncio.sleep(1)

        open(os.path.join(data, 'tablist.toml'), 'w').write(tablist())
        await s.cmd('pt reload')
        await asyncio.sleep(2)
        t0 = now()
        await s.cmd('plugin unload pumbotabasco')
        await asyncio.sleep(2)
        hu = headers(alfa, t0)
        checks.add('plugin unload takes the header off', bool(hu) and plain(hu[-1][1]['header']) == '')
        checks.add('plugin unload gives the plain names back',
                   all(shown(alfa, o.uuid) is None for o in (alfa, beta, gamma)))
        t0 = now()
        pos = s.mark()
        await s.cmd('plugin load PumboTabasco-26.3.wasm')
        await asyncio.sleep(3)
        checks.add('plugin load loads it again', await s.found('PumboTabasco 0.1.0-beta loaded', 5, pos))
        hl = [plain(f['header']) for _, f in headers(alfa, t0)]
        checks.add(f'plugin load brings the header back {hl[-1:]}', hl[-1:] == ['L5 server\nSpawn'])
        checks.add('plugin load brings the names back', all(shown(alfa, o.uuid) == f'[{o.name}]' for o in (alfa, beta, gamma)))
        checks.add(f'no packet a vanilla client rejects {[b.violations for b in bots if b.violations]}',
                   not any(b.violations for b in bots))
        checks.add(f'every bot stayed {[b.closed for b in bots if b.closed]}', not any(b.closed for b in bots))
        for b in bots:
            b.close()
    finally:
        checks.add('stop ends the server within 30 s', await s.stop())
    errors += s.errors()
    checks.add(f'no ERROR line in the log {errors[:3]}', not errors)
    checks.done()


asyncio.run(main())
