# A bot that stops reading its socket, and the measurement of what that does to
# a plugin: does a host call that waits for the writer of the connection
# (send-packet) stop the plugin while the client does not read?
#
#   PUMPKIN_0_2_1=... python3 stall.py <version> <port>   (needs the probe, see README.md)
#
# StallBot is also the client of the live checks that need one (L5).
import asyncio, os, sys, time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'probe', 'scenarios'))
from probe import *  # noqa: E402,F403


class StallBot(Bot):
    """Stops reading for good once `frozen` is set and keeps the socket open."""
    frozen = False

    async def _packet(self):
        if self.frozen:
            await asyncio.Event().wait()
        return await super()._packet()


async def timed(s, line, timeout=90):
    t = time.time()
    try:
        got = await s.cmd(line, timeout=timeout, quiet=True)
    except TimeoutError:
        got = f'NO ANSWER within {timeout}s'
    dt = time.time() - t
    print(f'  {dt:7.2f}s  tt> {line[:60]}  = {got[:160]}')
    return dt


async def main():
    ver, port = sys.argv[1], int(sys.argv[2])
    s = Server(f'stall-{ver}', ver, port, [PLUGIN])
    await s.start()
    try:
        a = StallBot('TbStall', port)
        a.task = asyncio.ensure_future(a.run())
        await asyncio.wait_for(a.in_game.wait(), 60)
        await asyncio.sleep(1.0)
        print('  bot:', a.closed or 'in game')
        print('baseline (client reads):')
        await timed(s, 'tt lev TbStall 1000')
        await timed(s, 'tt sys TbStall 0 hello')
        a.frozen = True
        t0 = time.time()
        print('client stopped reading; flooding its connection:')
        await timed(s, 'tt tick 1400 0')  # a task every tick for 70 s, reports the largest gap
        for _ in range(3):
            await timed(s, 'tt bench 30000', timeout=120)
        print(f'after the flood ({time.time() - t0:.1f}s since the stall):')
        await timed(s, 'tt sys TbStall 0 enqueue-only call')
        await timed(s, 'tt lev TbStall 1000', timeout=120)  # send-packet: waits for the writer
        print(f'  ({time.time() - t0:.1f}s since the stall)')
        try:
            line = await s.wait_for('tick done', 90, start=0)
            print('  ', line[:300])
        except TimeoutError:
            print('   no "tick done" line')
        print('  bot state:', a.closed or 'still connected (frozen)')
    finally:
        await s.stop()


if __name__ == '__main__':
    asyncio.run(main())
