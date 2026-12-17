# L5d: stale entries. With `advanced.clean-stale-entries = true` the entries of the old
# world leave the list of a traveller about 3 s after the world change, also
# the one of a player who left the server meanwhile; a traveller whose client
# stops reading holds the plugin, and that stall is measured; with the shipped
# file a stalled client leaves `tick gap max` below 200 ms.
#
#   python3 l5d.py <version> <port> [work dir]
#
# L5D_WORLD=minecraft:the_end runs the check with the end.
import asyncio, glob, os, re, sys, time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, now  # noqa: E402
from stall import StallBot  # noqa: E402

OTHER = os.environ.get('L5D_WORLD', 'minecraft:the_nether')
TABLIST = 'header = ["L5d"]\nfooter = []\nname = "{name}"\nsort-by = ""\n'
CONFIG = '[advanced]\nclean-stale-entries = {clean}\n'


def removed(bot, uuid, since):
    """When `bot` got the removal of the entry of `uuid` since `since` (`mc.now()`)."""
    for t, n, f in bot.log:
        if n == 'player_info_remove' and t >= since and uuid in f['uuids']:
            return t
    return None


async def main():
    version, port, work = live.args()
    s = live.Server(f'l5d-{version}', version, port, [live.PLUGIN], work)
    checks = live.Checks()
    bots = []
    await s.start()
    try:
        bots = await join(port, 'TbAlfa', 'TbBeta', 'TbGamma')
        alfa, beta, gamma = bots
        data = os.path.dirname(glob.glob(os.path.join(s.dir, '**', 'config.last-good'), recursive=True)[0])
        open(os.path.join(data, 'tablist.toml'), 'w').write(TABLIST)
        open(os.path.join(data, 'config.toml'), 'w').write(CONFIG.format(clean='true'))
        await s.cmd('ui reload')
        await s.settle()
        # TbBeta travels; TbAlfa leaves the server a second later.
        t0 = now()
        pos = s.mark()
        await s.cmd(f'execute in {OTHER} run tp TbBeta 0.5 130 0.5')
        moved = await s.found(f'TabascoUI: world TbBeta {OTHER}', 10, pos)
        checks.add(f'TbBeta reached {OTHER}', moved)
        await asyncio.sleep(1)
        alfa.close()
        await asyncio.sleep(4)
        gone_alfa, gone_gamma = removed(beta, alfa.uuid, t0), removed(beta, gamma.uuid, t0)
        delays = [round(t - t0, 2) for t in (gone_alfa, gone_gamma) if t is not None]
        checks.add(f'the stale entries leave the list of TbBeta about 3 s after the change {delays}',
                   len(delays) == 2 and all(2.9 <= d <= 4.5 for d in delays))
        # A traveller whose client stops reading: the removal waits for it.
        stall = StallBot('TbStall', port)
        stall.task = asyncio.ensure_future(stall.run())
        await asyncio.wait_for(stall.in_game.wait(), 60)
        await asyncio.sleep(2)
        pos = s.mark()
        await s.cmd(f'execute in {OTHER} run tp TbStall 0.5 130 0.5')
        await asyncio.sleep(0.5)
        stall.frozen = True
        start = time.time()
        line = None
        while time.time() - start < 120 and not line:
            found = s.lines_since(pos, r'stale entries for TbStall in (\d+) µs')
            line = found[0] if found else None
            await asyncio.sleep(1)
        took = int(re.search(r'in (\d+) µs', line).group(1)) if line else None
        await asyncio.sleep(12)
        gaps = [int(g) for g in re.findall(r'tick gap max=(\d+) ms', s.text()[pos:])]
        slow = s.lines_since(pos, r'removing stale entries for TbStall took')
        checks.add(f'a stalled traveller: the removal measured, {took} µs, tick gap max {gaps}, warnings {len(slow)}',
                   took is not None)
        stall.close()
        await asyncio.sleep(2)
        # The shipped file: the same stall costs nothing.
        open(os.path.join(data, 'config.toml'), 'w').write(CONFIG.format(clean='false'))
        await s.cmd('ui reload')
        stall = StallBot('TbStall2', port)
        stall.task = asyncio.ensure_future(stall.run())
        await asyncio.wait_for(stall.in_game.wait(), 60)
        await asyncio.sleep(2)
        pos = s.mark()
        await s.cmd(f'execute in {OTHER} run tp TbStall2 0.5 130 0.5')
        await asyncio.sleep(0.5)
        stall.frozen = True
        await asyncio.sleep(22)
        gaps = [int(g) for g in re.findall(r'tick gap max=(\d+) ms', s.text()[pos:])]
        checks.add(f'with the shipped file a stalled traveller: tick gap max below 200 ms {gaps}',
                   len(gaps) >= 2 and max(gaps) < 200)
        stall.close()
        checks.add('no packet a vanilla client rejects', not any(b.violations for b in bots))
    finally:
        checks.add('stop ends the server within 30 s', await s.stop())
    checks.add('no ERROR line in the log', not s.errors())
    checks.done()


asyncio.run(main())
