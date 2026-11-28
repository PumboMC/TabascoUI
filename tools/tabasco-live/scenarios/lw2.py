# L-W2: the backlog under load. 30 bots on a server with PumboPerms, PumpkinPIE
# and the shipped files, except that the name tag suffix of every player shows
# the time he has been online: each name tag changes every second, about 900
# team updates a second. With `debug.max-us-per-tick = 100` the tick task gets
# a tenth of a millisecond, so name tags fall behind on purpose. `/pt cpu`
# shows the backlog of class 3 growing while nothing waits in classes 0-2
# longer than 2 ticks, and a bot that joins meanwhile gets its whole first
# picture within 2 ticks of its first packet: the name tag teams of all
# players with their members (its own one too), header and footer, and the
# scoreboard with its lines. A tick is as long as the longest gap between two
# runs of the tick task that the plugin logged. The own name of the bot in the
# player list is an entry for the whole world (class 2) and is only reported.
# Without the key the backlog drains and `/pt dump` finds no difference for
# three players.
#
# The suffix is the own placeholder `%pumbotabasco_time_online%` rather than a
# PumboPerms suffix: it changes every second for every player by itself, with
# no console command per player and second, and without the 5 s interval of
# the PumboPerms values.
#
#   PUMBOPERMS_WASM=... PUMPKIN_PIE_WASM=... python3 lw2.py <version> <port> [work dir]
import asyncio, glob, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import Bot, now, plain  # noqa: E402

PIE = os.environ.get('PUMPKIN_PIE_WASM', '')
PERMS = os.environ.get('PUMBOPERMS_WASM', '')
EXTRA = '\n[plugins.overrides.pumboperms]\nenabled = true\nallowed_permissions = ["fs.read.data", "fs.write.data"]\nblocked_permissions = []\n'
NAMES = [f'TbL{i:02d}' for i in range(30)]
LATE = 'TbLate'
RANKS = ['pp creategroup admin', 'pp group admin setweight 100', 'pp group admin meta setprefix 100 &c[Admin]',
         'pp creategroup vip', 'pp group vip setweight 10', 'pp group vip meta setprefix 10 &6[VIP]']
NAMETAGS = 'prefix = "{prefix}"\nsuffix = " &7%pumbotabasco_time_online%"\ncolor = "white"\n'
DEBUG = '\n[debug]\nmax-us-per-tick = 100\n'
# The shipped board: rank, an empty line, players online, ping.
LINES = 4


def tick_ms(s):
    """The longest gap between two runs of the tick task so far, from the debug lines of the plugin."""
    return max([int(g) for g in re.findall(r'tick gap max=(\d+) ms', s.text())] or [50])


async def connect(port, name):
    bot = Bot(name, port)
    bot.task = asyncio.ensure_future(bot.run())
    await asyncio.wait_for(bot.in_game.wait(), 60)
    return bot


async def cpu(s):
    """`/pt cpu` from the console: per class the objects waiting and how long the oldest waits, in s (0 for none)."""
    pos = s.mark()
    await s.cmd('pt cpu')
    await s.found('Class 3, ', 5, pos)
    text = s.text()[pos:]
    classes = {}
    for c, n, age in re.findall(r'Class (\d), [^:]+: ([\d,  ]+) waiting(?:, the oldest for ([\d.]+ (?:µs|ms|s)))?', text):
        classes[int(c)] = (int(re.sub(r'\D', '', n)), seconds(age) if age else 0)
    work = re.search(r'Work: (.*)', text)
    return classes, work.group(1) if work else ''


def seconds(age):
    """`724.0 ms` of `/pt cpu` in seconds; -1 for none."""
    m = re.match(r'([\d.]+) (µs|ms|s)$', age)
    return round(float(m.group(1)) / {'µs': 1e6, 'ms': 1e3, 's': 1}[m.group(2)], 3) if m else -1


def picture(bot, nicks):
    """When each part of the first picture of `bot` was there first, replayed from its packets:
    `tags` the name tag team of each of `nicks` (its own too) with its player, `header` header
    and footer, `scoreboard` the objective in the sidebar slot with every line team, its entry
    and its score, and `name` its own name in the player list. Also `first`, its first packet
    of PumboTabasco."""
    teams, objective, slot, scores = {}, None, None, set()
    header = named = False
    parts = {}
    for t, n, f in bot.log:
        if n == 'set_player_team' and f['team'].startswith('tb_'):
            team, m, who = f['team'], f['method'], set(f.get('entities', []))
            if m == 0:
                teams[team] = who
            elif m == 1:
                teams.pop(team, None)
            elif m == 3:
                teams.setdefault(team, set()).update(who)
            elif m == 4:
                teams.get(team, set()).difference_update(who)
        elif n == 'set_objective' and f['objective'].startswith('tb_sb'):
            objective = f['objective'] if f['mode'] != 1 else None
        elif n == 'set_display_objective' and f['slot'] == 1:
            slot = f['objective']
        elif n == 'set_score' and f['owner'].startswith('§'):
            scores.add(f['owner'])
        elif n == 'tab_list':
            header = bool(plain(f['header']))
        elif n == 'player_info_update' and f['actions'] & 0x20:
            named = named or any(e['uuid'] == bot.uuid and e.get('display') is not None for e in f['entries'])
        else:
            continue
        if n != 'player_info_update':  # the server sends these too
            parts.setdefault('first', t)
        board = (objective is not None and slot == objective
                 and all(f'§{i}' in teams.get(f'tb_l{i}', ()) and f'§{i}' in scores for i in range(LINES)))
        tags = all(nick in teams.get('tb_n' + nick.lower(), ()) for nick in nicks)
        for part, done in (('tags', tags), ('header', header), ('scoreboard', board), ('name', named)):
            if done:
                parts.setdefault(part, t)
    return parts


async def main():
    version, port, work = live.args()
    for path, env in ((PIE, 'PUMPKIN_PIE_WASM'), (PERMS, 'PUMBOPERMS_WASM')):
        if not os.path.exists(path):
            sys.exit(f'{env} must name a plugin file')
    s = live.Server(f'lw2-{version}', version, port, [live.PLUGIN, PERMS, PIE], work, extra=EXTRA)
    checks = live.Checks()
    bots = []
    await s.start()
    try:
        data = os.path.dirname(glob.glob(os.path.join(s.dir, '**', 'config.last-good'), recursive=True)[0])
        shipped = open(os.path.join(data, 'config.toml')).read()
        for name in NAMES:
            bots.append(await connect(port, name))
            await asyncio.sleep(0.2)
        for c in RANKS:
            await s.cmd(c)
        for i, name in enumerate(NAMES[:10]):
            await s.cmd(f'pp user {name} parent set {"admin" if i < 5 else "vip"}')
        await s.settle()
        # Every name tag changes every second from now on.
        open(os.path.join(data, 'nametags.toml'), 'w').write(NAMETAGS)
        pos = s.mark()
        await s.cmd('pt reload')
        checks.add('the name tags of the check are read', await s.found('Configuration reloaded', 10, pos))
        await asyncio.sleep(5)
        calm, _ = await cpu(s)
        print(f'  with the tick budget of the shipped file: {calm}')
        # A tenth of a millisecond per tick.
        open(os.path.join(data, 'config.toml'), 'w').write(shipped + DEBUG)
        pos = s.mark()
        await s.cmd('pt reload')
        checks.add('debug.max-us-per-tick = 100 is read', await s.found('Configuration reloaded', 10, pos))
        samples = []
        for _ in range(8):
            await asyncio.sleep(1)
            classes, work = await cpu(s)
            samples.append(classes)
            print(f'  /pt cpu, per class (waiting, the oldest in s): {classes}; work {work}')
        # The count stops near one team per viewer and player; the oldest waits longer every second.
        threes = [c.get(3, (0, 0)) for c in samples]
        counts, ages = [n for n, _ in threes], [a for _, a in threes]
        checks.add(f'the backlog of class 3 grows: {counts} waiting, the oldest for {ages} s',
                   min(counts) >= 500 and all(a < b for a, b in zip(ages[:5], ages[1:5])))
        higher = [{k: v for k, v in c.items() if k < 3} for c in samples]
        checks.add(f'nothing waits in classes 0-2 longer than 2 ticks {higher}',
                   all(len(h) == 3 and all(age * 1000 <= 2 * tick_ms(s) for _, age in h.values()) for h in higher))
        # A bot joins in the middle of it.
        late = await connect(port, LATE)
        bots.append(late)
        await asyncio.sleep(4)
        parts = picture(late, NAMES + [LATE])
        first = parts.get('first')
        after = {p: round((t - first) * 1000) for p, t in parts.items() if p != 'first'} if first else {}
        print(f'  {LATE}: ms after his first packet of PumboTabasco {after}')
        whole = [after.get(p) for p in ('tags', 'header', 'scoreboard')]
        tick = tick_ms(s)
        checks.add(f'{LATE}, who joins meanwhile, gets the name tags of all players, header, footer and scoreboard '
                   f'within 2 ticks of his first packet ({whole} ms, a tick here {tick} ms at most)',
                   None not in whole and max(whole) <= 2 * tick)
        classes, _ = await cpu(s)
        print(f'  after the join: {classes}')
        # The shipped tick budget again: the backlog drains.
        open(os.path.join(data, 'config.toml'), 'w').write(shipped)
        await s.cmd('pt reload')
        await asyncio.sleep(6)
        classes, work = await cpu(s)
        print(f'  without the key: {classes}; work {work}')
        checks.add(f'without the key the backlog drains: the oldest waits less than 1 s {classes}',
                   all(age < 1 for _, age in classes.values()) and len(classes) == 4)
        same = []
        for name in (NAMES[0], NAMES[15], LATE):
            pos = s.mark()
            await s.cmd(f'pt dump {name}')
            same.append(await s.found('The server has the same.', 5, pos))
        checks.add(f'/pt dump for three players finds no difference {same}', same == [True, True, True])
        gaps = [int(g) for g in re.findall(r'tick gap max=(\d+) ms', s.text())]
        print(f'  tick gap max over the run: {gaps}')
        flagged = [(b.name, b.violations[:1]) for b in bots if b.violations]
        checks.add(f'no packet a vanilla client rejects {flagged[:3]}', not flagged)
        dropped = [(b.name, b.closed) for b in bots if b.closed]
        checks.add(f'no bot lost its connection {dropped[:3]}', not dropped)
    finally:
        for b in bots:
            b.close()
        checks.add('stop ends the server within 30 s', await s.stop())
    checks.add(f'no ERROR line in the log {s.errors()[:2]}', not s.errors())
    checks.done()


asyncio.run(main())
