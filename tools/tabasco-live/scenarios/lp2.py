# L-P2: the showcase under 100 bots. The files of examples/showcase go into
# the data folder before the first start, without PumboPerms and PumpkinPIE;
# 100 bots join, 20 a second. From 10 s after the last join, a window of 20 s:
# the work of the plugin a second, the runs of its tick task a second and its
# longest run (`/ui cpu`), and the longest gap between two runs (`tick gap
# max`). The animations of the showcase ask for more renders than a budget of
# 2 ms a tick holds, so frames drop (the check prints how many were shown)
# while the tick keeps its time. The bots of `loadgen` only stay online and
# have no client model.
#
#   LOADGEN=/path/to/loadgen python3 tools/tabasco-live/scenarios/lp2.py <version> <port> [work dir]
import asyncio, os, re, shutil, sys, time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402

BOTS, WINDOW_S = 100, 20
SHOWCASE = os.path.join(live.REPO, 'examples', 'showcase')
# A Mac measured on 2026-11-13 with other servers running: 45-59 ms of work a
# second (the budget is 40), 20 runs a second, gaps up to 68 ms. The longest
# run counts from the start, joins included, where the nicks suggested to each
# player after a join wait for his client: 10-42 ms.
WORK_MS, RUNS, LONGEST_MS, GAP_MS = 75, 18, 50, 100


async def main():
    version, port, work = live.args()
    s = live.Server(f'lp2-{version}', version, port, [live.PLUGIN], work, telemetry=True)
    shutil.copytree(SHOWCASE, os.path.join(s.dir, 'plugins', 'data', 'pumbotabasco'),
                    ignore=shutil.ignore_patterns('README.md'))
    joined = lambda: s.text().count(' joined the game')
    checks, bots = live.Checks(), None
    await s.start()
    try:
        await asyncio.sleep(5)
        bots = live.loadgen(port, BOTS, 'TbQ', os.path.join(s.dir, 'loadgen.txt'))
        end = time.time() + BOTS / 20 + 60
        while joined() < BOTS and time.time() < end:
            await asyncio.sleep(0.5)
        checks.add(f'all {BOTS} bots join ({joined()})', joined() == BOTS)
        await asyncio.sleep(10)
        a, pos, t0 = await s.cpu(), s.mark(), time.time()
        await asyncio.sleep(WINDOW_S)
        b, dt = await s.cpu(), time.time() - t0
        work, runs = (b['work_us'] - a['work_us']) / 1e3 / dt, (b['runs'] - a['runs']) / dt
        shown, asked = (b['frames'][0] - a['frames'][0], b['frames'][1] - a['frames'][1]) if a['frames'] else (0, 0)
        print(f'  frames of animations shown in the window: {shown} of {asked} ({100 * shown / max(asked, 1):.0f}%)')
        checks.add(f'the plugin works at most {WORK_MS} ms a second ({work:.0f} ms)', work <= WORK_MS)
        checks.add(f'its tick task runs at least {RUNS} times a second ({runs:.1f})', runs >= RUNS)
        checks.add(f'its longest run since the start is at most {LONGEST_MS} ms ({b["longest_us"] / 1e3:.1f} ms)',
                   b['longest_us'] <= LONGEST_MS * 1e3)
        gaps = [int(g) for g in re.findall(r'tick gap max=(\d+) ms', s.text()[pos:])]
        checks.add(f'tick gap max in the window stays at most {GAP_MS} ms {gaps}', gaps and max(gaps) <= GAP_MS)
        left = s.text().count(' left the game')
        checks.add(f'no bot leaves ({left})', left == 0)
    finally:
        if bots:
            bots.terminate()  # by PID
        checks.add('stop ends the server within 30 s', await s.stop())
    checks.add(f'no ERROR line in the log {s.errors()[:2]}', not s.errors())
    checks.done()


asyncio.run(main())
