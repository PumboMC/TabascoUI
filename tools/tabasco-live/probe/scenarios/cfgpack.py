# Does Pumpkin's own resource pack setting deliver the Tabasco pack without any plugin call?
# Usage: python3 cfgpack.py <version> <port>
import asyncio, re, sys
from probe import *
from tests import build_pack, show


async def main():
    ver, port = sys.argv[1], int(sys.argv[2])
    path, sha1 = build_pack()
    url = f'http://127.0.0.1:{port + 1}/tabasco-test.zip'
    s = Server(f'cfgpack-{ver}', ver, port, [PLUGIN])
    f = os.path.join(s.dir, 'pumpkin.toml')
    t = open(f).read()
    t2 = re.sub(r'\[resource_pack\.java\]\nenabled = false\nurl = ""\nsha1 = ""\nprompt_message = ""\nforce = false',
                f'[resource_pack.java]\nenabled = true\nurl = "{url}"\nsha1 = "{sha1}"\nprompt_message = "Tabasco icons"\nforce = false', t)
    assert t2 != t
    open(f, 'w').write(t2)
    await s.start()
    try:
        for name, reply in (('TbTakes', (3, 4, 0)), ('TbSaysNo', (1,))):
            b = await join(port, name, pack_reply=reply)
            print(f'  {name}: {b.closed or "in game"}')
            show(b, 0, ('config:resource_pack_push', 'resource_pack_push', 'disconnect', '<closed>'))
        await asyncio.sleep(0.5)
        for l in s.lines_since(0, r'pack-status|pack|Pack|kick|ERROR|WARN'):
            print('   console:', l[:200])
    finally:
        await s.stop()
        for t in asyncio.all_tasks():
            if t is not asyncio.current_task():
                t.cancel()

asyncio.run(main())
