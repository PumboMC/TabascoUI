# L6: with PumpkinPIE the header and the names show its values; without it the
# placeholders stay as written and the log has one line about it; `/ui parse`
# by a bot, for a text with a color, a font, a click and a hover in a hover,
# gives a system message with those fields.
#
#   PUMPKIN_PIE_WASM=/path/to/pumpkin_pie_plugin.wasm python3 l6.py <version> <port> [work dir]
#
# The run without PumpkinPIE uses the next port.
import asyncio, glob, os, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, plain, texts  # noqa: E402

PIE = os.environ.get('PUMPKIN_PIE_WASM', '')
TABLIST = '''header = ["&6L6 %server_online% online"]
footer = ["&7Ping %player_ping%"]
name = "&b{name} %player_name%"
sort-by = ""
'''
PARSE = ("<red><font:minecraft:uniform><click:run_command:'/spawn'>"
         "<hover:show_text:'<b>Go <hover:show_text:\\'deep\\'>mid</hover>'>Spawn %player_name%")


def shown(bot, uuid):
    got = [e.get('display') for t, n, f in bot.log if n == 'player_info_update' and f['actions'] & 0x20
           for e in f['entries'] if e['uuid'] == uuid]
    return plain(got[-1]) if got and got[-1] is not None else None


def header(bot):
    got = [f for t, n, f in bot.log if n == 'tab_list']
    return plain(got[-1]['header']) if got else None


async def run(checks, version, port, work, with_pie):
    plugins = [live.PLUGIN] + ([PIE] if with_pie else [])
    tag = 'pie' if with_pie else 'nopie'
    s = live.Server(f'l6-{tag}-{version}', version, port, plugins, work)
    await s.start()
    bots = []
    try:
        bots = await join(port, 'TbAlfa', 'TbBeta')
        alfa, beta = bots
        data = os.path.dirname(glob.glob(os.path.join(s.dir, '**', 'config.last-good'), recursive=True)[0])
        open(os.path.join(data, 'tablist.toml'), 'w').write(TABLIST)
        await s.cmd('ui reload')
        await asyncio.sleep(3)
        if with_pie:
            checks.add(f'{tag}: the header shows the value of PumpkinPIE ({header(alfa)!r})', header(alfa) == 'L6 2 online')
            checks.add(f'{tag}: names show it ({shown(alfa, beta.uuid)!r})', shown(alfa, beta.uuid) == 'TbBeta TbBeta')
            await s.cmd('op TbAlfa')
            await asyncio.sleep(0.5)
            alfa.command('ui parse TbAlfa ' + PARSE)
            await asyncio.sleep(1.5)
            chat = [f['content'] for t, n, f in alfa.log if n == 'system_chat' and not f['overlay']]
            line = next((c for c in chat if plain(c) == 'Spawn TbAlfa'), None)
            fields = []
            for text, st in texts(line):
                if text:
                    click, hover = st.get('click_event') or {}, st.get('hover_event') or {}
                    deep = [plain(x['hover_event'].get('value')) for _, x in texts(hover.get('value')) if x.get('hover_event')]
                    fields.append((st.get('color'), st.get('font'), click.get('command'), plain(hover.get('value')), deep))
            want = ('red', 'minecraft:uniform', '/spawn', 'Go mid', ['deep'])
            checks.add(f'{tag}: /ui parse gives the fields of the plan {fields}', bool(fields) and all(f == want for f in fields))
            replies = [plain(c) for c in chat]
            checks.add(f'{tag}: and says every placeholder has an answer', any('Every placeholder has an answer' in r for r in replies))
        else:
            checks.add(f'{tag}: the header keeps the placeholder ({header(alfa)!r})', header(alfa) == 'L6 %server_online% online')
            checks.add(f'{tag}: names keep it ({shown(alfa, beta.uuid)!r})', shown(alfa, beta.uuid) == 'TbBeta %player_name%')
            lines = s.lines_since(0, r'PumpkinPIE is not installed')
            checks.add(f'{tag}: one line about the missing PumpkinPIE {lines}', len(lines) == 1)
        checks.add(f'{tag}: no packet a vanilla client rejects', not any(b.violations for b in bots))
        for b in bots:
            b.close()
    finally:
        checks.add(f'{tag}: stop ends the server within 30 s', await s.stop())
    checks.add(f'{tag}: no ERROR line in the log', not s.errors())


async def main():
    version, port, work = live.args()
    if not os.path.exists(PIE):
        sys.exit('PUMPKIN_PIE_WASM must name a PumpkinPIE build')
    checks = live.Checks()
    await run(checks, version, port, work, True)
    await run(checks, version, port + 1, work, False)
    checks.done()


asyncio.run(main())
