# L10: the scoreboard with the real plugin, the scenario T1 of the measurement
# plugin. A bot gets the objective `tb_sb` in the sidebar slot and a team
# `tb_l<n>` with the entry `§<n>` and a score per line; a changed line is two
# team packets (the update and the entry joining again) and nothing else, also
# after death and respawn; a new title is one update of the objective; a bot
# that comes back gets the scoreboard built again; `/ui toggle scoreboard` of a
# bot without any node given hides his scoreboard, survives a restart of the
# server and shows it again.
#
#   python3 l10.py <version> <port> [work dir]
import asyncio, glob, json, os, shutil, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, now, plain  # noqa: E402

# The first line changes every second (the time the player is online).
BOARD = ('[[boards]]\ntitle = "{title}"\n'
         'lines = ["&7Online for: &f%pumbotabasco_time_online%", "", "&7World: &f%pumbotabasco_world%"]\n')
OBJECTIVE = ('set_objective', 'set_display_objective', 'set_score', 'reset_score')
METHODS = {0: 'create', 1: 'remove', 2: 'update', 3: 'join', 4: 'leave'}


def board(bot, since, until=None):
    """Packets of the scoreboard the bot got since `since`, as short words."""
    out = []
    for t, n, f in bot.log:
        if t < since or (until is not None and t > until):
            continue
        if n == 'set_objective':
            out.append(f"objective {['create', 'remove', 'update'][f['mode']]} {f['objective']}")
        elif n == 'set_display_objective':
            out.append(f"slot {f['slot']} {f['objective']}")
        elif n == 'set_score':
            out.append(f"score {f['owner']} {f['value']}")
        elif n == 'reset_score':
            out.append(f"reset {f['owner']}")
        elif n == 'set_player_team' and f['team'].startswith('tb_l'):
            entities = ' ' + ','.join(f['entities']) if f['method'] in (0, 3, 4) and f['entities'] else ''
            out.append(f"{METHODS[f['method']]} {f['team']}{entities}")
    return out


def lines(bot):
    """The text of each line the bot shows, from the last create or update of its team."""
    out = []
    for i in range(15):
        got = [f['prefix'] for t, n, f in bot.log
               if n == 'set_player_team' and f['team'] == f'tb_l{i}' and f['method'] in (0, 2)]
        if not got:
            break
        out.append(plain(got[-1]))
    return out


def pairs(words, team='tb_l0', entry='§0'):
    """Number of changes of `team` when `words` are only updates, each followed by its entry joining again; else -1."""
    if len(words) % 2:
        return -1
    for update, again in zip(words[::2], words[1::2]):
        if (update, again) != (f'update {team}', f'join {team} {entry}'):
            return -1
    return len(words) // 2


def built(words):
    """The whole scoreboard of three lines was sent."""
    wanted = ['objective create tb_sb', 'slot 1 tb_sb'] + [w for i in range(3) for w in
                                                           (f'create tb_l{i}', f'join tb_l{i} §{i}', f'score §{i} {15 - i}')]
    return all(w in words for w in wanted)


def said(bot, since):
    return [plain(f['content']) for t, n, f in bot.log if n == 'system_chat' and not f['overlay'] and t >= since]


async def main():
    version, port, work = live.args()
    s = live.Server(f'l10-{version}', version, port, [live.PLUGIN], work)
    checks = live.Checks()
    bots, errors = [], []
    await s.start()
    try:
        data = os.path.dirname(glob.glob(os.path.join(s.dir, '**', 'config.last-good'), recursive=True)[0])
        open(os.path.join(data, 'scoreboard.toml'), 'w').write(BOARD.format(title='&6L10'))
        pos = s.mark()
        await s.cmd('ui reload')
        checks.add('the scoreboard of the check is read', await s.found('Configuration reloaded', 10, pos))
        t0 = now()
        alfa, beta = bots = await join(port, 'TbAlfa', 'TbBeta')
        await asyncio.sleep(3)
        got = {b.name: board(b, t0) for b in bots}
        checks.add('each bot gets the objective in the sidebar slot, three line teams with their entries and scores',
                   all(built(w) for w in got.values()))
        shown = {b.name: lines(b) for b in bots}
        checks.add(f'... with the lines of the file {shown}',
                   all(len(l) == 3 and l[0].startswith('Online for: ') and l[1] == '' and l[2] == 'World: overworld'
                       for l in shown.values()))
        # The first line changes every second.
        t1 = now()
        await asyncio.sleep(3.5)
        changes = {b.name: board(b, t1, t1 + 3.5) for b in bots}
        counts = {name: pairs(words) for name, words in changes.items()}
        checks.add(f'a changed line is two team packets, nothing else: changes per bot {counts}',
                   all(c >= 2 for c in counts.values()))
        if not all(c >= 2 for c in counts.values()):
            print(f'  {changes}')
        # A new title is one update of the objective.
        open(os.path.join(data, 'scoreboard.toml'), 'w').write(BOARD.format(title='&bL10 again'))
        t2 = now()
        await s.cmd('ui reload')
        await asyncio.sleep(2.5)
        titles = {b.name: [w for w in board(b, t2) if w.startswith(('objective', 'slot', 'score', 'reset', 'create', 'remove'))]
                  for b in bots}
        checks.add(f'a new title is one update of the objective {titles}',
                   all(w == ['objective update tb_sb'] for w in titles.values()))
        # Death and respawn keep the scoreboard; lines still change.
        await s.settle()
        t3 = now()
        await s.cmd('kill TbAlfa')
        for _ in range(60):
            if any(n == 'respawn' and t >= t3 for t, n, f in alfa.log):
                break
            await asyncio.sleep(0.1)
        respawned = next((t for t, n, f in alfa.log if n == 'respawn' and t >= t3), None)
        checks.add('TbAlfa respawned', respawned is not None)
        await asyncio.sleep(3)
        after = board(alfa, t3)
        checks.add(f'after the respawn lines change as before, the scoreboard stays ({pairs(after)} changes)',
                   pairs(after) >= 2)
        # TbBeta comes back: everything again on the new connection.
        beta.close()
        await asyncio.sleep(1.5)
        t5 = now()
        beta = await join(port, 'TbBeta')
        bots = [alfa, beta]
        await asyncio.sleep(3)
        checks.add('a bot that comes back gets the scoreboard built again', built(board(beta, t5)))
        checks.add(f'... and shows it {lines(beta)}', len(lines(beta)) == 3 and beta.team_of.get('§0') == 'tb_l0')
        # TbAlfa hides it; nothing of it reaches him any more.
        t6 = now()
        alfa.command('ui toggle scoreboard')
        await asyncio.sleep(1.5)
        hidden = board(alfa, t6)
        reply = said(alfa, t6)
        checks.add(f'/ui toggle scoreboard of TbAlfa, who has no node given: {reply}',
                   any('hidden for TbAlfa' in r for r in reply))
        # A change of a line may still come before the removal.
        gone = hidden[hidden.index('objective remove tb_sb') + 1:] if 'objective remove tb_sb' in hidden else None
        checks.add(f'... the objective and the line teams go {hidden}',
                   gone is not None and sorted(gone) == ['remove tb_l0', 'remove tb_l1', 'remove tb_l2'])
        t7 = now()
        await asyncio.sleep(3)
        checks.add(f'... and nothing more reaches him {board(alfa, t7)}, while TbBeta still gets changes',
                   board(alfa, t7) == [] and pairs(board(beta, t7)) >= 2)
        kept = glob.glob(os.path.join(data, 'data', 'players.json'))
        choices = json.load(open(kept[0])) if kept else {}
        keys = {k.replace('-', ''): v for k, v in choices.items()}
        checks.add(f'data/players.json keeps it {choices}', keys.get(alfa.uuid) == ['scoreboard'])
        pos = s.mark()
        await s.cmd('ui dump TbBeta')
        checks.add('/ui dump TbBeta finds no difference', await s.found('The server has the same.', 5, pos))
        checks.add('no packet a vanilla client rejects', not any(b.violations for b in bots))
    finally:
        for b in bots:
            b.close()
        checks.add('stop ends the server within 30 s', await s.stop())
    errors += s.errors()
    shutil.copy(s.logf, os.path.join(s.dir, 'console-1.log'))
    # The same folder again: the choice is still there.
    bots = []
    try:
        await s.start()
        t8 = now()
        alfa, beta = bots = await join(port, 'TbAlfa', 'TbBeta')
        await asyncio.sleep(4)
        checks.add(f'after the restart TbAlfa gets no scoreboard {board(alfa, t8)}',
                   not any(w.startswith('objective') for w in board(alfa, t8)) and 'tb_sb' not in alfa.objectives)
        checks.add('... and TbBeta gets his', built(board(beta, t8)))
        t9 = now()
        alfa.command('ui toggle scoreboard')
        await asyncio.sleep(3)
        checks.add(f'/ui toggle scoreboard again shows it to TbAlfa {said(alfa, t9)}',
                   built(board(alfa, t9)) and any('shows for TbAlfa' in r for r in said(alfa, t9)))
        checks.add('no packet a vanilla client rejects after the restart', not any(b.violations for b in bots))
        for b in bots:
            for v in b.violations:
                print(f'  {b.name}: {v}')
    finally:
        for b in bots:
            b.close()
        checks.add('stop ends the server within 30 s after the restart', await s.stop())
    errors += s.errors()
    checks.add(f'no ERROR line in the logs {errors}', not errors)
    checks.done()


asyncio.run(main())
