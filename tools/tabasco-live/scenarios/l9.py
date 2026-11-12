# L9: name tags next to the teams of the console. Name tag teams live on the
# scoreboard of each viewer only: the board of the world, which `/team` of the
# console uses, has none. `team join`, `team leave` and `team empty` of the
# console while ranks change (PumboPerms groups) give no packet the client
# model flags, a player in the team of the console keeps it when his name tag
# changes, and he is back in his name tag team within 5 s after `team leave`.
#
#   PUMBOPERMS_WASM=/path/to/PumboPerms-26.3.wasm python3 l9.py <version> <port> [work dir]
import asyncio, os, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, now, plain  # noqa: E402

PERMS = os.environ.get('PUMBOPERMS_WASM', '')
EXTRA = '\n[plugins.overrides.pumboperms]\nenabled = true\nallowed_permissions = ["fs.read.data", "fs.write.data"]\nblocked_permissions = []\n'
RANKS = ['pp creategroup admin', 'pp group admin setweight 100', 'pp group admin meta setprefix 100 &c[Admin]',
         'pp creategroup vip', 'pp group vip setweight 10', 'pp group vip meta setprefix 10 &6[VIP]',
         'pp user TbAlfa parent set admin', 'pp user TbBeta parent set vip']
NICKS = ['TbAlfa', 'TbBeta', 'TbGamma']
# The return comes with the next check of the plugin, every 5 s, at a tick.
BACK_S = 5.25


def tag(nick):
    return 'tb_n' + nick.lower()


def prefix(bot, team):
    """The prefix of the last create or update of `team` the bot got."""
    got = [f['prefix'] for t, n, f in bot.log if n == 'set_player_team' and f['team'] == team and f['method'] in (0, 2)]
    return plain(got[-1]) if got else None


def back_at(bot, nick, since):
    """When `nick` joined his name tag team on `bot` since `since` (`mc.now()`)."""
    for t, n, f in bot.log:
        if n == 'set_player_team' and t >= since and f['team'] == tag(nick) and nick in f.get('entities', []):
            return t
    return None


async def returns(checks, s, bots, nicks, command):
    """`command` lets `nicks` go from red; each one is back in his team on every bot within 5 s."""
    t0 = now()
    await s.cmd(command)
    await asyncio.sleep(BACK_S + 1)
    delays = {n: [round(back_at(b, n, t0) - t0, 2) if back_at(b, n, t0) else None for b in bots] for n in nicks}
    ok = all(d is not None and d <= BACK_S for ds in delays.values() for d in ds)
    checks.add(f'after `{command}` back in the name tag team within 5 s, s per bot {delays}', ok)
    homes = {n: [b.team_of.get(n) for b in bots] for n in nicks}
    checks.add(f'... and held there {homes}', all(t == tag(n) for n, ts in homes.items() for t in ts))


async def main():
    version, port, work = live.args()
    if not os.path.exists(PERMS):
        sys.exit('PUMBOPERMS_WASM must name a PumboPerms build')
    s = live.Server(f'l9-{version}', version, port, [live.PLUGIN, PERMS], work, extra=EXTRA)
    checks = live.Checks()
    bots = []
    await s.start()
    try:
        bots = await join(port, *NICKS)
        for c in RANKS:
            await s.cmd(c)
        await asyncio.sleep(6)
        # Each viewer holds a name tag team for every player (and the line teams of its scoreboard), the world board none.
        held = {b.name: sorted(t for t in b.teams if t.startswith('tb_n')) for b in bots}
        checks.add(f'every bot holds the name tag teams of all {held}',
                   all(v == sorted(map(tag, NICKS)) for v in held.values()))
        members = {b.name: [b.team_of.get(n) for n in NICKS] for b in bots}
        checks.add(f'... each player in his own {members}', all(m == list(map(tag, NICKS)) for m in members.values()))
        shown = [prefix(b, tag('TbAlfa')) for b in bots]
        checks.add(f'the name tag of TbAlfa carries his rank {shown}', shown == ['[Admin]'] * 3)
        pos = s.mark()
        await s.cmd('team list')
        await asyncio.sleep(0.5)
        listed = [l for l in s.text()[pos:].splitlines() if 'team' in l.lower() and 'team list' not in l]
        checks.add(f'the board of the world has no team of PumboTabasco {listed[-1:]}',
                   bool(listed) and not any('tb_' in l for l in listed))
        # The console takes TbAlfa in; his rank changes; the console lets him go.
        await s.cmd('team add red')
        await s.cmd('team join red TbAlfa')
        await asyncio.sleep(1)
        checks.add('team join: every bot holds TbAlfa in red', all(b.team_of.get('TbAlfa') == 'red' for b in bots))
        await s.cmd('pp user TbAlfa parent set vip')
        await asyncio.sleep(7)
        shown = [prefix(b, tag('TbAlfa')) for b in bots]
        checks.add(f'the new rank reaches the name tag team of TbAlfa {shown}', shown == ['[VIP]'] * 3)
        checks.add('TbAlfa stays in red on every bot', all(b.team_of.get('TbAlfa') == 'red' for b in bots))
        named = s.lines_since(0, r'TbAlfa is in the team red of another plugin')
        checks.add(f'the log names TbAlfa once ({len(named)})', len(named) == 1)
        await returns(checks, s, bots, ['TbAlfa'], 'team leave TbAlfa')
        # Two players in red while both ranks change, then `team empty`.
        await s.cmd('team join red TbBeta')
        await s.cmd('team join red TbGamma')
        await s.cmd('pp user TbBeta parent set admin')
        await s.cmd('pp user TbGamma parent set vip')
        await asyncio.sleep(7)
        homes = {n: [b.team_of.get(n) for b in bots] for n in ('TbBeta', 'TbGamma')}
        checks.add(f'TbBeta and TbGamma stay in red while their ranks change {homes}',
                   all(t == 'red' for ts in homes.values() for t in ts))
        await s.cmd('pp user TbBeta parent set vip')
        await returns(checks, s, bots, ['TbBeta', 'TbGamma'], 'team empty red')
        await s.cmd('team remove red')
        pos = s.mark()
        await s.cmd('pt dump TbBeta')
        same = await s.found('The server has the same.', 5, pos)
        checks.add(f'/pt dump finds no difference {s.lines_since(pos, "holds|server")[-2:]}', same)
        checks.add('no packet a vanilla client rejects', not any(b.violations for b in bots))
        for b in bots:
            for v in b.violations:
                print(f'  {b.name}: {v}')
    finally:
        for b in bots:
            b.close()
        checks.add('stop ends the server within 30 s', await s.stop())
    checks.add('no ERROR line in the log', not s.errors())
    checks.done()


asyncio.run(main())
