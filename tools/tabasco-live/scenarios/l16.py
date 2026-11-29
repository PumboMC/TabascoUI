# L16: a fresh install without PumpkinPIE and without PumboPerms. The shipped
# files show the players online and the ping through the own placeholders:
# the header ends with `Online: 2`, the footer is `Ping: <n> ms`, the
# scoreboard has the same two lines, and no text any bot got (header, footer,
# names in the list, scoreboard lines, name tags) holds a raw placeholder. A
# third bot raises the number of the others within 3 s, and its leave lowers it
# again. Nothing asks PumpkinPIE, so the log never says it is missing.
#
#   python3 l16.py <version> <port> [work dir]
import asyncio, os, re, sys, time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, plain  # noqa: E402

PING = re.compile(r'Ping: \d+ ms')


def header(bot):
    """Header and footer the bot shows now."""
    got = [f for t, n, f in bot.log if n == 'tab_list']
    return (plain(got[-1]['header']), plain(got[-1]['footer'])) if got else ('', '')


def lines(bot):
    """The text of each scoreboard line, from the last create or update of its team."""
    out = []
    for i in range(15):
        got = [f['prefix'] for t, n, f in bot.log
               if n == 'set_player_team' and f['team'] == f'tb_l{i}' and f['method'] in (0, 2)]
        if not got:
            break
        out.append(plain(got[-1]))
    return out


def texts(bot):
    """Every text the bot ever got: headers, footers, names in the list, prefixes and suffixes of teams."""
    out = []
    for t, n, f in bot.log:
        if n == 'tab_list':
            out += [plain(f['header']), plain(f['footer'])]
        elif n == 'player_info_update' and f['actions'] & 0x20:
            out += [plain(e['display']) for e in f['entries'] if e.get('display') is not None]
        elif n == 'set_player_team' and f['method'] in (0, 2):
            out += [plain(f['prefix']), plain(f['suffix'])]
    return out


async def until(cond, timeout):
    end = time.time() + timeout
    while time.time() < end:
        if cond():
            return True
        await asyncio.sleep(0.1)
    return cond()


async def main():
    version, port, work = live.args()
    s = live.Server(f'l16-{version}', version, port, [live.PLUGIN], work)
    checks = live.Checks()
    bots = []
    try:
        await s.start()
        bots = list(await join(port, 'TbAlfa', 'TbBeta'))
        # One look at the pings (every 5 s) and the next question after it.
        await asyncio.sleep(7)
        for b in bots:
            head, foot = header(b)
            checks.add(f'{b.name}: the header shows the players online ({head!r})', head.endswith('Online: 2'))
            checks.add(f'{b.name}: the footer shows the ping ({foot!r})', PING.fullmatch(foot))
            got = lines(b)
            checks.add(f'{b.name}: the scoreboard shows both ({got!r})',
                       len(got) == 4 and got[2] == 'Online: 2' and PING.fullmatch(got[3]))
        alfa = bots[0]
        gamma = await join(port, 'TbGamma')
        bots.append(gamma)
        checks.add('a third bot raises the number of the others within 3 s',
                   await until(lambda: header(alfa)[0].endswith('Online: 3') and 'Online: 3' in lines(alfa), 3))
        gamma.close()
        checks.add('its leave lowers it again within 3 s',
                   await until(lambda: header(alfa)[0].endswith('Online: 2') and 'Online: 2' in lines(alfa), 3))
        raw = sorted({t for b in bots for t in texts(b) if '%' in t})
        checks.add(f'no text any bot got holds a raw placeholder {raw[:3]}', not raw)
        checks.add('the log never says PumpkinPIE is missing', not s.lines_since(0, 'PumpkinPIE is not installed'))
        checks.add('no packet a vanilla client rejects', not any(b.violations for b in bots))
        for b in bots:
            b.close()
    finally:
        checks.add('stop ends the server within 30 s', await s.stop())
    errors = s.errors()
    checks.add(f'no ERROR line in the log {errors}', not errors)
    checks.done()


asyncio.run(main())
