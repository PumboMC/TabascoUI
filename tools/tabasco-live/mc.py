# A recording Minecraft 26.4 (protocol 778) client for the TabascoUI live
# checks. Offline mode only. The bot keeps every decoded packet of interest in
# `bot.log` as (seconds since the start, name, fields), counts the rest by name
# and keeps a model of what a vanilla client holds, flagging the packets it
# would disconnect on. The server runner is in live.py.
import asyncio, os, struct, time, uuid, zlib

HERE = os.path.dirname(os.path.abspath(__file__))
# Packet ids of protocol 778: (phase, direction, id, name) per line.
TABLE = os.path.join(HERE, 'packets-778.txt')
T0 = time.time()

IDS, NAMES = {}, {}
for line in open(TABLE):
    phase, way, num, name = line.split()
    IDS[(phase, way, name)] = int(num)
    NAMES[(phase, way, int(num))] = name


def now():
    return round(time.time() - T0, 3)


def vi(n):
    n &= 0xFFFFFFFF
    out = b''
    while True:
        b = n & 0x7F
        n >>= 7
        out += bytes([b | (0x80 if n else 0)])
        if not n:
            return out


def st(s):
    b = s.encode()
    return vi(len(b)) + b


class R:
    """Cursor over one packet body."""

    def __init__(self, b):
        self.b, self.i = b, 0

    def take(self, n):
        if self.i + n > len(self.b):
            raise ValueError(f'read past the end ({self.i}+{n} > {len(self.b)})')
        v = self.b[self.i:self.i + n]
        self.i += n
        return v

    def u8(self):
        return self.take(1)[0]

    def bool(self):
        return self.u8() != 0

    def vi(self):
        n = s = 0
        while True:
            x = self.u8()
            n |= (x & 0x7F) << s
            s += 7
            if x < 0x80:
                return n - (1 << 32) if n & 0x80000000 else n

    def str(self):
        return self.take(self.vi()).decode('utf-8', 'replace')

    def fmt(self, f):
        return struct.unpack('>' + f, self.take(struct.calcsize('>' + f)))

    def uuid(self):
        return self.take(16).hex()

    def left(self):
        return len(self.b) - self.i

    # Network NBT: a nameless root tag.
    def nbt(self):
        t = self.u8()
        return None if t == 0 else self._payload(t)

    def _payload(self, t):
        if t == 1: return self.fmt('b')[0]
        if t == 2: return self.fmt('h')[0]
        if t == 3: return self.fmt('i')[0]
        if t == 4: return self.fmt('q')[0]
        if t == 5: return self.fmt('f')[0]
        if t == 6: return self.fmt('d')[0]
        if t == 7: return list(self.take(self.fmt('i')[0]))
        if t == 8: return self.take(self.fmt('H')[0]).decode('utf-8', 'replace')
        if t == 9:
            et, n = self.u8(), self.fmt('i')[0]
            return [self._payload(et) for _ in range(n)]
        if t == 10:
            out = {}
            while True:
                et = self.u8()
                if et == 0:
                    return out
                name = self.take(self.fmt('H')[0]).decode('utf-8', 'replace')
                out[name] = self._payload(et)
        if t == 11: return [self.fmt('i')[0] for _ in range(self.fmt('i')[0])]
        if t == 12: return [self.fmt('q')[0] for _ in range(self.fmt('i')[0])]
        raise ValueError(f'bad NBT tag {t}')


def plain(c):
    """Visible text of a decoded text component."""
    if c is None: return ''
    if isinstance(c, str): return c
    if isinstance(c, list): return ''.join(plain(x) for x in c)
    if isinstance(c, dict):
        # A text in a list next to compounds comes wrapped: {"": "text"}.
        text = c.get('text', c.get('translate', c.get('', '')))
        return str(text) + ''.join(plain(x) for x in c.get('extra', []))
    return str(c)


def texts(c, style=None):
    """(text, style inherited from the parents) of every node of a component."""
    style = dict(style or {})
    if isinstance(c, str):
        yield c, style
        return
    if isinstance(c, list):
        for x in c:
            yield from texts(x, style)
        return
    if not isinstance(c, dict):
        return
    for key in ('color', 'font', 'click_event', 'hover_event', 'bold'):
        if key in c:
            style[key] = c[key]
    yield str(c.get('text', c.get('', ''))), style
    for x in c.get('extra', []):
        yield from texts(x, style)


def number_format(r):
    if not r.bool(): return None
    k = r.vi()
    if k == 0: return 'blank'
    if k == 1: return ('styled', r.nbt())
    if k == 2: return ('fixed', r.nbt())
    raise ValueError(f'number format {k}')


def d_player_info_update(r):
    acts = r.u8()
    out = {'actions': acts, 'entries': []}
    for _ in range(r.vi()):
        e = {'uuid': r.uuid()}
        if acts & 0x01:
            e['name'] = r.str()
            for _ in range(r.vi()):
                r.str(); r.str()
                if r.bool(): r.str()
        if acts & 0x02:
            if r.bool():
                r.uuid(); r.fmt('q'); r.take(r.vi()); r.take(r.vi())
                e['chat_session'] = True
        if acts & 0x04: e['gamemode'] = r.vi()
        if acts & 0x08: e['listed'] = r.bool()
        if acts & 0x10: e['latency'] = r.vi()
        if acts & 0x20: e['display'] = r.nbt() if r.bool() else None
        if acts & 0x40: e['order'] = r.vi()
        if acts & 0x80: e['hat'] = r.bool()
        out['entries'].append(e)
    return out


def d_team(r):
    out = {'team': r.str(), 'method': r.fmt('b')[0]}
    if out['method'] in (0, 2):
        out['display'], out['prefix'], out['suffix'] = r.nbt(), r.nbt(), r.nbt()
        out['nametag'], out['collision'] = r.vi(), r.vi()
        out['color'] = r.vi() if r.bool() else None
        out['options'] = r.u8()
    if out['method'] in (0, 3, 4):
        out['entities'] = [r.str() for _ in range(r.vi())]
    return out


def d_objective(r):
    out = {'objective': r.str(), 'mode': r.fmt('b')[0]}
    if out['mode'] in (0, 2):
        out['display'], out['type'], out['format'] = r.nbt(), r.vi(), number_format(r)
    return out


def d_score(r):
    return {'owner': r.str(), 'objective': r.str(), 'value': r.vi(),
            'display': r.nbt() if r.bool() else None, 'format': number_format(r)}


def d_boss(r):
    out = {'uuid': r.uuid(), 'op': r.vi()}
    op = out['op']
    if op == 0:
        out['title'], out['health'], out['color'], out['division'], out['flags'] = r.nbt(), r.fmt('f')[0], r.vi(), r.vi(), r.u8()
    elif op == 2: out['health'] = r.fmt('f')[0]
    elif op == 3: out['title'] = r.nbt()
    elif op == 4: out['color'], out['division'] = r.vi(), r.vi()
    elif op == 5: out['flags'] = r.u8()
    return out


def d_sound(r, entity):
    k = r.vi()
    out = {'sound': k - 1} if k else {'sound': r.str(), 'range': r.fmt('f')[0] if r.bool() else None}
    out['category'] = r.vi()
    if entity: out['entity'] = r.vi()
    else: out['pos'] = r.fmt('iii')
    out['volume'], out['pitch'] = r.fmt('ff')
    r.fmt('q')
    return out


def d_respawn(r):
    out = {'dim_type': r.vi(), 'dim': r.str()}
    r.fmt('q')
    out['gamemode'], out['prev'] = r.u8(), r.fmt('b')[0]
    r.bool(); r.bool()
    if r.bool(): r.str(); r.fmt('q')
    r.vi(); r.vi()
    out['data_kept'] = r.u8()
    return out


def d_login(r):
    out = {'entity_id': r.fmt('i')[0], 'hardcore': r.bool(), 'dims': [r.str() for _ in range(r.vi())]}
    out['max_players'], out['view'], out['sim'] = r.vi(), r.vi(), r.vi()
    r.bool(); r.bool(); r.bool()
    out['dim_type'], out['dim'] = r.vi(), r.str()
    # 26.4 sends neither the hashed seed nor the debug flag here.
    r.u8(); r.fmt('b'); r.bool()
    if r.bool(): r.str(); r.fmt('q')
    r.vi(); r.vi()
    out['online_mode'], out['enforces_secure_chat'] = r.bool(), r.bool()
    return out


def d_player_chat(r):
    out = {'global_index': r.vi(), 'sender': r.uuid(), 'index': r.vi(), 'signed': r.bool()}
    if out['signed']: r.take(256)
    out['message'] = r.str()
    r.fmt('qq')
    for _ in range(r.vi()):
        if r.vi() == 0: r.take(256)
    out['unsigned'] = r.nbt() if r.bool() else None
    f = r.vi()
    out['filter'] = f
    if f == 2: out['filter_mask'] = r.take(r.vi()).hex()
    out['chat_type'] = r.vi()
    out['sender_name'] = r.nbt()
    out['target'] = r.nbt() if r.bool() else None
    return out


def d_disguised(r):
    out = {'message': r.nbt(), 'chat_type': r.vi(), 'sender_name': r.nbt()}
    out['target'] = r.nbt() if r.bool() else None
    return out


def d_command_suggestions(r):
    out = {'id': r.vi(), 'start': r.vi(), 'length': r.vi(), 'matches': []}
    for _ in range(r.vi()):
        m = {'match': r.str()}
        if r.bool():
            m['tooltip'] = r.nbt()
        out['matches'].append(m)
    return out


DECODE = {
    'player_info_update': d_player_info_update,
    'player_info_remove': lambda r: {'uuids': [r.uuid() for _ in range(r.vi())]},
    'set_player_team': d_team,
    'set_objective': d_objective,
    'set_display_objective': lambda r: {'slot': r.vi(), 'objective': r.str()},
    'set_score': d_score,
    'reset_score': lambda r: {'owner': r.str(), 'objective': r.str() if r.bool() else None},
    'boss_event': d_boss,
    'system_chat': lambda r: {'content': r.nbt(), 'overlay': r.bool()},
    'disguised_chat': d_disguised,
    'command_suggestions': d_command_suggestions,
    'player_chat': d_player_chat,
    'set_action_bar_text': lambda r: {'text': r.nbt()},
    'set_title_text': lambda r: {'text': r.nbt()},
    'set_subtitle_text': lambda r: {'text': r.nbt()},
    'tab_list': lambda r: {'header': r.nbt(), 'footer': r.nbt()},
    'resource_pack_push': lambda r: {'id': r.uuid(), 'url': r.str(), 'hash': r.str(), 'forced': r.bool(),
                                     'prompt': r.nbt() if r.bool() else None},
    'resource_pack_pop': lambda r: {'id': r.uuid() if r.bool() else None},
    'custom_chat_completions': lambda r: {'action': r.vi(), 'entries': [r.str() for _ in range(r.vi())]},
    'sound': lambda r: d_sound(r, False),
    'sound_entity': lambda r: d_sound(r, True),
    'respawn': d_respawn,
    'login': d_login,
    'disconnect': lambda r: {'reason': r.nbt()},
    'game_event': lambda r: {'event': r.u8(), 'value': r.fmt('f')[0]},
    'set_health': lambda r: {'health': r.fmt('f')[0], 'food': r.vi(), 'saturation': r.fmt('f')[0]},
    'level_event': lambda r: {'event': r.fmt('i')[0], 'pos': r.fmt('q')[0], 'data': r.fmt('i')[0], 'global': r.bool()},
    'bundle_delimiter': lambda r: {},
    'start_configuration': lambda r: {},
    'delete_chat': lambda r: {},
    'player_combat_kill': lambda r: (r.take(r.left()), {})[1],
}


class Bot:
    def __init__(self, name, port, chat_mode=0, locale='en_us', auto_respawn=True, pack_reply=(3, 0)):
        self.name, self.port, self.chat_mode, self.locale = name, port, chat_mode, locale
        self.auto_respawn, self.pack_reply = auto_respawn, pack_reply
        self.log, self.counts, self.errors = [], {}, []
        self.state, self.comp, self.closed = 'login', -1, None
        self.in_game = asyncio.Event()
        self.uuid = None
        self.chat_count = 0
        self.txn = 0
        # What a vanilla client would hold, to flag packets it disconnects on
        # (Scoreboard.addObjective, Scoreboard.removePlayerFromTeam, BossHealthOverlay.update).
        self.teams, self.team_of, self.objectives, self.bars, self.violations = {}, {}, set(), set(), []

    def model(self, name, f):
        bad = None
        if name == 'set_player_team' and 'method' in f:
            team, m = f['team'], f['method']
            if m == 0:
                self.teams[team] = set()
            elif team not in self.teams:
                return  # the client logs a warning and ignores it
            if m == 1:
                for e in self.teams.pop(team):
                    self.team_of.pop(e, None)
            for e in f.get('entities', []) if m in (0, 3) else []:
                old = self.team_of.get(e)
                if old in self.teams:
                    self.teams[old].discard(e)
                self.team_of[e] = team
                self.teams[team].add(e)
            for e in f.get('entities', []) if m == 4 else []:
                if self.team_of.get(e) != team:
                    bad = f'remove {e!r} from team {team!r}, but the client holds it in {self.team_of.get(e)!r}'
                else:
                    self.teams[team].discard(e)
                    del self.team_of[e]
        elif name == 'set_objective' and 'mode' in f:
            if f['mode'] == 0:
                if f['objective'] in self.objectives:
                    bad = f'objective {f["objective"]!r} created twice'
                self.objectives.add(f['objective'])
            elif f['mode'] == 1:
                self.objectives.discard(f['objective'])
        elif name == 'boss_event' and 'op' in f:
            if f['op'] == 0: self.bars.add(f['uuid'])
            elif f['op'] == 1: self.bars.discard(f['uuid'])
            elif f['uuid'] not in self.bars:
                bad = f'boss bar {f["uuid"]} updated (op {f["op"]}) but the client does not know it'
        if bad:
            self.violations.append((now(), name, bad))
            self.log.append((now(), '<VANILLA CLIENT WOULD DISCONNECT>', bad))

    def send(self, name, data=b''):
        phase = {'config': 'configuration'}.get(self.state, self.state)
        body = vi(IDS[(phase, 'serverbound', name)]) + data
        if self.comp >= 0:
            body = vi(0) + body
        self.w.write(vi(len(body)) + body)

    def settings(self):
        return (st(self.locale) + struct.pack('>b', 2) + vi(self.chat_mode) + b'\x01' + b'\x7f' + vi(1) + b'\x00' + b'\x01' + vi(0))

    def set_chat_mode(self, mode):
        self.chat_mode = mode
        self.send('client_information', self.settings())

    def chat(self, message):
        self.chat_count += 1
        self.send('chat', st(message) + struct.pack('>qq', int(time.time() * 1000), 0) + b'\x00' + vi(0) + b'\x00\x00\x00' + b'\x00')

    def command(self, text):
        self.send('chat_command', st(text))

    async def suggest(self, text, timeout=5):
        """Asks the server for the completions of `text`, as a client does while
        typing; the list of matches, or None when none comes in time."""
        self.txn += 1
        txn = self.txn
        self.send('command_suggestion', vi(txn) + st(text))
        end = time.time() + timeout
        while time.time() < end:
            for _, n, f in reversed(self.log):
                if n == 'command_suggestions' and f.get('id') == txn:
                    return [m['match'] for m in f['matches']]
            await asyncio.sleep(0.05)
        return None

    def respawn(self):
        self.send('client_command', vi(0))

    async def run(self):
        try:
            await self._run()
        except (ConnectionError, asyncio.IncompleteReadError, EOFError) as e:
            self.closed = f'connection closed in {self.state}: {type(e).__name__} {e}'
        except Exception as e:  # a decode bug in this client must be visible
            self.closed = f'client error in {self.state}: {type(e).__name__}: {e}'
        self.log.append((now(), '<closed>', self.closed))
        self.in_game.set()

    async def _packet(self):
        n = s = 0
        while True:
            x = (await self.r.readexactly(1))[0]
            n |= (x & 0x7F) << s
            s += 7
            if x < 0x80:
                break
        data = await self.r.readexactly(n)
        if self.comp >= 0:
            r = R(data)
            dl = r.vi()
            data = zlib.decompress(data[r.i:]) if dl else data[r.i:]
        r = R(data)
        return r.vi(), r

    async def _run(self):
        self.r, self.w = await asyncio.open_connection('127.0.0.1', self.port)
        body = vi(0) + vi(778) + st('127.0.0.1') + struct.pack('>H', self.port) + vi(2)
        self.w.write(vi(len(body)) + body)
        self.send('hello', st(self.name) + uuid.uuid4().bytes)
        loaded = False
        while True:
            pid, r = await self._packet()
            if self.state == 'login':
                name = NAMES.get(('login', 'clientbound', pid))
                if name == 'setup_compression':
                    self.comp = r.vi()
                elif name == 'login_finished':
                    self.uuid = r.uuid()
                    self.send('login_acknowledged')
                    self.state = 'config'
                    self.send('client_information', self.settings())
                elif name == 'login_disconnect':
                    self.closed = 'refused at login: ' + r.str()
                    self.log.append((now(), 'login_disconnect', self.closed))
                    return
            elif self.state == 'config':
                name = NAMES.get(('configuration', 'clientbound', pid))
                if name == 'select_known_packs': self.send('select_known_packs', vi(0))
                elif name == 'keep_alive': self.send('keep_alive', r.take(8))
                elif name == 'ping': self.send('pong', r.take(4))
                elif name == 'resource_pack_push':
                    f = DECODE['resource_pack_push'](r)
                    self.log.append((now(), 'config:resource_pack_push', f))
                    for code in self.pack_reply or ():
                        self.send('resource_pack', bytes.fromhex(f['id']) + vi(code))
                elif name == 'finish_configuration':
                    self.send('finish_configuration')
                    self.state = 'play'
                elif name == 'disconnect':
                    self.closed = f'disconnected in configuration: {r.nbt()}'
                    self.log.append((now(), 'config:disconnect', self.closed))
                    return
            else:
                name = NAMES.get(('play', 'clientbound', pid), f'unknown_{pid}')
                self.counts[name] = self.counts.get(name, 0) + 1
                if name == 'keep_alive': self.send('keep_alive', r.take(8))
                elif name == 'ping': self.send('pong', r.take(4))
                # A vanilla client says it has loaded the world again after every
                # respawn, also one into another world.
                elif name == 'respawn': loaded = False
                elif name == 'player_position':
                    tid = r.vi()
                    x, y, z = r.fmt('ddd'); r.take(24)
                    yaw, pitch = r.fmt('ff')
                    self.send('accept_teleportation', vi(tid) + struct.pack('>dddff', x, y, z, yaw, pitch))
                    if not loaded:
                        self.send('player_loaded')
                        loaded = True
                        self.in_game.set()
                    self.send('move_player_pos_rot', struct.pack('>dddffB', x, y, z, yaw, pitch, 0))
                elif name == 'chunk_batch_finished':
                    self.send('chunk_batch_received', struct.pack('>f', 50.0))
                if name in DECODE:
                    raw = r.b[r.i:]
                    try:
                        fields = DECODE[name](r)
                        if r.left():
                            fields['_unread_bytes'] = r.left()
                            self.errors.append((now(), name, f'{r.left()} bytes left after decoding'))
                    except Exception as e:
                        fields = {'_decode_error': f'{type(e).__name__}: {e}', '_raw': raw.hex()[:400]}
                        self.errors.append((now(), name, fields['_decode_error']))
                    self.log.append((now(), name, fields))
                    self.model(name, fields)
                    if name == 'disconnect':
                        self.closed = f'disconnected: {plain(fields.get("reason"))}'
                        return
                    if name == 'set_health' and fields.get('health', 1) <= 0 and self.auto_respawn:
                        self.respawn()
                    if name == 'resource_pack_push' and self.pack_reply:
                        for code in self.pack_reply:
                            self.send('resource_pack', bytes.fromhex(fields['id']) + vi(code))
            await self.w.drain()

    def since(self, t, *names):
        return [(ts, n, f) for ts, n, f in self.log if ts >= t and (not names or n in names)]

    def close(self):
        try:
            self.w.close()
        except Exception:
            pass


def show(bot, t=0.0, names=(), limit=60, skip=()):
    rows = [x for x in bot.since(t, *names) if x[1] not in skip]
    for ts, n, f in rows[:limit]:
        print(f'    [{bot.name} {ts:8.3f}] {n} {f}')
    if len(rows) > limit:
        print(f'    [{bot.name}] ... {len(rows) - limit} more')
    return rows


async def join(port, *names, **kw):
    bots = []
    for n in names:
        b = Bot(n, port, **kw)
        b.task = asyncio.ensure_future(b.run())
        await asyncio.wait_for(b.in_game.wait(), 60)
        await asyncio.sleep(0.6)
        if b.closed:
            print(f'  !! {n} did not get in: {b.closed}')
        bots.append(b)
    return bots[0] if len(bots) == 1 else bots
