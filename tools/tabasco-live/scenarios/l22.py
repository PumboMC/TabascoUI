# L22: the config language on a real server, two bots.
# Conditions: `cases` by `%tabasco_online%` (1 player, then 2), one with
# `type = "OR"`, a chain and one that asks another by the text it shows.
# `when` in one line, with `;` and `|`, in a design of the list, a board, the
# action bar and a chat format, while the values change: a second player, a
# world change, the 60th second online. Animations: `{1..3}` with `pause-ms`
# and `rest` in the header (the order of the packets and the time between
# them), `scroll` on a board, `sweep` with `every` in the title of a board
# (packets while the light runs, none in between), `flow` on a board every
# 200 ms; above heads an animation of 80 ms stands on its `rest` while one of
# 1000 ms plays; chat shows `rest`.
#
#   python3 l22.py <version> <port> [work dir]
#
# Pumpkin 0.2.1 sometimes hangs a teleport into the nether (see the test
# results); L22_WORLD=minecraft:the_end runs the world change into the end.
import asyncio, glob, os, statistics, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, now, plain  # noqa: E402

WORLD = os.environ.get('L22_WORLD', 'minecraft:the_nether')
AWAY = '%tabasco_world%=the_nether|%tabasco_world%=the_end'
FILES = {
    'conditions.toml': '''
[crowd]
cases = [
  { if = "%tabasco_online%>=2", show = "Crowd %tabasco_online%" },
  { if = "%tabasco_online%=1", show = "Alone" },
]
else = "Nobody"

[either]
type = "OR"
conditions = ["%tabasco_world%=the_nether", "%tabasco_world%=the_end", "%tabasco_online%>=2"]
true = "yes-or"
false = "no-or"

[chain]
conditions = ["%tabasco_world%!=overworld"]
true = "chain-away"
false = "%condition:chain_two%"

[chain_two]
conditions = ["%tabasco_online%>=2"]
true = "chain-two"
false = "chain-none"

[both]
conditions = ["%condition:either%=yes-or", "%tabasco_online% >= 2"]
true = "both-true"
false = "both-false"
''',
    'animations.toml': '''
[count]
interval-ms = 200
frames = ["n{1..3}"]
pause-ms = 1000
rest = "rest"

[news]
scroll = "Vote daily"
width = 5

[fast]
interval-ms = 80
frames = ["F1", "F2", "F3"]
rest = "Frest"

[slowtag]
interval-ms = 1000
frames = ["S1", "S2"]
''',
    'tablist.toml': f'''
header = ["H %animation:count%"]
footer = ["%condition:crowd%"]
name = "{{name}}"

[[designs]]
when = "{AWAY}"
header = ["Away %animation:count%"]
footer = ["away %condition:crowd%"]
''',
    'nametags.toml': '''
prefix = "%animation:fast% "
suffix = " %animation:slowtag%"
''',
    'scoreboard.toml': '''
[[boards]]
when = "%tabasco_time_online_seconds%<60;%tabasco_online%>=1"
title = "<gradient:#FF0000:#0000FF:sweep=0.5s:every=2s>NEWBIE</gradient>"
lines = ["%animation:news%", "<gradient:#FF5740:#FFB540:#FF5740:flow=2s>FLOWING</gradient>", "%condition:either%", "%condition:chain%", "%condition:both%"]

[[boards]]
title = "Main"
lines = ["main %condition:crowd%"]
''',
    'actionbar.toml': '''
[[bars]]
when = "%tabasco_online%>=2;%tabasco_world%=overworld"
text = "AB crowd"

[[bars]]
text = "AB alone"
''',
    'chat.toml': f'''
[[formats]]
when = "{AWAY}"
format = "[away] {{name}}: {{message}} %animation:count%"

[[formats]]
format = "{{name}}: {{message}} %animation:count% %animation:fast%"
''',
}
SCROLL = 'Vote daily' + '  '


def changes(rows):
    """(time, value) of each row whose value differs from the one before."""
    out = []
    for t, v in rows:
        if not out or out[-1][1] != v:
            out.append((t, v))
    return out


def headers(bot, since):
    return [(t, plain(f['header'])) for t, n, f in bot.since(since, 'tab_list')]


def footer(bot):
    got = [plain(f['footer']) for t, n, f in bot.log if n == 'tab_list']
    return got[-1] if got else None


def team(bot, name, since=0.0):
    """(time, prefix, suffix) of the creates and updates of a team."""
    return [(t, plain(f['prefix']), plain(f['suffix'])) for t, n, f in bot.since(since, 'set_player_team')
            if f['team'] == name and f['method'] in (0, 2)]


def line(bot, n):
    got = team(bot, f'tb_l{n}')
    return got[-1][1] if got else None


def titles(bot, since=0.0):
    return [(t, f['display']) for t, n, f in bot.since(since, 'set_objective') if f['mode'] in (0, 2)]


def bar(bot):
    got = [plain(f['text']) for t, n, f in bot.log if n == 'set_action_bar_text']
    return got[-1] if got else None


def said(bot, since, needle):
    got = [plain(f['content']) for t, n, f in bot.since(since, 'system_chat') if needle in plain(f['content'])]
    return got[-1] if got else None


def ms(a, b):
    return round((b - a) * 1000)


async def main():
    version, port, work = live.args()
    s = live.Server(f'l22-{version}', version, port, [live.PLUGIN], work)
    checks = live.Checks()
    bots = []
    await s.start()
    try:
        data = os.path.dirname(glob.glob(os.path.join(s.dir, '**', 'tabasco', 'config.last-good'), recursive=True)[0])
        config = open(os.path.join(data, 'config.toml')).read().replace('actionbar = false', 'actionbar = true ', 1)
        open(os.path.join(data, 'config.toml'), 'w').write(config)
        for name, text in FILES.items():
            open(os.path.join(data, name), 'w').write(text.lstrip())
        pos = s.mark()
        await s.cmd('ui reload')
        await s.found('eloaded', 10, pos)
        reply = s.lines_since(pos, r'Configuration reloaded|Reloaded with|[Nn]ot reloaded|TabascoUI: .*: ')
        print('  ' + '\n  '.join(reply))
        checks.add('the files reload without an error', any('eloaded' in l for l in reply)
                   and not any('ot reloaded' in l for l in reply))

        alfa = await join(port, 'TbAlfa')
        bots.append(alfa)
        joined = now()
        await asyncio.sleep(2)
        checks.add(f'cases by %tabasco_online%, one player: the footer {footer(alfa)!r}', footer(alfa) == 'Alone')
        lines = [line(alfa, n) for n in (2, 3, 4)]
        checks.add(f'OR, a chain and AND with one player {lines}', lines == ['no-or', 'chain-none', 'both-false'])
        checks.add(f'action bar, ";" with one player: {bar(alfa)!r}', bar(alfa) == 'AB alone')

        t0 = now()
        await asyncio.sleep(6.5)
        # {1..3}, pause-ms and rest in the header.
        rows = headers(alfa, t0)
        seen = changes(rows)
        cycle = ['H n1', 'H n2', 'H n3', 'H rest']
        order = all(cycle[(cycle.index(a) + 1) % 4] == b for (_, a), (_, b) in zip(seen, seen[1:])) and all(
            v in cycle for _, v in seen)
        lasted = {}
        for (ta, a), (tb, _) in zip(seen, seen[1:]):
            lasted.setdefault(a, []).append(ms(ta, tb))
        print(f'  header: {len(rows)} packets, {len(seen)} changes, ms by frame {lasted}')
        checks.add(f'the header goes n1, n2, n3, rest in turn, one packet per change ({len(rows)} packets)',
                   order and len(rows) == len(seen) >= 12)
        frames = [d for v in ('H n1', 'H n2', 'H n3') for d in lasted.get(v, [])]
        rests = lasted.get('H rest', [])
        checks.add(f'... each frame about 200 ms {frames}, rest about 1000 ms {rests}',
                   frames and rests and all(150 <= d <= 250 for d in frames) and all(950 <= d <= 1050 for d in rests))
        # sweep=0.5s:every=2s in the title of the board.
        got = titles(alfa, t0)
        runs = [[got[0][0]]] if got else []
        for (ta, _), (tb, _) in zip(got, got[1:]):
            if tb - ta > 0.3:
                runs.append([])
            runs[-1].append(tb)
        whole = runs[1:-1] if len(runs) > 2 else []
        quiet = [ms(a[-1], b[0]) for a, b in zip(runs, runs[1:])]
        starts = [ms(a[0], b[0]) for a, b in zip(runs, runs[1:])]
        print(f'  sweep: {len(got)} titles, runs of {[len(r) for r in runs]} over {[ms(r[0], r[-1]) for r in runs]} ms, '
              f'quiet {quiet} ms, runs start {starts} ms apart')
        checks.add('sweep: the title changes while the light runs, then stays',
                   len(runs) >= 3 and all(9 <= len(r) <= 12 and ms(r[0], r[-1]) <= 600 for r in whole)
                   and all(1300 <= q <= 1600 for q in quiet) and all(1900 <= d <= 2100 for d in starts))
        # flow=2s on line 1.
        flow = team(alfa, 'tb_l1', t0)
        gaps = [ms(a[0], b[0]) for a, b in zip(flow, flow[1:])]
        print(f'  flow: {len(flow)} updates in 6.5 s, gaps {gaps[:10]} ms')
        checks.add(f'flow: line 1 changes about every 200 ms ({len(flow)} in 6.5 s)',
                   28 <= len(flow) <= 36 and 180 <= statistics.median(gaps) <= 220)
        # scroll on line 0, a character a frame, 250 ms by default.
        windows = changes([(t, p) for t, p, _ in team(alfa, 'tb_l0', t0)])
        at = [(SCROLL * 2).find(w) for _, w in windows]
        steps = [(b - a) % len(SCROLL) for a, b in zip(at, at[1:])]
        gaps = [ms(a[0], b[0]) for a, b in zip(windows, windows[1:])]
        print(f'  scroll: {[w for _, w in windows[:13]]}, gaps {gaps[:8]} ms')
        checks.add(f'scroll: the window moves one character at a time ({len(windows)} windows)',
                   len(windows) >= 20 and all(a >= 0 for a in at) and set(steps) == {1}
                   and all(200 <= g <= 300 for g in gaps))
        # Above heads: 80 ms stands on its rest, 1000 ms plays.
        tags = team(alfa, 'tb_ntbalfa', t0)
        print(f'  name tag: {[(round(t - t0, 2), p, x) for t, p, x in tags]}')
        checks.add('above heads the fast animation shows its rest', tags and all(p == 'Frest ' for _, p, _ in tags))
        suffixes = changes([(t, x) for t, _, x in tags])
        checks.add(f'... and the one of 1000 ms plays ({len(suffixes)} changes in 6.5 s)',
                   5 <= len(suffixes) <= 7 and all(x in (' S1', ' S2') for _, x in suffixes) and len(tags) == len(suffixes))

        beta = await join(port, 'TbBeta')
        bots.append(beta)
        await asyncio.sleep(2.5)
        checks.add(f'cases, two players: the footer {footer(alfa)!r}', footer(alfa) == 'Crowd 2')
        lines = [line(alfa, n) for n in (2, 3, 4)]
        checks.add(f'OR, a chain and AND with two players {lines}', lines == ['yes-or', 'chain-two', 'both-true'])
        checks.add(f'action bar, ";" with two players: {bar(alfa)!r}', bar(alfa) == 'AB crowd')
        t1 = now()
        alfa.chat('hi there')
        await alfa.w.drain()
        await asyncio.sleep(1.2)
        got = said(beta, t1, 'hi there')
        checks.add(f'chat shows the rest of the animations: {got!r}', got == 'TbAlfa: hi there rest Frest')

        await s.settle()
        pos = s.mark()
        await s.cmd(f'execute in {WORLD} run tp TbBeta 0.5 130 0.5')
        moved = await s.found(f'TabascoUI: world TbBeta {WORLD}', 15, pos)
        checks.add(f'TbBeta reached {WORLD}', moved)
        await asyncio.sleep(2.5)
        head = headers(beta, 0)
        checks.add(f'design by "|": the header of TbBeta {head[-1][1] if head else None!r}, the footer {footer(beta)!r}',
                   head and head[-1][1].startswith('Away ') and footer(beta) == 'away Crowd 2')
        checks.add(f'... TbAlfa keeps the main one {footer(alfa)!r}', footer(alfa) == 'Crowd 2')
        checks.add(f'action bar, ";" in another world: TbBeta {bar(beta)!r}, TbAlfa {bar(alfa)!r}',
                   bar(beta) == 'AB alone' and bar(alfa) == 'AB crowd')
        lines = [line(beta, n) for n in (2, 3, 4)]
        checks.add(f'OR, a chain and AND in another world {lines}', lines == ['yes-or', 'chain-away', 'both-true'])
        t1 = now()
        beta.chat('from away')
        await beta.w.drain()
        await asyncio.sleep(1.2)
        got = said(alfa, t1, 'from away')
        checks.add(f'chat format by "|": {got!r}', got == '[away] TbBeta: from away rest')

        # The 60th second online of TbAlfa: the board of the first minute gives way.
        left = joined + 63 - now()
        if left > 0:
            await asyncio.sleep(left)
        main = [t for t, d in titles(alfa) if plain(d) == 'Main']
        at = ms(joined, main[0]) / 1000 if main else None
        checks.add(f'the board by ";" gives way at the 60th second online ({at} s after the join)',
                   main and 59 <= at <= 62.5 and line(alfa, 0) == 'main Crowd 2')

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
