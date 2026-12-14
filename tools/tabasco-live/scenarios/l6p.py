# L6p: ranks straight from a real PumboPerms 1.1.0, with the shipped
# tablist.toml, its footer asking PumpkinPIE for `%player_ping%`. Without
# PumpkinPIE: the names in the packets carry the rank prefix
# (`{prefix}{name}`), the order packets carry 100, 10 and 0, `/ui
# parse` shows the values of PumboPerms, the log says PumpkinPIE is missing,
# and a new group of a player changes its name and order within 5 s. With
# PumpkinPIE: no `pumboperms_*` line goes to it, `%player_ping%` does.
# Without PumboPerms (with PumpkinPIE and without): the order is 0 for all
# (by nick), no log line names PumboPerms or `pumboperms_prefix`, and
# `%pumboperms_rank%` written in the header stays as written with one line
# about it. `pp group admin permission set tabasco:reload` lets an admin run
# `/ui reload` and a VIP not, and so does a group with `*` alone, although
# PumboPerms 1.1.0 lists the nodes of TabascoUI by their old names.
# The cost of `fill` from the debug lines: the median of 200 calls
# below 150 µs and the first call of each player below 500 µs. (Calls made
# back to back cost about 50 µs; calls 50 ms apart cost 86 µs at the median
# in the IPC call alone, see docs/test-results.md.)
#
#   PUMBOPERMS_WASM=... PUMPKIN_PIE_WASM=... python3 l6p.py <version> <port> [work dir]
#
# Four servers on <port> … <port>+3.
import asyncio, glob, os, re, statistics, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, now, plain  # noqa: E402

PIE = os.environ.get('PUMPKIN_PIE_WASM', '')
PERMS = os.environ.get('PUMBOPERMS_WASM', '')
EXTRA = '\n[plugins.overrides.pumboperms]\nenabled = true\nallowed_permissions = ["fs.read.data", "fs.write.data"]\nblocked_permissions = []\n'
RANKS = ['pp creategroup admin', 'pp group admin setweight 100', 'pp group admin meta setprefix 100 &c[Admin]',
         'pp creategroup vip', 'pp group vip setweight 10', 'pp group vip meta setprefix 10 &6[VIP]',
         'pp user TbAlfa parent set admin', 'pp user TbBeta parent set vip']
SHIPPED = open(os.path.join(live.REPO, 'plugins/tabasco-pumpkin/assets/tablist.toml')).read()
# The shipped texts need no PumpkinPIE; the footer asks it for the ping, so it has a value to answer.
TABLIST = SHIPPED.replace('%tabasco_ping%', '%player_ping%')


def order(bot, uuid):
    got = [e['order'] for t, n, f in bot.log if n == 'player_info_update' and f['actions'] & 0x40
           for e in f['entries'] if e['uuid'] == uuid]
    return got[-1] if got else None


def name(bot, uuid):
    got = [e.get('display') for t, n, f in bot.log if n == 'player_info_update' and f['actions'] & 0x20
           for e in f['entries'] if e['uuid'] == uuid]
    return plain(got[-1]) if got and got[-1] is not None else None


async def reload_by(bot):
    """The replies of the server to `/ui reload` sent by the bot."""
    t0 = now()
    bot.command('ui reload')
    await bot.w.drain()
    await asyncio.sleep(1.5)
    return [plain(f['content']) for t, n, f in bot.since(t0, 'system_chat')]


def fills(text):
    """(nick, µs) of every `fill` in the debug lines, in order."""
    out = []
    for part in re.findall(r'PumboPerms fills \[([^\]]*)\]', text):
        out += [(m.group(1), int(m.group(2))) for m in re.finditer(r'(\w+) \d+ keys (\d+) µs', part)]
    return out


async def server(name_, version, port, work, perms, pie):
    plugins = [live.PLUGIN] + ([PERMS] if perms else []) + ([PIE] if pie else [])
    s = live.Server(name_, version, port, plugins, work, extra=EXTRA if perms else '')
    await s.start()
    data = os.path.dirname(glob.glob(os.path.join(s.dir, '**', 'tabasco', 'config.last-good'), recursive=True)[0])
    open(os.path.join(data, 'tablist.toml'), 'w').write(TABLIST)
    await s.cmd('ui reload')
    bots = await join(port, 'TbAlfa', 'TbBeta', 'TbGamma')
    return s, bots, data


async def with_perms(checks, version, port, work):
    tag = 'PumboPerms, no PumpkinPIE'
    s, bots, data = await server(f'l6p-a-{version}', version, port, work, True, False)
    alfa, beta, gamma = bots
    try:
        for c in RANKS:
            await s.cmd(c)
        await asyncio.sleep(6)
        orders = [order(gamma, b.uuid) for b in bots]
        checks.add(f'{tag}: order packets carry 100, 10 and 0 {orders}', orders == [100, 10, 0])
        names = [name(gamma, b.uuid) for b in bots]
        checks.add(f'{tag}: names carry the rank prefix {names}', names == ['[Admin]TbAlfa', '[VIP]TbBeta', 'TbGamma'])
        checks.add(f'{tag}: the log says PumpkinPIE is missing', bool(s.lines_since(0, 'PumpkinPIE is not installed')))
        checks.add(f'{tag}: the log says how PumboPerms answers', bool(s.lines_since(0, 'asks PumboPerms .* for ranks directly')))
        pos = s.mark()
        await s.cmd('ui parse TbAlfa %pumboperms_prefix% %pumboperms_weight% %pumboperms_rank%')
        seen = await s.found('TbAlfa sees: [Admin] 100 admin', 5, pos)
        checks.add(f'{tag}: /ui parse shows the values {s.lines_since(pos, "sees")[:1]}', seen)
        await s.cmd('pp user TbGamma parent set vip')
        await asyncio.sleep(5.5)
        checks.add(f'{tag}: a new group changes the order within 5 s ({order(alfa, gamma.uuid)})', order(alfa, gamma.uuid) == 10)
        checks.add(f'{tag}: and the name ({name(alfa, gamma.uuid)!r})', name(alfa, gamma.uuid) == '[VIP]TbGamma')
        pos = s.mark()
        config = os.path.join(data, 'config.toml')
        fast = re.sub(r'(pumboperms_\w+) = 5000', r'\1 = 50', open(config).read())
        open(config, 'w').write(fast)
        await s.cmd('ui reload')
        await asyncio.sleep(6)
        costs = fills(s.text()[pos:])[-200:]
        median = statistics.median(c for _, c in costs) if costs else None
        checks.add(f'{tag}: median of {len(costs)} fills below 150 µs ({median} µs)', len(costs) == 200 and median < 150)
        first = {}
        for nick, us in fills(s.text()):
            first.setdefault(nick, us)
        checks.add(f'{tag}: the first fill of each player below 500 µs {first}',
                   len(first) == 3 and max(first.values()) < 500)
        # The nodes of TabascoUI by their names now.
        await s.cmd('pp group admin permission set tabasco:reload')
        await asyncio.sleep(1)
        got = {b.name: await reload_by(b) for b in (alfa, beta)}
        checks.add(f'{tag}: tabasco:reload lets the admin reload, not the VIP {got}',
                   any('eloaded' in l for l in got['TbAlfa']) and not any('eloaded' in l for l in got['TbBeta']))
        for c in ['pp creategroup star', 'pp group star permission set *', 'pp user TbBeta parent set star']:
            await s.cmd(c)
        await asyncio.sleep(1)
        got = await reload_by(beta)
        checks.add(f'{tag}: a group with * alone lets him reload {got}', any('eloaded' in l for l in got))
        checks.add(f'{tag}: no packet a vanilla client rejects', not any(b.violations for b in bots))
    finally:
        for b in bots:
            b.close()
        checks.add(f'{tag}: stop ends the server within 30 s', await s.stop())
    checks.add(f'{tag}: no ERROR line', not s.errors())


async def with_both(checks, version, port, work):
    tag = 'PumboPerms and PumpkinPIE'
    s, bots, data = await server(f'l6p-b-{version}', version, port, work, True, True)
    try:
        for c in RANKS:
            await s.cmd(c)
        await asyncio.sleep(7)
        lines = re.findall(r'PumpkinPIE lines \[([^\]]*)\]', s.text())
        checks.add(f'{tag}: no pumboperms line goes to PumpkinPIE ({len(lines)} batches)',
                   bool(lines) and not any('pumboperms' in l for l in lines))
        checks.add(f'{tag}: %player_ping% goes through PumpkinPIE', any('player' in l for l in lines))
        checks.add(f'{tag}: PumboPerms gets fills', bool(fills(s.text())))
        orders = [order(bots[2], b.uuid) for b in bots]
        checks.add(f'{tag}: order packets carry 100, 10 and 0 {orders}', orders == [100, 10, 0])
        names = [name(bots[2], b.uuid) for b in bots]
        checks.add(f'{tag}: names carry the rank prefix {names}', names == ['[Admin]TbAlfa', '[VIP]TbBeta', 'TbGamma'])
        checks.add(f'{tag}: no packet a vanilla client rejects', not any(b.violations for b in bots))
    finally:
        for b in bots:
            b.close()
        checks.add(f'{tag}: stop ends the server within 30 s', await s.stop())
    checks.add(f'{tag}: no ERROR line', not s.errors())


async def without_perms(checks, version, port, work, pie):
    tag = 'no PumboPerms, ' + ('PumpkinPIE' if pie else 'no PumpkinPIE')
    s, bots, data = await server(f'l6p-c{int(pie)}-{version}', version, port, work, False, pie)
    alfa, beta, gamma = bots
    try:
        await asyncio.sleep(3)
        orders = [order(gamma, b.uuid) for b in bots]
        checks.add(f'{tag}: order 0 for all, so by nick {orders}', orders == [0, 0, 0])
        names = [name(gamma, b.uuid) for b in bots]
        checks.add(f'{tag}: names are the bare nicks {names}', names == ['TbAlfa', 'TbBeta', 'TbGamma'])
        open(os.path.join(data, 'tablist.toml'), 'w').write(TABLIST.replace('"&6&lMy server",', '"&6&lMy server %pumboperms_rank%",'))
        await s.cmd('ui reload')
        await asyncio.sleep(3)
        heads = [plain(f['header']) for t, n, f in alfa.log if n == 'tab_list']
        checks.add(f'{tag}: %pumboperms_rank% in the header stays as written {heads[-1:]}',
                   bool(heads) and heads[-1].startswith('My server %pumboperms_rank%'))
        plugin = [l for l in s.lines_since(0, r'\[plugin\]')]
        about = [l for l in plugin if 'pumboperms_rank' in l]
        checks.add(f'{tag}: one line about it {about}', len(about) == 1)
        others = [l for l in plugin if 'PumboPerms' in l or 'pumboperms_prefix' in l or 'pumboperms_weight' in l]
        checks.add(f'{tag}: no line names PumboPerms or its prefix {others[:2]}', not others)
        checks.add(f'{tag}: no packet a vanilla client rejects', not any(b.violations for b in bots))
    finally:
        for b in bots:
            b.close()
        checks.add(f'{tag}: stop ends the server within 30 s', await s.stop())
    checks.add(f'{tag}: no ERROR line', not s.errors())


async def main():
    version, port, work = live.args()
    for path, env in ((PIE, 'PUMPKIN_PIE_WASM'), (PERMS, 'PUMBOPERMS_WASM')):
        if not os.path.exists(path):
            sys.exit(f'{env} must name a plugin file')
    checks = live.Checks()
    await with_perms(checks, version, port, work)
    await with_both(checks, version, port + 1, work)
    await without_perms(checks, version, port + 2, work, True)
    await without_perms(checks, version, port + 3, work, False)
    checks.done()


asyncio.run(main())
