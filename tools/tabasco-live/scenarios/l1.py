# L1: three bots; join, leave, world change and respawn show in the debug log of
# the plugin, and for 60 s the longest gap of the tick task stays below 200 ms.
import asyncio, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join  # noqa: E402

NETHER, OVERWORLD = 'minecraft:the_nether', 'minecraft:overworld'


async def main():
    version, port, work = live.args()
    s = live.Server(f'l1-{version}', version, port, [live.PLUGIN], work)
    checks = live.Checks()
    bots = []
    await s.start()
    try:
        bots = await join(port, 'TbAlfa', 'TbBeta', 'TbGamma')
        for b in bots:
            checks.add(f'join of {b.name}', await s.found(f'TabascoUI: join {b.name} {OVERWORLD}', 5))
        # The chunks around the bots first, the nether after them (as in T7).
        await s.settle()
        pos = s.mark()
        await s.cmd(f'execute in {NETHER} run tp TbBeta 0.5 130 0.5')
        checks.add('world change of TbBeta', await s.found(f'TabascoUI: world TbBeta {NETHER}', 10, pos))
        pos = s.mark()
        await s.cmd('kill TbGamma')
        checks.add('respawn of TbGamma', await s.found(f'TabascoUI: respawn TbGamma {OVERWORLD} -> {OVERWORLD}', 10, pos))
        pos = s.mark()
        await s.cmd('kill TbBeta')
        # Pumpkin 0.3.0 took 14 s for this respawn into another world.
        checks.add('respawn of TbBeta from the nether',
                   await s.found(f'TabascoUI: respawn TbBeta {NETHER} -> {OVERWORLD}', 30, pos))
        pos = s.mark()
        bots[0].close()
        checks.add('leave of TbAlfa', await s.found('TabascoUI: leave TbAlfa', 3, pos))
        pos = s.mark()
        await asyncio.sleep(62)
        gaps = [int(g) for g in re.findall(r'tick gap max=(\d+) ms', s.text()[pos:])]
        checks.add(f'tick gap max below 200 ms for 60 s: {gaps}', len(gaps) >= 5 and max(gaps) < 200)
        roster = s.lines_since(0, r'roster check')
        checks.add(f'no roster check found a missing event: {roster}', not roster)
        checks.add('no packet a vanilla client rejects', not any(b.violations for b in bots))
    finally:
        checks.add('stop ends the server within 30 s', await s.stop())
    checks.add('no ERROR line in the log', not s.errors())
    checks.done()


asyncio.run(main())
