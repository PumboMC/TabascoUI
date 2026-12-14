# L7: the own placeholders. A bot in the nether with the permission runs
# `/pie parse` with `%tabasco_*%` (PumpkinPIE resolves it for the sender
# by asking TabascoUI); `/ui parse` shows every own placeholder, the memory
# of the machine after its first reading; the registration comes back after
# `plugin unload` and `plugin load` of PumpkinPIE. `{name}` in the header, on
# the board and in the action bar is the nick of the player who sees it;
# `%tabasco_max_players%` is the limit of the login packet; `%tabasco_health%`
# is 20 after the join, drops within 2 s of `damage`, is 0 after death and 20
# after the respawn, and the log says how long the first reading took.
#
#   PUMPKIN_PIE_WASM=/path/to/pumpkin_pie_plugin.wasm python3 l7.py <version> <port> [work dir]
import asyncio, glob, os, re, shutil, sys, time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, now, plain  # noqa: E402

PIE = os.environ.get('PUMPKIN_PIE_WASM', '')
# Pumpkin 0.2.1 often hangs a teleport into the nether (see docs/test-results.md);
# L7_WORLD=minecraft:the_end runs the check in the end instead.
NETHER = os.environ.get('L7_WORLD', 'minecraft:the_nether')
SHORT = NETHER.split(':')[-1]
OWN = ('W=%tabasco_world% O=%tabasco_world_online% T=%tabasco_tps% M=%tabasco_mspt% '
       'V=%tabasco_pumpkin_version% U=%tabasco_uptime% S=%tabasco_time_online% '
       'R=%tabasco_machine_memory_used_mb%/%tabasco_machine_memory_total_mb% X=%tabasco_nope%')
NEW = 'N=%tabasco_name% SEC=%tabasco_time_online_seconds% MAX=%tabasco_max_players% HP=%tabasco_health%'
FILES = {
    'tablist.toml': 'header = ["Hi {name} hp %tabasco_health%"]\nfooter = []\n',
    'scoreboard.toml': '[[boards]]\ntitle = "L7"\nlines = ["{name} hp %tabasco_health%"]\n',
    'actionbar.toml': '[[bars]]\ntext = "AB {name}"\n',
}


def board(bot):
    got = [plain(f['prefix']) for t, n, f in bot.log if n == 'set_player_team' and f['team'] == 'tb_l0' and f['method'] in (0, 2)]
    return got[-1] if got else None


async def shows(bot, want, timeout=2.0):
    """Waits up to `timeout` for the board line of the bot to match `want`; the line."""
    end = time.time() + timeout
    while time.time() < end and not re.fullmatch(want, board(bot) or ''):
        await asyncio.sleep(0.05)
    return board(bot)


def said(bot, since):
    """System messages the bot got since `since` (`mc.now()`)."""
    return [plain(f['content']) for t, n, f in bot.log if n == 'system_chat' and not f['overlay'] and t >= since]


async def pie_parse(bot, text, want, timeout=4.0):
    """`/pie parse <text>` by the bot until a reply matches `want` or the time is up."""
    end = time.time() + timeout
    got = []
    while time.time() < end:
        start = now()
        bot.command('pie parse ' + text)
        await asyncio.sleep(1.0)
        got = said(bot, start)
        if any(re.fullmatch(want, g) for g in got):
            return True, got
    return False, got


async def main():
    version, port, work = live.args()
    if not os.path.exists(PIE):
        sys.exit('PUMPKIN_PIE_WASM must name a PumpkinPIE build')
    s = live.Server(f'l7-{version}', version, port, [live.PLUGIN, PIE], work)
    # `plugin load` reads a file from the folder of the server.
    shutil.copy(PIE, os.path.join(s.dir, 'pumpkin_pie_plugin.wasm'))
    checks = live.Checks()
    bots = []
    await s.start()
    try:
        data = os.path.dirname(glob.glob(os.path.join(s.dir, '**', 'tabasco', 'config.last-good'), recursive=True)[0])
        config = open(os.path.join(data, 'config.toml')).read().replace('actionbar = false', 'actionbar = true ', 1)
        open(os.path.join(data, 'config.toml'), 'w').write(config)
        for name, text in FILES.items():
            open(os.path.join(data, name), 'w').write(text)
        await s.cmd('ui reload')
        bots = await join(port, 'TbAlfa', 'TbBeta')
        alfa, beta = bots
        gamma = await join(port, 'TbGamma', auto_respawn=False)
        bots.append(gamma)
        checks.add('the namespace is registered with PumpkinPIE',
                   await s.found('TabascoUI: %tabasco_*% registered with PumpkinPIE', 10, 0))
        await asyncio.sleep(2)
        seen = [(plain(next((f['header'] for t, n, f in reversed(b.log) if n == 'tab_list'), None)), board(b),
                 plain(next((f['text'] for t, n, f in reversed(b.log) if n == 'set_action_bar_text'), None))) for b in bots]
        checks.add(f'{{name}} is the player who sees it: header, board, action bar {seen}',
                   seen == [(f'Hi {b.name} hp 20', f'{b.name} hp 20', f'AB {b.name}') for b in bots])
        limit = [f['max_players'] for t, n, f in alfa.log if n == 'login']
        pos = s.mark()
        await s.cmd(f'ui parse TbAlfa {NEW}')
        await asyncio.sleep(1)
        got = re.findall(r'sees: (N=.*)', s.text()[pos:])
        checks.add(f'/ui parse shows the nick, the seconds online, the limit of the login packet {limit} and the health: {got[-1:]}',
                   bool(got) and bool(limit) and bool(re.fullmatch(rf'N=TbAlfa SEC=\d+ MAX={limit[0]} HP=20', got[-1])))
        # The health: damage, death, respawn. It is read at most once a second, and a fed player
        # heals half a heart every half second meanwhile, so a damage of 5 shows as 15 to 19.
        await s.cmd('damage TbGamma 5')
        got = await shows(gamma, r'TbGamma hp 1[5-9]')
        checks.add(f'the health drops within 2 s of the damage of 5: {got!r}', re.fullmatch(r'TbGamma hp 1[5-9]', got or ''))
        await s.cmd('kill TbGamma')
        got = await shows(gamma, 'TbGamma hp 0')
        checks.add(f'... it is 0 after death: {got!r}', got == 'TbGamma hp 0')
        gamma.respawn()
        await gamma.w.drain()
        got = await shows(gamma, 'TbGamma hp 20')
        checks.add(f'... and 20 after the respawn: {got!r}', got == 'TbGamma hp 20')
        took = re.findall(r'the health of (\d+) players read in (\d+) µs', s.text())
        print(f'  health readings in the log: {took}')
        checks.add(f'the log says how long the first reading of the health took {took[:1]}', bool(took))
        # The respawn generates chunks: on Pumpkin 0.2.1 a teleport right after it can hang.
        await asyncio.sleep(6)
        await s.settle()
        pos = s.mark()
        await s.cmd(f'execute in {NETHER} run tp TbBeta 0.5 120 0.5')
        moved = await s.found(f'TabascoUI: world TbBeta {NETHER}', 10, pos)
        checks.add(f'TbBeta reached {SHORT}', moved)
        await s.cmd('op TbBeta')
        await asyncio.sleep(0.5)
        ok, got = await pie_parse(beta, '%tabasco_world% %tabasco_world_online% %tabasco_tps%',
                                  SHORT + r' 1 \d+\.\d')
        checks.add(f'/pie parse by the bot in {SHORT}: {got[-1:]}', ok)
        ok, got = await pie_parse(beta, '%tabasco_health% %tabasco_name%', r'\d+ TbBeta')
        # The health TabascoUI showed TbBeta on his board in the last 3 s: a teleport can put
        # the bot into a block, and the value moves.
        lines, start = [(t, plain(f['prefix'])) for t, n, f in beta.log if n == 'set_player_team'
                        and f['team'] == 'tb_l0' and f['method'] in (0, 2)], now() - 3
        recent = {v for t, v in lines if t >= start} | set([v for t, v in lines if t < start][-1:])
        checks.add(f'/pie parse of the health and the nick: {got[-1:]}, the board showed {sorted(recent)}',
                   ok and f'TbBeta hp {got[-1].split()[0]}' in recent)
        # Every own placeholder through /ui parse, twice: the memory comes
        # with the first reading of the tick task.
        last = ''
        for _ in range(2):
            pos = s.mark()
            await s.cmd(f'ui parse TbAlfa {OWN}')
            await asyncio.sleep(2)
            seen = re.findall(r'sees: (W=.*)', s.text()[pos:])
            last = seen[-1] if seen else ''
        version_s = re.escape(live.VERSIONS[version])
        checks.add(f'/ui parse shows the own placeholders: {last}',
                   bool(re.match(r'W=overworld O=2 T=\d+\.\d M=\d+\.\d V=' + version_s
                                 + r' U=\d+s S=\d+s R=\d{3,}/\d{4,} X=%tabasco_nope%$', last)))
        reads = re.findall(r'memory of the machine read in (\d+) µs', s.text())
        checks.add(f'the tick task read the memory once: {reads} µs', len(reads) == 1)
        # PumpkinPIE unloaded and loaded again forgets every expansion.
        await s.cmd('plugin unload PumpkinPIE')
        await asyncio.sleep(2)
        await s.cmd('plugin load pumpkin_pie_plugin.wasm')
        ok, got = await pie_parse(beta, '%tabasco_world%', SHORT, timeout=40)
        checks.add(f'after plugin unload and load of PumpkinPIE /pie parse works again: {got[-1:]}', ok)
        checks.add('no packet a vanilla client rejects', not any(b.violations for b in bots))
    finally:
        checks.add('stop ends the server within 30 s', await s.stop())
    checks.add('no ERROR line in the log', not s.errors())
    checks.done()


asyncio.run(main())
