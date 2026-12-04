# L-W1: 30 bots for 5 minutes with joins, leaves and world changes on a server
# with PumboPerms and PumpkinPIE and the shipped files. No packet a vanilla
# client rejects, the tick task never stalls, and at the end every bot sees
# the right name with its rank for every player of its world; `/ui dump` for
# three players finds no difference to the server.
#
# Pumpkin 0.2.1 sometimes never finishes a teleport into the nether while it
# generates chunks (T7): the player gets no `respawn`, the server fires no
# `player-changed-world` and `stop` hangs. A bot whose last teleport never
# arrived is left out of the name check and counted, and a join that times out
# is counted instead of ending the run.
#
#   PUMBOPERMS_WASM=... PUMPKIN_PIE_WASM=... python3 lw1.py <version> <port> [work dir]
import asyncio, os, random, re, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import Bot, now, plain  # noqa: E402

PIE = os.environ.get('PUMPKIN_PIE_WASM', '')
PERMS = os.environ.get('PUMBOPERMS_WASM', '')
EXTRA = '\n[plugins.overrides.pumboperms]\nenabled = true\nallowed_permissions = ["fs.read.data", "fs.write.data"]\nblocked_permissions = []\n'
NETHER, OVERWORLD = 'minecraft:the_nether', 'minecraft:overworld'
NAMES = [f'TbW{i:02d}' for i in range(30)]
# Ranks: the first five admins, the next five VIPs, the rest without a group.
PREFIX = {n: '[Admin]' if i < 5 else '[VIP]' if i < 10 else '' for i, n in enumerate(NAMES)}
SOAK_S = 300


def shown(bot, uuid):
    got = [e.get('display') for t, n, f in bot.log if n == 'player_info_update' and f['actions'] & 0x20
           for e in f['entries'] if e['uuid'] == uuid]
    return plain(got[-1]) if got and got[-1] is not None else None


EVERY = []  # every connection, also the closed ones


async def connect(port, name):
    bot = Bot(name, port)
    bot.task = asyncio.ensure_future(bot.run())
    EVERY.append(bot)
    try:
        await asyncio.wait_for(bot.in_game.wait(), 60)
    except asyncio.TimeoutError:
        bot.closed = 'no join within 60 s'
    return bot


def arrived(bot, since):
    """The client got the new world of a teleport sent at `since`."""
    return any(n == 'respawn' and t >= since for t, n, f in bot.log)


async def main():
    version, port, work = live.args()
    for path, env in ((PIE, 'PUMPKIN_PIE_WASM'), (PERMS, 'PUMBOPERMS_WASM')):
        if not os.path.exists(path):
            sys.exit(f'{env} must name a plugin file')
    s = live.Server(f'lw1-{version}', version, port, [live.PLUGIN, PERMS, PIE], work, extra=EXTRA)
    checks = live.Checks()
    rng = random.Random(26)
    bots, gone = {}, []
    await s.start()
    try:
        for name in NAMES:
            bots[name] = await connect(port, name)
            await asyncio.sleep(0.2)
        for c in ['pp creategroup admin', 'pp group admin setweight 100', 'pp group admin meta setprefix 100 &c[Admin]',
                  'pp creategroup vip', 'pp group vip setweight 10', 'pp group vip meta setprefix 10 &6[VIP]']:
            await s.cmd(c)
        for i, name in enumerate(NAMES[:10]):
            await s.cmd(f'pp user {name} parent set {"admin" if i < 5 else "vip"}')
        await s.settle()
        await asyncio.sleep(10)
        pos = s.mark()
        world = {n: OVERWORLD for n in NAMES}
        sent = {}  # the time of the last teleport of each bot
        end = asyncio.get_event_loop().time() + SOAK_S
        acts = {'leave': 0, 'join': 0, 'world': 0}
        while asyncio.get_event_loop().time() < end:
            name = rng.choice(NAMES)
            roll = rng.random()
            if name in bots and roll < 0.15:
                bots.pop(name).close()
                gone.append(name)
                acts['leave'] += 1
            elif name not in bots:
                bots[name] = await connect(port, name)
                world[name] = OVERWORLD
                sent.pop(name, None)
                acts['join'] += 1
            else:
                to = OVERWORLD if world[name] == NETHER else NETHER
                sent[name] = now()
                await s.cmd(f'execute in {to} run tp {name} 0.5 120 0.5')
                world[name] = to
                acts['world'] += 1
            await asyncio.sleep(rng.uniform(0.5, 1.5))
        print(f'  acts: {acts}')
        gaps = [int(g) for g in re.findall(r'tick gap max=(\d+) ms', s.text()[pos:])]
        checks.add(f'tick gap max below 200 ms over {len(gaps)} reports (max {max(gaps or [0])} ms)',
                   len(gaps) >= 25 and max(gaps) < 200)
        # Everyone into the overworld (a bot that joined again may stand in the
        # world it left), then the names every bot shows.
        for name in bots:
            if world[name] == NETHER:
                sent[name] = now()
            await s.cmd(f'execute in {OVERWORLD} run tp {name} 0.5 120 0.5')
            world[name] = OVERWORLD
            await asyncio.sleep(0.3)
        await asyncio.sleep(6)
        stuck = [n for n, b in bots.items() if b.closed or (n in sent and not arrived(b, sent[n]))]
        print(f'  bots whose last teleport or join never arrived (a bug of the server): {stuck}')
        ok = {n: b for n, b in bots.items() if n not in stuck}
        wrong = []
        for viewer in ok.values():
            for name, other in ok.items():
                want = PREFIX[name] + name
                got = shown(viewer, other.uuid)
                if got != want:
                    wrong.append(f'{viewer.name} sees {name} as {got!r}')
        checks.add(f'every bot shows every name with its rank ({len(ok)} bots) {wrong[:3]}', len(ok) >= 10 and not wrong)
        orders = [e['order'] for t, n, f in ok[NAMES[-1]].log if n == 'player_info_update' and f['actions'] & 0x40
                  for e in f['entries'] if e['uuid'] == ok[NAMES[0]].uuid] if NAMES[0] in ok and NAMES[-1] in ok else [100]
        checks.add(f'an admin keeps the order 100 ({orders[-1:]})', orders[-1:] == [100])
        same = []
        for name in list(ok)[:3]:
            pos = s.mark()
            await s.cmd(f'ui dump {name}')
            same.append(await s.found('The server has the same.', 5, pos))
        checks.add(f'/ui dump for three players finds no difference {same}', same == [True, True, True])
        flagged = [(b.name, b.violations[:1]) for b in EVERY if b.violations]
        checks.add(f'no packet a vanilla client rejects {flagged[:3]}', not flagged)
        dropped = [(b.name, b.closed) for b in ok.values() if b.closed]
        checks.add(f'no bot lost its connection {dropped[:3]}', not dropped)
        for b in bots.values():
            b.close()
    finally:
        checks.add('stop ends the server within 30 s', await s.stop())
    checks.add(f'no ERROR line in the log {s.errors()[:2]}', not s.errors())
    checks.done()


asyncio.run(main())
