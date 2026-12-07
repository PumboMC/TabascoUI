# L-P1: the load of 300 bots with the shipped files. The same 300 bots join a
# server without PumboTabasco first, for the memory the server itself needs
# for them, then a server with it, 20 a second. When all of them are in, the
# check waits until nothing waits in the plugin and holds it to limits: the
# time it takes to catch up, its work until then and its longest run (`/ui
# cpu`), the longest gap between two runs of its tick task (`tick gap max`)
# and the memory it adds to the server. The bots of `loadgen` only stay
# online and have no client model.
#
#   LOADGEN=/path/to/loadgen python3 tools/tabasco-live/scenarios/lp1.py <version> <port> [work dir]
import asyncio, os, re, sys, time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402

BOTS = 300
# About twice what a Mac measured on 2026-11-13 with other servers running:
# catching up in 26-27 s, 1.7 s of work, the longest run 12-13 ms and 160-230
# MB more than without the plugin. Gaps were 55-71 ms, once 137 ms while the
# load average of the machine was 20; the limit is that of the other checks.
CATCH_UP_S, WORK_S, LONGEST_MS, GAP_MS, MEMORY_MB = 60, 3.5, 25, 200, 300


async def run(version, port, work, plugin):
    """The bots on a server with or without the plugin; what the checks need."""
    name = f'lp1-{version}-{"plugin" if plugin else "bare"}'
    s = live.Server(name, version, port, [live.PLUGIN] if plugin else [], work, telemetry=True)
    joined = lambda: s.text().count(' joined the game')
    got, bots = {}, None
    await s.start()
    try:
        await asyncio.sleep(5)
        bots = live.loadgen(port, BOTS, 'TbP', os.path.join(s.dir, 'loadgen.txt'))
        end = time.time() + BOTS / 20 + 60
        while joined() < BOTS and time.time() < end:
            await asyncio.sleep(0.5)
        got['joined'], last = joined(), time.time()
        if plugin:
            while (cpu := await s.cpu())['waiting'] and time.time() - last < 2 * CATCH_UP_S:
                await asyncio.sleep(2)
            got['catch_up_s'], got['cpu'] = time.time() - last, cpu
        await asyncio.sleep(10)
        got['left'] = s.text().count(' left the game')
        got['gaps'] = [int(g) for g in re.findall(r'tick gap max=(\d+) ms', s.text())]
        # `vmmap` stops the server for a moment, so after the gaps.
        got['memory_mb'] = s.memory_mb()
    finally:
        if bots:
            bots.terminate()  # by PID
        got['stopped'] = await s.stop()
        got['errors'] = s.errors()
    return got


async def main():
    version, port, work = live.args()
    bare = await run(version, port, work, False)
    got = await run(version, port, work, True)
    checks = live.Checks()
    cpu = got.get('cpu', {})
    checks.add(f'all {BOTS} bots join, without and with the plugin ({bare["joined"]}, {got["joined"]})',
               bare['joined'] == got['joined'] == BOTS)
    checks.add(f'nothing waits within {CATCH_UP_S} s of the last join ({got.get("catch_up_s", -1):.0f} s)',
               got.get('catch_up_s', 1e9) <= CATCH_UP_S)
    checks.add(f'the work of the plugin until then is at most {WORK_S} s ({cpu.get("work_us", -1) / 1e6:.2f} s)',
               0 <= cpu.get('work_us', -1) <= WORK_S * 1e6)
    checks.add(f'its longest run is at most {LONGEST_MS} ms ({cpu.get("longest_us", -1) / 1e3:.1f} ms)',
               0 <= cpu.get('longest_us', -1) <= LONGEST_MS * 1e3)
    checks.add(f'tick gap max stays at most {GAP_MS} ms {got["gaps"]}', got['gaps'] and max(got['gaps']) <= GAP_MS)
    more = got['memory_mb'] - bare['memory_mb']
    checks.add(f'the plugin adds at most {MEMORY_MB} MB ({bare["memory_mb"]:.0f} -> {got["memory_mb"]:.0f} MB, '
               f'+{more:.0f})', more <= MEMORY_MB)
    checks.add(f'no bot leaves ({bare["left"]}, {got["left"]})', bare['left'] == got['left'] == 0)
    checks.add('stop ends both servers within 30 s', bare['stopped'] and got['stopped'])
    errors = bare['errors'] + got['errors']
    checks.add(f'no ERROR line in the logs {errors[:2]}', not errors)
    checks.done()


asyncio.run(main())
