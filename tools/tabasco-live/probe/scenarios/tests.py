# The live tests T1-T8 with the measurement plugin. Usage: python3 tests.py <t1..t8> <0.2.1|0.2.2> <port> [reports]
import asyncio, hashlib, http.server, json, os, struct, sys, threading, time, zipfile, zlib
from probe import *

SB = ('set_objective', 'set_display_objective', 'set_score', 'reset_score', 'set_player_team', '<VANILLA CLIENT WOULD DISCONNECT>')
TAB = ('player_info_update', 'player_info_remove', 'tab_list')
ALL = SB + TAB + ('boss_event', 'system_chat', 'disguised_chat', 'player_chat', 'set_action_bar_text', 'respawn',
                  'resource_pack_push', 'resource_pack_pop', 'sound', 'sound_entity', 'disconnect', 'game_event',
                  'bundle_delimiter', 'start_configuration', '<closed>', '<VANILLA CLIENT WOULD DISCONNECT>')


def head(title):
    print(f'\n== {title}')


def alive(*bots):
    for b in bots:
        print(f'  {b.name}: {"CLOSED: " + b.closed if b.closed else "still connected"}; decode errors: {b.errors}; '
              f'packets a vanilla client disconnects on: {b.violations}')


async def step(s, cmd, bots, names=ALL, wait=0.5, skip=('game_event',)):
    t = now()
    await s.cmd(cmd)
    await asyncio.sleep(wait)
    for b in bots:
        rows = show(b, t, names, skip=skip)
        if not rows:
            print(f'    [{b.name}] nothing')
    return t


async def settle(s, seconds=14):
    """The first teleport into a world whose spawn chunks are still generating can hang Pumpkin."""
    left = seconds - (time.time() - s.started)
    if left > 0:
        await asyncio.sleep(left)


async def t1(s, port):
    a, b = await join(port, 'TbAlfa', 'TbBeta')
    await s.cmd('tt info')
    head('sidebar on the player scoreboard of TbAlfa (3 lines)')
    await step(s, 'tt sb TbAlfa make 3', (a, b), SB)
    head('update-team WITHOUT adding the member again: what the host remembers')
    await step(s, 'tt sb TbAlfa updbug 0 &cchanged0', (a, b), SB)
    head('the workaround: update-team, then add the member again')
    await step(s, 'tt sb TbAlfa upd 1 &achanged1', (a, b), SB)
    await step(s, 'tt team p TbAlfa members tb_l1', (a,), SB)
    head('title change')
    await step(s, 'tt sb TbAlfa title &bNew title', (a, b), SB)
    head('second add-objective with the same name (a vanilla client disconnects on a duplicate create)')
    await step(s, 'tt sb TbAlfa dup', (a, b), SB)
    head('number format fixed on one score')
    await step(s, 'tt sb TbAlfa fixed 2', (a, b), SB)
    head('world change of TbAlfa (overworld -> nether)')
    await settle(s)
    await step(s, 'tt tpw TbAlfa 1', (a, b), ALL, wait=1.5)
    await step(s, 'tt sb TbAlfa upd 0 &eafter world change', (a, b), SB)
    head('death and respawn of TbAlfa')
    await step(s, 'tt kill TbAlfa', (a, b), ALL, wait=2.5)
    await step(s, 'tt sb TbAlfa upd 0 &eafter respawn', (a, b), SB)
    await step(s, 'tt team p TbAlfa teams', (a,), SB)
    head('#4315: sidebar made inside the join handler')
    await s.cmd('tt sbjoin 1')
    t = now()
    c = await join(port, 'TbGamma')
    await asyncio.sleep(1)
    rows = show(c, t, SB)
    creates = [f for _, n, f in rows if n == 'set_objective' and f.get('mode') == 0]
    print(f'  set_objective create packets for the joining player: {len(creates)}')
    head('the same sidebar made 1 s after the join')
    await s.cmd('tt sbjoin 0')
    t = now()
    d = await join(port, 'TbDelta')
    await asyncio.sleep(1)
    await s.cmd('tt sb TbDelta make 3')
    await asyncio.sleep(0.5)
    rows = d.since(t, 'set_objective')
    print(f'  set_objective packets for TbDelta: {[(f.get("objective"), f.get("mode")) for _, _, f in rows]}')
    head('rejoin of a player who had a player scoreboard')
    d.close()
    await asyncio.sleep(1.5)
    t = now()
    d2 = await join(port, 'TbDelta')
    await asyncio.sleep(1)
    rows = show(d2, t, SB)
    print(f'  scoreboard packets after the rejoin: {len(rows)}')
    await step(s, 'tt team p TbDelta teams', (d2,), SB)
    alive(a, b, c, d2)



async def t1b(s, port):
    head('#4315 stress: 15 joins, each gets a sidebar inside the join handler')
    await s.cmd('tt sbjoin 1')
    bots = []
    for i in range(15):
        t = now()
        b = Bot(f'TbJoin{i:02d}', port)
        b.task = asyncio.ensure_future(b.run())
        bots.append((t, b))
        await asyncio.sleep(0.15)
    await asyncio.sleep(4)
    for t, b in bots:
        creates = [f for _, n, f in b.since(0, 'set_objective') if f.get('mode') == 0]
        print(f'  {b.name}: objective creates={len(creates)} teams={len(b.since(0, "set_player_team"))} closed={b.closed}')


async def t2(s, port):
    a, b = await join(port, 'TbAlfa', 'TbBeta')
    head('nametag team in the WORLD scoreboard (overworld)')
    await step(s, 'tt team w TbAlfa make tb_nA &c[A] ', (a, b), SB)
    await step(s, 'tt team w TbAlfa add tb_nA TbAlfa', (a, b), SB)
    head('update-team in the world scoreboard, member NOT added again; then a new player joins')
    await step(s, 'tt team w TbAlfa upd tb_nA &a[A2] ', (a, b), SB)
    await s.cmd('tt team w TbAlfa members tb_nA')
    t = now()
    c = await join(port, 'TbGamma')
    await asyncio.sleep(0.8)
    print('  what the joining TbGamma got for teams:')
    show(c, t, SB)
    head('member added again; another player joins')
    await step(s, 'tt team w TbAlfa add tb_nA TbAlfa', (a, c), SB)
    t = now()
    d = await join(port, 'TbDelta')
    await asyncio.sleep(0.8)
    show(d, t, SB)
    head('nametag team in the PLAYER scoreboard of TbBeta (per viewer)')
    await step(s, 'tt team p TbBeta make tb_vA &e[vA] ', (a, b, c), SB)
    await step(s, 'tt team p TbBeta add tb_vA TbAlfa', (a, b, c), SB)
    head('mixing: the world scoreboard removes TbAlfa from tb_nA; TbBeta last saw him join tb_vA')
    await step(s, 'tt team w TbAlfa rmm tb_nA TbAlfa', (a, b, c), SB)
    print('  a vanilla client that holds TbAlfa in tb_vA throws on "remove from tb_nA" (Scoreboard.removePlayerFromTeam) and disconnects')
    head('world change: TbAlfa goes to the nether; teams of the nether world scoreboard')
    await settle(s)
    await s.cmd('tt team w TbAlfa add tb_nA TbAlfa')
    await step(s, 'tt tpw TbGamma 1', (c,), SB + ('respawn',), wait=1.5)
    await step(s, 'tt team w TbGamma teams', (c,), SB)
    await step(s, 'tt team w TbGamma make tb_nG &d[G] ', (a, c), SB)
    await step(s, 'tt team w TbGamma add tb_nG TbGamma', (a, c), SB)
    await step(s, 'tt tpw TbAlfa 1', (a, c), SB + ('respawn',), wait=1.5)
    print('  (above: does TbAlfa get tb_nG of the nether when he arrives?)')
    await step(s, 'tt team w TbAlfa upd tb_nG &d[G2] ', (a, c), SB)
    head('cost of host calls, 2 players in the world of the first player')
    await s.cmd('tt bench 1000', timeout=120)
    alive(a, b, c, d)
    head('cost of host calls with 30 players online (all in the overworld but two)')
    more = []
    for i in range(26):
        x = Bot(f'TbLoad{i:02d}', port)
        x.task = asyncio.ensure_future(x.run())
        more.append(x)
        await asyncio.sleep(0.2)
    await asyncio.sleep(5)
    print('  in game:', sum(1 for x in more if x.in_game.is_set() and not x.closed), 'of', len(more))
    await s.cmd('tt tpw TbAlfa 0')
    await asyncio.sleep(1)
    await s.cmd('tt bench 1000', timeout=300)
    await s.cmd('tt bench 1000', timeout=300)
    alive(a, b)
    print('  closed load bots:', [(x.name, x.closed) for x in more if x.closed])


async def t3(s, port):
    a, b, c = await join(port, 'TbAlfa', 'TbBeta', 'TbGamma')
    head('set-tab-list-order without any team')
    await step(s, 'tt order TbAlfa 5', (a, b, c), TAB)
    await step(s, 'tt order TbBeta 9', (a, b, c), TAB)
    await step(s, 'tt order TbGamma -3', (a, b, c), TAB)
    head('teams exist (per viewer for TbGamma, world for all): order still arrives the same')
    await s.cmd('tt team p TbGamma make zz_team &7')
    await s.cmd('tt team p TbGamma add zz_team TbAlfa')
    await s.cmd('tt team w TbAlfa make aa_team &7')
    await s.cmd('tt team w TbAlfa add aa_team TbBeta')
    await step(s, 'tt order TbAlfa 6', (a, b, c), TAB)
    head('spectator mode of TbBeta')
    await step(s, 'tt gm TbBeta spectator', (a, b, c), TAB)
    await step(s, 'tt order TbBeta 10', (a, b, c), TAB)
    head('listed off and on')
    await step(s, 'tt listed TbAlfa 0', (b,), TAB)
    await step(s, 'tt listed TbAlfa 1', (b,), TAB)
    head('a new player joins: which order values does he get, and which order has his own entry')
    t = now()
    d = await join(port, 'TbDelta')
    await asyncio.sleep(0.8)
    show(d, t, TAB)
    print('  what TbAlfa got about the new player:')
    show(a, t, TAB)
    await step(s, 'tt order TbDelta 3', (a, d), TAB)
    alive(a, b, c, d)


async def t4(s, port):
    a, b, c = await join(port, 'TbAlfa', 'TbBeta', 'TbGamma')
    CH = ('system_chat', 'disguised_chat', 'player_chat', 'sound', 'sound_entity', 'delete_chat', 'disconnect', '<closed>')

    async def say(bot, text, wait=0.8):
        t = now()
        pos = len(s.text())
        bot.chat(text)
        await bot.w.drain()
        await asyncio.sleep(wait)
        print(f'  {bot.name} says: {text}')
        for l in s.lines_since(pos, r'TT |<chat>|chat|Chat|ERROR|WARN|trap|panic'):
            print('    console:', l[:400])
        for x in (a, b, c):
            if not show(x, t, CH):
                print(f'    [{x.name}] nothing')

    head('TbGamma goes to the nether (Pumpkin sends chat to the world of the sender only)')
    await settle(s)
    await s.cmd('tt tpw TbGamma 1')
    await asyncio.sleep(1.5)
    head('chat untouched (mode 0)')
    await say(a, 'hello plain')
    head('cancel only (mode 1)')
    await s.cmd('tt chat 1')
    await say(a, 'hello cancelled')
    head('cancel and own system line built with the component builder (mode 2)')
    await s.cmd('tt chat 2')
    await say(a, 'hello formatted')
    head('the same through to-json and from-json (mode 3)')
    await s.cmd('tt chat 3')
    await say(a, 'hello json')
    await s.cmd('tt json TbAlfa {"text":"A","hover_event":{"action":"show_text","value":{"text":"H"}},"click_event":{"action":"run_command","command":"/help"},"extra":[{"text":"B","color":"#ff8800","font":"tabasco:icons","shadow_color":0}]}')
    await asyncio.sleep(0.4)
    show(a, now() - 1.0, ('system_chat',))
    await s.cmd('tt json TbAlfa {"text":"A","hoverEvent":{"action":"show_text","contents":"H"},"clickEvent":{"action":"run_command","value":"/help"}}')
    await asyncio.sleep(0.4)
    show(a, now() - 1.0, ('system_chat',))
    head('chat-mode of the receiver: TbBeta switches to commands-only, then hidden, then back')
    await s.cmd('tt chat 2')
    b.set_chat_mode(1)
    await b.w.drain()
    await asyncio.sleep(0.5)
    await s.cmd('tt info')
    await say(a, 'beta must not see this (commands only)')
    b.set_chat_mode(2)
    await b.w.drain()
    await asyncio.sleep(0.5)
    await say(a, 'beta must not see this (hidden)')
    b.set_chat_mode(0)
    await b.w.drain()
    await asyncio.sleep(0.5)
    head('the sender chats many times: any kick or index trouble')
    for i in range(6):
        a.chat(f'msg {i}')
        await a.w.drain()
        await asyncio.sleep(0.25)
    await asyncio.sleep(1)
    print('  packets at TbBeta for the six lines:', [(n, plain(f.get('content'))) for _, n, f in b.since(now() - 3, *CH)])
    head('back to untouched chat after cancelled lines (index and signature chain)')
    await s.cmd('tt chat 0')
    await say(a, 'plain again')
    await say(b, 'beta plain')
    alive(a, b, c)
    await s.cmd('tt json TbAlfa {"text":"s","shadow_color":[0.1,0.2,0.3,0.4]}')
    await s.cmd('tt json TbAlfa {"text":"s","shadow_color":-16711423}')
    await asyncio.sleep(0.4)
    show(a, now() - 1.5, ('system_chat',))
    head('sound without the sound enum: a level event for one player, a named sound for the world')
    await step(s, 'tt lev TbBeta 1000', (a, b), CH + ('level_event',))
    await step(s, 'tt wsound TbBeta minecraft:block.note_block.pling', (a, b, c), CH, skip=())
    head('LAST, because it can kill the plugin: mention with a sound for the mentioned player (#4154)')
    await s.cmd('tt chat 2')
    await say(a, 'hi @TbBeta how are you')
    try:
        await s.cmd('tt info', timeout=6)
        print('  the plugin is alive after play-sound')
        await step(s, 'tt sound TbAlfa', (a,), CH)
        await s.cmd('tt info', timeout=6)
    except TimeoutError:
        print('  THE PLUGIN IS DEAD after play-sound: its command no longer answers')
        for l in s.lines_since(0, r'Unknown sound|store driver stopped|handler failed'):
            print('    console:', l[:260])


def png_rgba(w, h, px):
    def chunk(tag, data):
        c = struct.pack('>I', len(data)) + tag + data
        return c + struct.pack('>I', zlib.crc32(tag + data) & 0xFFFFFFFF)
    raw = b''.join(b'\x00' + b''.join(bytes(px(x, y)) for x in range(w)) for y in range(h))
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b'')


def build_pack():
    d = os.path.join(ROOT, 'pack')
    os.makedirs(d, exist_ok=True)

    def px(x, y):
        gx = x % 8
        if x < 8:   # glyph U+E000: red square with a white frame, 7 px wide
            return (0, 0, 0, 0) if gx == 7 else ((255, 255, 255, 255) if gx in (0, 6) or y in (0, 7) else (220, 40, 40, 255))
        return (60, 200, 80, 255) if (gx - 3) ** 2 + (y - 3.5) ** 2 <= 10 else (0, 0, 0, 0)  # U+E001: green disc
    files = {
        'pack.mcmeta': json.dumps({'pack': {'description': 'Tabasco test icons', 'min_format': 88, 'max_format': [97, 1]}}, indent=1).encode(),
        'assets/tabasco/font/icons.json': json.dumps({'providers': [{'type': 'bitmap', 'file': 'tabasco:font/icons.png', 'ascent': 7, 'height': 8, 'chars': ['']}]}).encode(),
        'assets/tabasco/textures/font/icons.png': png_rgba(16, 8, px),
    }
    path = os.path.join(d, 'tabasco-test.zip')
    with zipfile.ZipFile(path, 'w', zipfile.ZIP_DEFLATED) as z:
        for name, data in files.items():
            z.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), data)
    return path, hashlib.sha1(open(path, 'rb').read()).hexdigest()


async def t5(s, port):
    path, sha1 = build_pack()
    web = port + 10

    class H(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *a, **k):
            super().__init__(*a, directory=os.path.dirname(path), **k)

        def log_message(self, fmt, *args):
            print('    http:', fmt % args)
    httpd = http.server.ThreadingHTTPServer(('127.0.0.1', web), H)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    url = f'http://127.0.0.1:{web}/tabasco-test.zip'
    print(f'  pack {path} sha1 {sha1} at {url}')
    import urllib.request
    got = urllib.request.urlopen(url).read()
    print(f'  download check: {len(got)} bytes, sha1 matches: {hashlib.sha1(got).hexdigest() == sha1}')
    PK = ('resource_pack_push', 'resource_pack_pop', 'disconnect', '<closed>')
    a = await join(port, 'TbAlfa', pack_reply=(3, 4, 0))
    head('pack offered, the player accepts, downloads and loads it')
    pos = len(s.text())
    await step(s, f'tt pack TbAlfa {url} {sha1} 0', (a,), PK, wait=1.0)
    for l in s.lines_since(pos, r'pack-status'):
        print('    console:', l[-150:])
    head('the same pack and UUID pushed again')
    pos = len(s.text())
    await step(s, f'tt pack TbAlfa {url} {sha1} 0', (a,), PK, wait=1.0)
    for l in s.lines_since(pos, r'pack-status'):
        print('    console:', l[-150:])
    head('a player who declines an optional pack')
    b = await join(port, 'TbBeta', pack_reply=(1,))
    pos = len(s.text())
    await step(s, f'tt pack TbBeta {url} {sha1} 0', (b,), PK, wait=1.5)
    for l in s.lines_since(pos, r'pack-status|TbBeta|kick|Kick'):
        print('    console:', l[-150:])
    head('a player who declines a FORCED pack')
    c = await join(port, 'TbGamma', pack_reply=(1,))
    pos = len(s.text())
    await step(s, f'tt pack TbGamma {url} {sha1} 1', (c,), PK, wait=2.0)
    for l in s.lines_since(pos, r'pack-status|TbGamma|kick|Kick'):
        print('    console:', l[-150:])
    head('a player whose download fails')
    d = await join(port, 'TbDelta', pack_reply=(3, 2))
    pos = len(s.text())
    await step(s, f'tt pack TbDelta {url} {sha1} 0', (d,), PK, wait=1.5)
    for l in s.lines_since(pos, r'pack-status|TbDelta|kick|Kick'):
        print('    console:', l[-150:])
    head('pack removed')
    await step(s, 'tt packrm TbAlfa', (a,), PK)
    head('the glyph U+E000 with font tabasco:icons in every place')
    await step(s, 'tt glyph TbAlfa', (a,), ('player_info_update', 'tab_list', 'set_action_bar_text', 'system_chat', 'set_player_team', 'boss_event'))
    alive(a, b, c, d)
    httpd.shutdown()


async def t6(s, port):
    bots = await join(port, *[f'TbPie{i:02d}' for i in range(10)])
    head('PumpkinPIE answers')
    await s.cmd('tt pie ping')
    await s.cmd('tt pie single TbPie00 name=%player_name% ping=%player_ping% online=%server_online% unknown=%nope_x% perm=%player_has_permission:tabtest:use%')
    head('batch with a viewer per line, three built-in placeholders per line')
    for n in (10, 100, 300, 1000, 8192):
        for _ in range(3):
            await s.cmd(f'tt pie batch {n} v %player_name% %player_ping% %server_online%', timeout=120)
    head('one placeholder per line (three times the lines)')
    for n in (300, 900, 3000):
        for _ in range(2):
            await s.cmd(f'tt pie batch {n} v %player_name%', timeout=120)
    head('lines without a viewer')
    await s.cmd('tt pie batch 100 n online=%server_online% name=%player_name%')
    await s.cmd('tt pie batch 1000 n online=%server_online%')
    head('over the limits')
    await s.cmd('tt pie batch 8193 v %server_online%', timeout=120)
    await s.cmd('tt pie batch 3 v ' + 'x' * 33000 + ' %server_online%', quiet=True)
    print('   ', s.text()[s.pos:].strip()[-330:])
    head('own expansion: PumpkinPIE calls back into the plugin that is waiting for the batch')
    await s.cmd('tt pie reg')
    await s.cmd('tt pie single TbPie00 x=%tabtest_x% y=%tabtest_nope%')
    for n in (100, 300, 1000):
        for _ in range(2):
            await s.cmd(f'tt pie batch {n} v %tabtest_x% %player_name%', timeout=120)
    await s.cmd('tt pie batch 2 v ' + ' '.join(f'%tabtest_x:a{i}%' for i in range(20)))
    alive(*bots[:2])


async def t7(s, port):
    a, b, c = await join(port, 'TbAlfa', 'TbBeta', 'TbGamma')
    W = ALL
    await settle(s)
    await s.cmd('tt tpw TbGamma 1')
    await asyncio.sleep(1.5)
    head('state of TbAlfa before the world change: name, order, ping, header, world team, own team, sidebar, boss bar')
    for cmd in ('tt name TbAlfa &c[Admin] &fTbAlfa', 'tt name TbGamma &9[G] &fTbGamma', 'tt order TbAlfa 5', 'tt lat TbAlfa 77', 'tt hf TbAlfa &6Header|&7Footer',
                'tt team w TbAlfa make tb_wA &c[A] ', 'tt team w TbAlfa add tb_wA TbAlfa',
                'tt team p TbAlfa make tb_pB &e[B] ', 'tt team p TbAlfa add tb_pB TbBeta',
                'tt sb TbAlfa make 2', 'tt bar new one &dBoss bar', 'tt bar add one TbAlfa'):
        await s.cmd(cmd, quiet=True)
    await asyncio.sleep(0.5)
    head('TbAlfa: overworld -> nether (TbGamma is there, TbBeta stays)')
    t = await step(s, 'tt tpw TbAlfa 1', (a, b, c), W, wait=2.0, skip=('game_event', 'sound', 'system_chat'))
    head('do changes still reach him: boss bar, sidebar, header, own team')
    await step(s, 'tt bar title one &dBoss bar 2', (a,), W)
    await step(s, 'tt sb TbAlfa upd 0 &eline after', (a,), W)
    await step(s, 'tt bar players one', (a,), W)
    head('names sent again by the plugin (the workaround)')
    await s.cmd('tt resend 1')
    await step(s, 'tt tpw TbAlfa 0', (a, b, c), W, wait=2.0, skip=('game_event', 'sound', 'system_chat'))
    await s.cmd('tt resend 0')
    head('death and respawn of TbAlfa in the overworld, no resend')
    await step(s, 'tt kill TbAlfa', (a, b, c), W, wait=3.0, skip=('game_event', 'sound', 'system_chat'))
    head('TbAlfa to the nether, dies there, respawns in the overworld (respawn into another world), with resend')
    await s.cmd('tt tpw TbAlfa 1')
    await asyncio.sleep(5)
    await s.cmd('tt resend 1')
    t = await step(s, 'tt kill TbAlfa', (a, b, c), W, wait=3.5, skip=('game_event', 'sound', 'system_chat'))
    if not a.since(t, 'respawn'):
        print('  no respawn after the first kill (still protected after the teleport), killing again')
        await step(s, 'tt kill TbAlfa', (a, b, c), W, wait=3.5, skip=('game_event', 'sound', 'system_chat'))
    await s.cmd('tt info')
    head('boss bar after the trips; remove-all and add again; a player who left and came back')
    await step(s, 'tt bar removeall one', (a,), W)
    await step(s, 'tt bar add one TbAlfa', (a,), W)
    await step(s, 'tt bar players one', (a,), W)
    await s.cmd('tt bar new two &bSecond bar')
    await step(s, 'tt bar add two TbBeta', (b,), W)
    b.close()
    await asyncio.sleep(1.5)
    b2 = await join(port, 'TbBeta')
    await asyncio.sleep(0.8)
    await step(s, 'tt bar add two TbBeta', (b2,), W)
    await step(s, 'tt bar players two', (b2,), W)
    head('boss bar after a rejoin: remove-player, then add-player')
    await step(s, 'tt bar rem two TbBeta', (b2,), W)
    await step(s, 'tt bar add two TbBeta', (b2,), W)
    await step(s, 'tt bar drop two', (b2,), W)
    head('ghost entries: TbAlfa is in the nether when TbBeta (overworld) leaves the server')
    await s.cmd('tt resend 0')
    await s.cmd('tt tpw TbAlfa 1')
    await asyncio.sleep(1.5)
    t = now()
    buid = b2.uuid
    b2.close()
    await asyncio.sleep(2)
    rows = show(a, t, TAB)
    print(f'  TbAlfa got a remove for TbBeta ({buid}): {any(buid in f.get("uuids", []) for _, n, f in rows if n == "player_info_remove")}')
    await step(s, f'tt pir TbAlfa {buid}', (a,), TAB)
    alive(a, c)


async def t8(s, port):
    a, b = await join(port, 'TbAlfa', 'TbBeta')
    head('scheduler: a task with period 1 tick, 100 runs')
    await s.cmd('tt tick 100 0')
    print('   ', (await s.wait_for('TT tick done', 15))[-330:])
    head('the same with one slow run (120 ms inside the third run)')
    await s.cmd('tt tick 60 120')
    print('   ', (await s.wait_for('TT tick done', 15))[-330:])
    head('boss bar per viewer: the handle is dropped after the player left; a new bar after he is back')
    await s.cmd('tt bar new three &aPer viewer')
    await step(s, 'tt bar add three TbBeta', (b,), ('boss_event',))
    b.close()
    await asyncio.sleep(1.5)
    pos = len(s.text())
    await s.cmd('tt bar drop three')
    print('  console after the drop:', s.lines_since(pos, r'ERROR|WARN|trap'))
    b2 = await join(port, 'TbBeta')
    await s.cmd('tt bar new four &aPer viewer again')
    await step(s, 'tt bar add four TbBeta', (b2,), ('boss_event', '<VANILLA CLIENT WOULD DISCONNECT>'))
    await step(s, 'tt bar health four 0.75', (b2,), ('boss_event', '<VANILLA CLIENT WOULD DISCONNECT>'))
    head('the hazard the per-viewer bar avoids: a shared bar updated after the player came back')
    await s.cmd('tt bar new five &cShared')
    await step(s, 'tt bar add five TbBeta', (b2,), ('boss_event',))
    b2.close()
    await asyncio.sleep(1.5)
    b3 = await join(port, 'TbBeta')
    await step(s, 'tt bar title five &cShared, new title', (b3,), ('boss_event', '<VANILLA CLIENT WOULD DISCONNECT>'))
    alive(a, b3)


TESTS = {'t8': (t8, [PLUGIN]), 't1': (t1, [PLUGIN]), 't1b': (t1b, [PLUGIN]), 't2': (t2, [PLUGIN, PIE]), 't3': (t3, [PLUGIN]), 't4': (t4, [PLUGIN]),
         't5': (t5, [PLUGIN]), 't6': (t6, [PLUGIN, PIE]), 't7': (t7, [PLUGIN])}



async def main():
    which, ver, port = sys.argv[1], sys.argv[2], int(sys.argv[3])
    fn, plugins = TESTS[which]
    if ver == '0.2.0':  # its own build of the probe; no PumpkinPIE file for this API here
        plugins = [PLUGIN.replace('/target/', '/target-020/')]
    kw = {'chat_reports': True} if len(sys.argv) > 4 and sys.argv[4] == 'reports' else {}
    s = Server(f'{which}-{ver}' + ('-reports' if kw else ''), ver, port, plugins, **kw)
    await s.start()
    try:
        await fn(s, port)
        problems = s.lines_since(0, r'ERROR|panic|trap|WARN.*(plugin|Plugin|scoreboard|Scoreboard|team|objective)')
        print('\n== server log: errors and warnings')
        for l in problems[:40]:
            print('  ', l[:300])
    finally:
        await s.stop()
        for t in asyncio.all_tasks():
            if t is not asyncio.current_task():
                t.cancel()


if __name__ == '__main__':
    asyncio.run(main())
