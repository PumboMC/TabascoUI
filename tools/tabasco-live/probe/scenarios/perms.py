# Native PumboPerms messages (hello, info, fill with joined keys) on a real PumboPerms 1.1.0
# built from the integration branch; with and without PumpkinPIE.
# Usage: python3 perms.py <version> <port> [pie]
import asyncio, os, sys
from probe import *

EXTRA = '\n[plugins.overrides.pumboperms]\nenabled = true\nallowed_permissions = ["fs.read.data", "fs.write.data"]\nblocked_permissions = []\n'


async def main():
    ver, port = sys.argv[1], int(sys.argv[2])
    with_pie = len(sys.argv) > 3
    s = Server(f'perms-{ver}' + ('-pie' if with_pie else ''), ver, port, [PLUGIN, PERMS] + ([PIE] if with_pie else []), extra=EXTRA)
    await s.start()
    try:
        bots = await join(port, *[f'TbRank{i:02d}' for i in range(10)])
        for c in ('pp creategroup admin', 'pp group admin setweight 100', 'pp group admin setdisplayname Admin',
                  'pp group admin meta setprefix 100 &c[Admin] ', 'pp creategroup vip', 'pp group vip setweight 10',
                  'pp group vip meta setprefix 10 &6[VIP] ', 'pp user TbRank00 parent set admin', 'pp user TbRank01 parent set vip',
                  'pp user TbRank00 meta set color red', 'pp user TbRank00 meta setsuffix 5  &7*'):
            await s.cmd(c)
        await asyncio.sleep(0.5)
        print('\n== PumboPerms lines in the console')
        for l in s.lines_since(0, r'PumboPerms|pumboperms|pp:|Unknown|error|ERROR')[:14]:
            print('   ', l[:200])
        print('\n== native messages')
        await s.cmd('tt perms hello')
        await s.cmd('tt perms info TbRank00')
        await s.cmd('tt perms fill TbRank00 %pumboperms_prefix%|%pumboperms_suffix%|%pumboperms_weight%|%pumboperms_rank%|%pumboperms_group%|%pumboperms_meta:color%|%pumboperms_meta:none%|%pumboperms_nope%')
        await s.cmd('tt perms fill TbRank01 %pumboperms_prefix%|%pumboperms_weight%')
        await s.cmd('tt perms fill TbRank05 %pumboperms_prefix%|%pumboperms_weight%|%pumboperms_group%')
        print('\n== cost')
        for _ in range(3):
            await s.cmd('tt perms bench 500', timeout=120)
        if with_pie:
            print('\n== the same keys through PumpkinPIE (one line per key)')
            await s.cmd('tt pie single TbRank00 %pumboperms_prefix%|%pumboperms_weight%')
            for _ in range(3):
                await s.cmd('tt pie batch 300 v %pumboperms_prefix%', timeout=120)
        print('\n== errors and warnings')
        for l in s.lines_since(0, r'ERROR|trap|WARN.*(pumboperms|PumboPerms|refused|answer)')[:10]:
            print('   ', l[:220])
    finally:
        await s.stop()
        for t in asyncio.all_tasks():
            if t is not asyncio.current_task():
                t.cancel()

asyncio.run(main())
