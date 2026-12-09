# L20: Tab completion for /ui on a real server. A client asks the server for the
# completions of a line while typing; the server offers the subcommands, the
# parts of the screen after `toggle` and the nicks of the players online, and
# runs a command for a selector in place of a player. No request crashes the
# server.
#   PUMPKIN_0_2_2=... python3 tools/tabasco-live/scenarios/l20.py 0.2.2 <port> <work dir>
import asyncio, os, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, now, plain  # noqa: E402

# Pumpkin asks to confirm an op command without this key.
EXTRA = '\n[plugins]\nask_permission_confirmation = false\n'
OP, PLAYER = 'TbOp7x', 'TbPl7x'
SUBS = {'help', 'version', 'reload', 'parse', 'dump', 'resync', 'toggle', 'cpu', 'pack', 'export', 'import'}


async def main():
    version, port, work = live.args()
    s = live.Server(f'l20-{version}', version, port, [live.PLUGIN], work, extra=EXTRA, telemetry=True)
    checks = live.Checks()
    try:
        await s.start()
        op, player = await join(port, OP, PLAYER)
        await s.cmd(f'op {OP}')
        await asyncio.sleep(1)

        async def asks(bot, text):
            out = await bot.suggest(text)
            checks.add(f'the server survives the request {text!r}', s.p.poll() is None)
            return out or []

        async def reply(bot, line):
            t = now()
            bot.command(line)
            await asyncio.sleep(0.8)
            return [plain(f['content']) for _, n, f in bot.since(t, 'system_chat')]

        # The op is offered every subcommand and help.
        subs = await asks(op, '/ui ')
        checks.add(f'/ui offers ten subcommands and help {sorted(subs)}', set(subs) == SUBS)
        # toggle offers the parts of the screen a player may hide.
        toggle = await asks(op, '/ui toggle ')
        checks.add(f'/ui toggle offers scoreboard and actionbar {sorted(toggle)}',
                   sorted(toggle) == ['actionbar', 'scoreboard'])
        # resync offers the nicks of the players online, the other bot among them.
        nicks = await asks(op, '/ui resync ')
        checks.add(f'/ui resync offers the online nicks {sorted(nicks)}', PLAYER in nicks)
        # Every player has /ui, so a player without rights is offered the same.
        p_subs = await asks(player, '/ui ')
        checks.add(f'a player without rights is offered the subcommands too {sorted(p_subs)}', set(p_subs) == SUBS)
        p_toggle = await asks(player, '/ui toggle ')
        checks.add('... and the parts of the screen', sorted(p_toggle) == ['actionbar', 'scoreboard'])

        # RELOAD from the console runs through the greedy fallback (any case).
        pos = s.mark()
        await s.cmd('ui RELOAD')
        checks.add('ui RELOAD reloads', await s.found('Configuration reloaded', 10, pos))
        # An unknown subcommand gets the reply of the plugin, not of Pumpkin.
        said = await reply(op, 'ui nope')
        checks.add(f'ui nope gets the reply of the plugin {said}', any('nope' in x for x in said))
        # A player argument that names nobody: no nick in the message.
        said = await reply(op, 'ui resync Nikt')
        checks.add(f'ui resync Nikt says no player was found {said}',
                   any('No player was found' in x for x in said) and not any('Nikt' in x for x in said))
        # A selector in place of a player runs the command for each: @a for both bots.
        said = await reply(op, 'ui toggle scoreboard @a')
        checks.add(f'ui toggle scoreboard @a answers for both bots {said}',
                   any(OP in x for x in said) and any(PLAYER in x for x in said))

        checks.add('no packet a vanilla client rejects', not op.violations and not player.violations)
        op.close()
        player.close()
        crash = os.path.join(s.dir, 'crash-reports')
        checks.add('no crash report', not (os.path.isdir(crash) and os.listdir(crash)))
    finally:
        checks.add('stop ends the server within 30 s', await s.stop())
    checks.add(f'no ERROR line in the log {s.errors()}', not s.errors())
    checks.done()


asyncio.run(main())
