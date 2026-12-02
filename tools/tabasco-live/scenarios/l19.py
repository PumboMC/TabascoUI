# L19: the action bar. With `features.actionbar` on, a bot gets its line within
# 2 s of the join, with the text and color exactly as in the file, and the same
# line again about every 1.5 s, never later than 1.6 s after the one before.
# A line that holds while one player is online shows the time online, which
# changes every second; a second bot switches both to the other line. A pause
# asked over IPC by another plugin (the measurement plugin) stops the line of
# that bot for its seconds while the other plugin shows its own, and the line
# comes back at once after it. `/pt toggle actionbar` stops it, the switch off
# and `pt reload` too, and nothing goes after the end, no empty text either.
#
#   python3 l19.py <version> <port> [work dir]
import asyncio, glob, json, os, sys, time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, now, plain, texts  # noqa: E402

PROBE = os.path.join(live.HERE, 'probe', 'target', 'wasm32-wasip2', 'release', 'tabtest.wasm')
ASSETS = os.path.join(live.REPO, 'plugins/pumbo-tabasco-pumpkin/assets')
CONFIG = open(os.path.join(ASSETS, 'config.toml')).read()
CONDITIONS = open(os.path.join(ASSETS, 'conditions.toml')).read() + '\n[crowd]\nall = ["%pumbotabasco_online% >= 2"]\n'
HUD = '[[bars]]\ntext = "<#fffffe>HUD"\n'
BARS = ('[[bars]]\nwhen = "crowd"\ntext = "<#fffffe>Crowd %pumbotabasco_online%"\n\n'
        '[[bars]]\ntext = "<#fffffe>Alone %pumbotabasco_time_online%"\n')


def bars(bot, since=0.0, until=None):
    """(time, plain text, the texts with a color of their own) of every action bar the bot got."""
    out = []
    for t, n, f in bot.log:
        if n == 'set_action_bar_text' and t >= since and (until is None or t <= until):
            colored = [(text, str(style.get('color')).lower()) for text, style in texts(f['text']) if text]
            out.append((t, plain(f['text']), colored))
    return out


def gaps(got):
    return [round(b[0] - a[0], 2) for a, b in zip(got, got[1:])]


async def until(cond, timeout):
    end = time.time() + timeout
    while time.time() < end:
        if cond():
            return True
        await asyncio.sleep(0.1)
    return cond()


async def reload(s, data, files):
    for file, text in files.items():
        open(os.path.join(data, file), 'w').write(text)
    pos = s.mark()
    await s.cmd('pt reload')
    return await s.found('Configuration reloaded', 5, pos)


async def main():
    version, port, work = live.args()
    s = live.Server(f'l19-{version}', version, port, [live.PLUGIN, PROBE], work)
    checks = live.Checks()
    bots = []
    try:
        await s.start()
        data = os.path.dirname(glob.glob(os.path.join(s.dir, '**', 'pumbotabasco', 'config.last-good'), recursive=True)[0])
        on = CONFIG.replace('actionbar = false', 'actionbar = true ')
        checks.add('the action bar turned on with pt reload',
                   await reload(s, data, {'config.toml': on, 'actionbar.toml': HUD, 'conditions.toml': CONDITIONS}))
        t0 = now()
        alfa = await join(port, 'TbAlfa')
        bots.append(alfa)
        checks.add('the line arrives within 2 s of the join', await until(lambda: bars(alfa, t0), 2.5)
                   and bars(alfa, t0)[0][0] - t0 <= 2.0)
        await asyncio.sleep(10)
        got = bars(alfa, t0)
        exact = {(text, tuple(colored)) for _, text, colored in got}
        checks.add(f'... exactly as in the file, every time {exact}', exact == {('HUD', (('HUD', '#fffffe'),))})
        g = gaps(got)
        checks.add(f'the same line again in time: {len(got)} packets in 10 s, gaps {min(g)}-{max(g)} s',
                   len(got) >= 6 and max(g) <= 1.6 and min(g) >= 1.3)
        # Conditions and values.
        checks.add('two lines by condition read with pt reload', await reload(s, data, {'actionbar.toml': BARS}))
        t1 = now()
        await asyncio.sleep(3.5)
        alone = [text for _, text, _ in bars(alfa, t1 + 0.5)]
        checks.add(f'alone, the line follows the time online {sorted(set(alone))}',
                   len(set(alone)) >= 2 and all(text.startswith('Alone ') for text in alone))
        t2 = now()
        beta = await join(port, 'TbBeta')
        bots.append(beta)
        crowd = lambda b: [text for _, text, _ in bars(b, t2)][-1:] == ['Crowd 2']
        checks.add('a second bot switches both to the line of the condition',
                   await until(lambda: crowd(alfa) and crowd(beta), 3))
        # A pause of another plugin.
        await asyncio.sleep(1)
        pause = json.dumps({'op': 'actionbar-pause', 'uuid': alfa.uuid, 'seconds': 4}, separators=(',', ':'))
        t3 = now()
        reply = await s.cmd(f'tt ipc pumbotabasco {pause}')
        checks.add(f'actionbar-pause answered {reply}', reply.startswith('{"ok":true}'))
        await s.cmd('tt ab TbAlfa &cOther plugin')
        await asyncio.sleep(5)
        during = [(round(t - t3, 2), text) for t, text, _ in bars(alfa, t3 + 0.3, t3 + 3.8)]
        checks.add(f'during the pause only the other plugin reaches TbAlfa {during}',
                   [text for _, text in during] == ['Other plugin'])
        back = [t - t3 for t, text, _ in bars(alfa, t3 + 3.8) if text == 'Crowd 2']
        checks.add(f'... and the line comes back {round(back[0], 2) if back else None} s after the pause began',
                   bool(back) and back[0] <= 4.7)
        checks.add('TbBeta kept his line meanwhile', max(gaps(bars(beta, t3, t3 + 4))) <= 1.6)
        # Hidden by the player.
        t4 = now()
        alfa.command('pt toggle actionbar')
        await asyncio.sleep(0.5)
        t5 = now()
        await asyncio.sleep(3.5)
        checks.add(f'/pt toggle actionbar: nothing more reaches TbAlfa {bars(alfa, t5)}', bars(alfa, t5) == [])
        said = [plain(f['content']) for t, n, f in alfa.log if n == 'system_chat' and t >= t4]
        checks.add(f'... and the reply says so {said}', any('hidden for TbAlfa' in r for r in said))
        t6 = now()
        alfa.command('pt toggle actionbar')
        checks.add('the same command shows it again within 1 s', await until(lambda: bars(alfa, t6), 1.5))
        # The switch off: nothing after the end.
        checks.add('the action bar turned off with pt reload', await reload(s, data, {'config.toml': CONFIG}))
        await asyncio.sleep(0.5)
        t7 = now()
        await asyncio.sleep(3.5)
        checks.add(f'nothing goes after it ended, no empty text either {[bars(b, t7) for b in bots]}',
                   all(bars(b, t7) == [] for b in bots))
        empty = [text for b in bots for _, text, _ in bars(b) if not text.strip()]
        checks.add(f'no empty action bar in the whole run {empty}', not empty)
        checks.add('no packet a vanilla client rejects', not any(b.violations for b in bots))
        for b in bots:
            for v in b.violations:
                print(f'  {b.name}: {v}')
    finally:
        for b in bots:
            b.close()
        checks.add('stop ends the server within 30 s', await s.stop())
    errors = s.errors()
    checks.add(f'no ERROR line in the log {errors}', not errors)
    checks.done()


asyncio.run(main())
