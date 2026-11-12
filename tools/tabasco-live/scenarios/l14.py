# L14: export and import. The shipped files with fixed texts in place of the
# ping and the number online, two bots. `pt export` writes one JSON document
# with every config file and its schema; the first line of the header changes
# in it, and `pt import` of that document writes the files (the new header,
# a comment above each key), keeps the old files in `backup/`, and the bots
# get only the difference: one header each, no team, no name, no scoreboard
# line. A document with an error changes no file.
#
#   python3 l14.py <version> <port> [work dir]
import asyncio, glob, json, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, now, plain  # noqa: E402

ASSETS = os.path.join(live.REPO, 'plugins/pumbo-tabasco-pumpkin/assets')
FILES = ['config.toml', 'tablist.toml', 'nametags.toml', 'scoreboard.toml', 'chat.toml', 'animations.toml',
         'conditions.toml']
# Values that change on their own would send packets of their own.
FIXED = {'%pumbotabasco_online%': '2', '%pumbotabasco_ping%': '0'}


def what_changed(bot, since):
    """The packets of PumboTabasco a bot got since `since`, by kind."""
    got = {'header': [], 'teams': 0, 'names': 0, 'scoreboard': 0}
    for t, n, f in bot.since(since):
        if n == 'tab_list':
            got['header'].append(plain(f['header']))
        elif n == 'set_player_team':
            got['teams'] += 1
        elif n == 'player_info_update':
            got['names'] += sum(1 for e in f['entries'] if 'display' in e or 'order' in e)
        elif n in ('set_objective', 'set_display_objective', 'set_score', 'reset_score'):
            got['scoreboard'] += 1
    return got


def files_of(folder):
    return {name: open(os.path.join(folder, name), 'rb').read() for name in FILES
            if os.path.exists(os.path.join(folder, name))}


async def main():
    version, port, work = live.args()
    s = live.Server(f'l14-{version}', version, port, [live.PLUGIN], work)
    checks = live.Checks()
    bots = []
    try:
        await s.start()
        data = os.path.dirname(glob.glob(os.path.join(s.dir, '**', 'pumbotabasco', 'config.last-good'), recursive=True)[0])
        for name in ('tablist.toml', 'scoreboard.toml'):
            text = open(os.path.join(ASSETS, name)).read()
            for raw, fixed in FIXED.items():
                text = text.replace(raw, fixed)
            open(os.path.join(data, name), 'w').write(text)
        pos = s.mark()
        await s.cmd('pt reload')
        checks.add('the fixed texts reload', await s.found('Configuration reloaded', 5, pos))
        bots = list(await join(port, 'TbAlfa', 'TbBeta'))
        await asyncio.sleep(3)
        pos = s.mark()
        await s.cmd('pt export')
        line = await s.wait_for('Exported to ', 5, pos)
        print(f'  {line.strip()}')
        path = re.search(r'Exported to (export/pumbotabasco-[0-9-]+\.json)', line)
        document = json.load(open(os.path.join(data, path.group(1)))) if path else {}
        checks.add(f'pt export writes one document with every file and its schema ({path and path.group(1)})',
                   document.get('format') == 1 and document.get('plugin') == 'PumboTabasco'
                   and sorted(document.get('files', {})) == sorted(FILES)
                   and sorted(document.get('schema', {})) == sorted(FILES)
                   and document['schema']['tablist.toml']['properties']['header'].get('description'))
        old_header = document.get('files', {}).get('tablist.toml', {}).get('header', [])
        print(f'  header in the document: {old_header}')
        changed = json.loads(json.dumps(document))
        changed['files']['tablist.toml']['header'][0] = '&6&lImported'
        os.makedirs(os.path.join(data, 'import'), exist_ok=True)
        json.dump(changed, open(os.path.join(data, 'import', 'changed.json'), 'w'))
        before = files_of(data)
        mark, pos = now(), s.mark()
        await s.cmd('pt import changed.json')
        line = await s.wait_for('Imported ', 5, pos)
        print(f'  {line.strip()}')
        checks.add('pt import reads the files again', await s.found('Configuration reloaded', 5, pos))
        backup = re.search(r'are in (backup/[0-9-]+/)', line)
        kept = files_of(os.path.join(data, backup.group(1))) if backup else {}
        checks.add(f'a copy of every old file in {backup and backup.group(1)}', kept == before and len(kept) == 7)
        tablist = open(os.path.join(data, 'tablist.toml')).read()
        checks.add('tablist.toml holds the new header under the comment of its key',
                   '# Lines above the player list, one text per line.\nheader = [\n  "&6&lImported",' in tablist)
        unchanged = [n for n in FILES if n != 'tablist.toml' and files_of(data)[n] != before[n]]
        print(f'  files written anew with other bytes: {unchanged}')
        await asyncio.sleep(3)
        for b in bots:
            got = what_changed(b, mark)
            print(f'  {b.name} since the import: {got}')
            checks.add(f'{b.name} gets only the new header',
                       len(got['header']) == 1 and got['header'][0].startswith('Imported\n')
                       and got['teams'] == got['names'] == got['scoreboard'] == 0)
        # A document with an error changes nothing.
        broken = json.loads(json.dumps(changed))
        broken['files']['tablist.toml']['header'] = ['%x_y@lobby%']
        json.dump(broken, open(os.path.join(data, 'import', 'broken.json'), 'w'))
        before, folders = files_of(data), sorted(os.listdir(os.path.join(data, 'backup')))
        mark, pos = now(), s.mark()
        await s.cmd('pt import broken')
        refused = await s.found('Nothing was imported, the file has an error: tablist.toml: header[0]', 5, pos)
        await asyncio.sleep(2)
        checks.add('a document with an error is refused with its file and key, and changes no file',
                   refused and files_of(data) == before and sorted(os.listdir(os.path.join(data, 'backup'))) == folders
                   and all(what_changed(b, mark)['header'] == [] for b in bots))
        checks.add('no packet a vanilla client rejects', not any(b.violations for b in bots))
        checks.add('the bots stayed connected', not any(b.closed for b in bots))
        for b in bots:
            b.close()
    finally:
        checks.add('stop ends the server within 30 s', await s.stop())
    errors = s.errors()
    checks.add(f'no ERROR line in the log {errors}', not errors)
    checks.done()


asyncio.run(main())
