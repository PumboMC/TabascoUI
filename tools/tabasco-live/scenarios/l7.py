# L7: the own placeholders. A bot in the nether with the permission runs
# `/pie parse` with `%pumbotabasco_*%` (PumpkinPIE resolves it for the sender
# by asking PumboTabasco); `/pt parse` shows every own placeholder, the memory
# of the machine after its first reading; the registration comes back after
# `plugin unload` and `plugin load` of PumpkinPIE.
#
#   PUMPKIN_PIE_WASM=/path/to/pumpkin_pie_plugin.wasm python3 l7.py <version> <port> [work dir]
import asyncio, os, re, shutil, sys, time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, now, plain  # noqa: E402

PIE = os.environ.get('PUMPKIN_PIE_WASM', '')
# Pumpkin 0.2.1 often hangs a teleport into the nether (see docs/test-results.md);
# L7_WORLD=minecraft:the_end runs the check in the end instead.
NETHER = os.environ.get('L7_WORLD', 'minecraft:the_nether')
SHORT = NETHER.split(':')[-1]
OWN = ('W=%pumbotabasco_world% O=%pumbotabasco_world_online% T=%pumbotabasco_tps% M=%pumbotabasco_mspt% '
       'V=%pumbotabasco_pumpkin_version% U=%pumbotabasco_uptime% S=%pumbotabasco_time_online% '
       'R=%pumbotabasco_machine_memory_used_mb%/%pumbotabasco_machine_memory_total_mb% X=%pumbotabasco_nope%')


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
        bots = await join(port, 'TbAlfa', 'TbBeta')
        alfa, beta = bots
        checks.add('the namespace is registered with PumpkinPIE',
                   await s.found('PumboTabasco: %pumbotabasco_*% registered with PumpkinPIE', 10, 0))
        await s.settle()
        pos = s.mark()
        await s.cmd(f'execute in {NETHER} run tp TbBeta 0.5 120 0.5')
        moved = await s.found(f'PumboTabasco: world TbBeta {NETHER}', 10, pos)
        checks.add(f'TbBeta reached {SHORT}', moved)
        await s.cmd('op TbBeta')
        await asyncio.sleep(0.5)
        ok, got = await pie_parse(beta, '%pumbotabasco_world% %pumbotabasco_world_online% %pumbotabasco_tps%',
                                  SHORT + r' 1 \d+\.\d')
        checks.add(f'/pie parse by the bot in {SHORT}: {got[-1:]}', ok)
        # Every own placeholder through /pt parse, twice: the memory comes
        # with the first reading of the tick task.
        last = ''
        for _ in range(2):
            pos = s.mark()
            await s.cmd(f'pt parse TbAlfa {OWN}')
            await asyncio.sleep(2)
            seen = re.findall(r'sees: (W=.*)', s.text()[pos:])
            last = seen[-1] if seen else ''
        version_s = re.escape(live.VERSIONS[version])
        checks.add(f'/pt parse shows the own placeholders: {last}',
                   bool(re.match(r'W=overworld O=1 T=\d+\.\d M=\d+\.\d V=' + version_s
                                 + r' U=\d+s S=\d+s R=\d{3,}/\d{4,} X=%pumbotabasco_nope%$', last)))
        reads = re.findall(r'memory of the machine read in (\d+) µs', s.text())
        checks.add(f'the tick task read the memory once: {reads} µs', len(reads) == 1)
        # PumpkinPIE unloaded and loaded again forgets every expansion.
        await s.cmd('plugin unload PumpkinPIE')
        await asyncio.sleep(2)
        await s.cmd('plugin load pumpkin_pie_plugin.wasm')
        ok, got = await pie_parse(beta, '%pumbotabasco_world%', SHORT, timeout=40)
        checks.add(f'after plugin unload and load of PumpkinPIE /pie parse works again: {got[-1:]}', ok)
        checks.add('no packet a vanilla client rejects', not any(b.violations for b in bots))
    finally:
        checks.add('stop ends the server within 30 s', await s.stop())
    checks.add('no ERROR line in the log', not s.errors())
    checks.done()


asyncio.run(main())
