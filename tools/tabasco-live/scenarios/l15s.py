# L15s: nicks suggested after `@` in chat. With chat on, each bot gets the
# completions packet of its chat box (`custom_chat_completions`, action 2:
# set) with `@<nick>` of every other bot: after the first two join, after a
# third joins (in the lists of the others) and after it leaves (out of them
# again). Each list is one waiting call of the tick task, timed in the debug
# log. With `highlight = ""` and `ui reload` a new bot brings no packet.
#
#   python3 l15s.py <version> <port> [work dir]
import asyncio, glob, os, re, sys, time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join  # noqa: E402

ASSETS = os.path.join(live.REPO, 'plugins/tabasco-pumpkin/assets')
CONFIG = open(os.path.join(ASSETS, 'config.toml')).read().replace('chat = false', 'chat = true ')
# The nicks after `@` are off in the shipped file.
CHAT = open(os.path.join(ASSETS, 'chat.toml')).read().replace('suggestions = false', 'suggestions = true ')
SENT = re.compile(r'suggested (\d+) nicks to (\w+) in (\d+) µs')


def packets(bot):
    return [f for t, n, f in bot.log if n == 'custom_chat_completions']


def offered(bot):
    """What the chat box of the bot offers now."""
    got = packets(bot)
    return sorted(got[-1]['entries']) if got else []


async def until(cond, timeout):
    end = time.time() + timeout
    while time.time() < end:
        if cond():
            return True
        await asyncio.sleep(0.1)
    return cond()


async def reload(s, data, file, text):
    open(os.path.join(data, file), 'w').write(text)
    pos = s.mark()
    await s.cmd('ui reload')
    return await s.found('Configuration reloaded', 5, pos)


async def main():
    version, port, work = live.args()
    s = live.Server(f'l15s-{version}', version, port, [live.PLUGIN], work)
    checks = live.Checks()
    bots = []
    try:
        await s.start()
        data = os.path.dirname(glob.glob(os.path.join(s.dir, '**', 'tabasco', 'config.last-good'), recursive=True)[0])
        checks.add('chat turned on with ui reload', await reload(s, data, 'config.toml', CONFIG))
        checks.add('nicks after @ turned on with ui reload', await reload(s, data, 'chat.toml', CHAT))
        alfa, beta = await join(port, 'TbAlfa', 'TbBeta')
        bots += [alfa, beta]
        both = lambda a, b: offered(alfa) == a and offered(beta) == b
        checks.add('each of two bots is offered the other',
                   await until(lambda: both(['@TbBeta'], ['@TbAlfa']), 3))
        gamma = await join(port, 'TbGamma')
        bots.append(gamma)
        checks.add('a third bot is in the lists of the others and gets both of them',
                   await until(lambda: both(['@TbBeta', '@TbGamma'], ['@TbAlfa', '@TbGamma'])
                               and offered(gamma) == ['@TbAlfa', '@TbBeta'], 3))
        gamma.close()
        checks.add('its leave takes it out of the lists again',
                   await until(lambda: both(['@TbBeta'], ['@TbAlfa']), 3))
        every = [f for b in bots for f in packets(b)]
        checks.add(f'every packet sets the whole list (action 2), {len(every)} packets',
                   every and all(f['action'] == 2 for f in every))
        calls = [(m.group(2), int(m.group(1)), int(m.group(3))) for m in SENT.finditer(s.text())]
        print(f'  waiting calls (nick, nicks, µs): {calls}')
        checks.add(f'one timed call per list: {len(calls)} calls for {len(every)} packets', len(calls) == len(every))
        # The highlight off: no list goes any more.
        before = {b.name: len(packets(b)) for b in (alfa, beta)}
        off = CHAT.replace('highlight = "&e"', 'highlight = ""  ')
        checks.add('mentions turned off with ui reload', await reload(s, data, 'chat.toml', off))
        delta = await join(port, 'TbDelta')
        bots.append(delta)
        await asyncio.sleep(3)
        after = {b.name: len(packets(b)) for b in (alfa, beta)}
        checks.add(f'with mentions off a new bot brings no list {before} {after} {len(packets(delta))}',
                   before == after and not packets(delta))
        checks.add('no packet a vanilla client rejects', not any(b.violations for b in bots))
        checks.add('every bot stayed connected', not any(b.closed for b in (alfa, beta, delta)))
        for b in bots:
            b.close()
    finally:
        checks.add('stop ends the server within 30 s', await s.stop())
    errors = s.errors()
    checks.add(f'no ERROR line in the log {errors}', not errors)
    checks.done()


asyncio.run(main())
