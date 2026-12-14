# L4: the first start writes the files into `plugins/data/tabasco/`; a broken
# config.toml and `ui reload`: the reply names the file and the key and the
# config stays; a restart with the broken file starts from the last set that
# worked. The number online under the earlier name of the plugin is an
# unknown placeholder: the reload takes it without a warning, the header shows
# it as written and the log has one line about it.
import asyncio, glob, os, re, shutil, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, plain  # noqa: E402

BROKEN = '[performance]\nmax-ms-per-tick = "fast"\n'
# The number online under the earlier name of the plugin.
OLD = '%' + 'pumbo' + 'tabasco_online%'


async def main():
    version, port, work = live.args()
    s = live.Server(f'l4-{version}', version, port, [live.PLUGIN], work, telemetry=True)
    checks = live.Checks()
    errors = []
    try:
        await s.start()
        checks.add('first start writes config.toml', await s.found('TabascoUI wrote config.toml', 5))
        found = glob.glob(os.path.join(s.dir, '**', 'config.last-good', 'config.toml'), recursive=True)
        data = os.path.dirname(os.path.dirname(found[0])) if found else ''
        shipped = open(os.path.join(live.REPO, 'plugins/tabasco-pumpkin/assets/config.toml')).read()
        print(f'  data folder: {os.path.relpath(data, s.dir) if data else "?"}')
        checks.add('the data folder is plugins/data/tabasco', data and os.path.relpath(data, s.dir) == 'plugins/data/tabasco')
        read = lambda *p: open(os.path.join(data, *p)).read() if data else ''
        checks.add('config.toml, .generated/ and config.last-good/ hold the shipped file',
                   read('config.toml') == read('.generated', 'config.toml') == read('config.last-good', 'config.toml') == shipped)
        bots = [await join(port, 'TbAlfa')]
        pos = s.mark()
        await s.cmd('ui dump TbAlfa')
        checks.add('ui dump names what TbAlfa holds', await s.found('Player TbAlfa', 10, pos))
        pos = s.mark()
        await s.cmd('ui resync TbAlfa')
        checks.add('ui resync answers', await s.found('TbAlfa gets everything again', 10, pos))
        # A repair keeps the scoreboard lines: three in a row, each time the bot
        # still holds the line team tb_l0 and the dump finds no difference.
        for i in range(3):
            pos = s.mark()
            await s.cmd('ui resync TbAlfa')
            await s.found('TbAlfa gets everything again', 10, pos)
            await asyncio.sleep(1.5)
            checks.add(f'repair {i + 1} keeps the line team tb_l0',
                       'tb_l0' in bots[0].teams and bots[0].team_of.get('§0') == 'tb_l0')
            pos = s.mark()
            await s.cmd('ui dump TbAlfa')
            checks.add(f'repair {i + 1} dump finds no difference', await s.found('The server has the same.', 10, pos))
        # A placeholder under the earlier name is an unknown one.
        tablist = read('tablist.toml')
        open(os.path.join(data, 'tablist.toml'), 'w').write(tablist.replace('%tabasco_online%', OLD))
        pos = s.mark()
        await s.cmd('ui reload')
        await asyncio.sleep(2.5)
        reply = s.lines_since(pos, r'Configuration reloaded|Reloaded with|ot reloaded')
        heads = [plain(f['header']) for t, n, f in bots[0].log if n == 'tab_list']
        about = s.lines_since(pos, r'(INFO|WARN) \[plugin\].*' + re.escape(OLD))
        checks.add(f'{OLD} reloads without a warning {reply}', len(reply) == 1 and 'Configuration reloaded' in reply[0])
        checks.add(f'... shows as written {heads[-1:]}', bool(heads) and OLD in heads[-1])
        checks.add(f'... and the log has one line about it {about}', len(about) == 1 and 'nobody answers' in about[0])
        open(os.path.join(data, 'tablist.toml'), 'w').write(tablist)
        open(os.path.join(data, 'config.toml'), 'w').write(BROKEN)
        pos = s.mark()
        await s.cmd('ui reload')
        checks.add('ui reload names the file and the key',
                   await s.found('config.toml: performance.max-ms-per-tick', 10, pos))
        checks.add('the last good set stays', read('config.last-good', 'config.toml') == shipped)
        checks.add('no packet a vanilla client rejects', not any(b.violations for b in bots))
        for b in bots:
            b.close()
    finally:
        checks.add('stop ends the server within 30 s', await s.stop())
    errors += s.errors()
    shutil.copy(s.logf, os.path.join(s.dir, 'console-1.log'))
    # The same folder again, with the broken file in it.
    try:
        await s.start()
        checks.add('restart names the broken key', await s.found('config.toml: performance.max-ms-per-tick', 10, 0))
        checks.add('restart runs on the last good set', await s.found('started with the last files that worked', 10, 0))
        checks.add('the broken file stays for its owner', read('config.toml') == BROKEN)
        open(os.path.join(data, 'config.toml'), 'w').write('language = "pl"\n')
        pos = s.mark()
        await s.cmd('ui reload')
        checks.add('a fixed file reloads', await s.found('Configuration reloaded', 10, pos))
        checks.add('and becomes the last good set', read('config.last-good', 'config.toml') == 'language = "pl"\n')
    finally:
        checks.add('stop ends the server within 30 s', await s.stop())
    errors += s.errors()
    checks.add(f'no ERROR line in the logs {errors}', not errors)
    checks.done()


asyncio.run(main())
