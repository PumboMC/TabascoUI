# L13: images. Two PNG files in `images/`, the address of the pack in
# `config.toml` and both images in the header; `ui pack` writes the pack and
# prints the three keys of `[resource_pack.java]`. `unzip -t` passes on the
# written file and `shasum` gives the printed SHA-1. The keys go into
# `pumpkin.toml` in place of the ones there, then a restart: a bot gets the
# pack in the configuration phase with the printed address and SHA-1, the
# address serves the same file, and the glyphs in the header carry the font
# `tabasco:img` and the color white. The first start writes the examples
# of `images/` and `pack/`; the scenario deletes the example image, as an
# owner would, and it does not come back with the restart. `pack/glyphs.json`
# keeps the characters: a third image and `ui pack` leave the first two
# where they were in the header the bot gets, and without the file the
# images are numbered from the start again.
#
#   python3 l13.py <version> <port> [work dir]
#
# The pack is served on 127.0.0.1:<port>+1 by this script.
import asyncio, functools, glob, hashlib, http.server, json, os, re, struct, subprocess, sys, threading, urllib.request, zlib

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402
from mc import join, texts  # noqa: E402

ASSETS = os.path.join(live.REPO, 'plugins/tabasco-pumpkin/assets')
HEADER = '"<img:coin> &6&lMy server <img:logo>",'


def png(width, height, pixel):
    """An RGBA PNG file."""
    def chunk(tag, data):
        return struct.pack('>I', len(data)) + tag + data + struct.pack('>I', zlib.crc32(tag + data) & 0xFFFFFFFF)
    rows = b''.join(b'\x00' + b''.join(bytes(pixel(x, y)) for x in range(width)) for y in range(height))
    ihdr = struct.pack('>IIBBBBB', width, height, 8, 6, 0, 0, 0)
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', ihdr) + chunk(b'IDAT', zlib.compress(rows)) + chunk(b'IEND', b'')


def coin(x, y):
    return (240, 190, 40, 255) if (x - 3.5) ** 2 + (y - 3.5) ** 2 <= 12 else (0, 0, 0, 0)


def logo(x, y):
    return (220, 40, 40, 255) if (x + y) % 3 else (255, 255, 255, 255)


class Quiet(http.server.SimpleHTTPRequestHandler):
    """Serves the folder of the pack without a line per request."""

    def log_message(self, *args):
        pass


def paste(path, keys):
    """The keys of `[resource_pack.java]` in place of the ones there."""
    text = open(path).read()
    head = text.index('[resource_pack.java]\n') + len('[resource_pack.java]\n')
    end = text.find('\n[', head)
    end = len(text) if end < 0 else end + 1
    section = text[head:end]
    for line in keys:
        key = line.split(' = ')[0]
        section, n = re.subn(rf'^{key} = .*$', line.replace('\\', '\\\\'), section, count=1, flags=re.M)
        assert n == 1, f'no {key} under [resource_pack.java]'
    open(path, 'w').write(text[:head] + section + text[end:])


async def main():
    version, port, work = live.args()
    web = port + 1
    url = f'http://127.0.0.1:{web}/tabasco.zip'
    s = live.Server(f'l13-{version}', version, port, [live.PLUGIN], work)
    checks = live.Checks()
    httpd = None
    try:
        await s.start()
        data = os.path.dirname(glob.glob(os.path.join(s.dir, '**', 'tabasco', 'config.last-good'), recursive=True)[0])
        example = os.path.join(data, 'images', 'heart.png')
        written = [f for f in ('images/README.txt', 'images/heart.png', 'pack/README.txt')
                   if os.path.isfile(os.path.join(data, f))]
        checks.add(f'the first start writes the examples {written}', len(written) == 3)
        if os.path.exists(example):
            os.remove(example)
        os.makedirs(os.path.join(data, 'images'), exist_ok=True)
        open(os.path.join(data, 'images', 'coin.png'), 'wb').write(png(8, 8, coin))
        open(os.path.join(data, 'images', 'logo.png'), 'wb').write(png(16, 12, logo))
        config = open(os.path.join(ASSETS, 'config.toml')).read().replace('url = ""', f'url = "{url}"', 1)
        open(os.path.join(data, 'config.toml'), 'w').write(config)
        tablist = open(os.path.join(ASSETS, 'tablist.toml')).read().replace('"&6&lMy server",', HEADER, 1)
        open(os.path.join(data, 'tablist.toml'), 'w').write(tablist)
        pos = s.mark()
        await s.cmd('ui reload')
        checks.add('the address and the images reload', await s.found('Configuration reloaded', 5, pos))
        pos = s.mark()
        await s.cmd('ui pack')
        await s.found('sha1 = ', 5, pos)
        reply = s.text()[pos:]
        print('  ' + '\n  '.join(reply.strip().splitlines()[:12]))
        lines = re.findall(r'^(?:enabled|url|sha1) = .*$', reply, re.M)
        # Simple TOML values read as JSON: `true`, and basic strings without escapes.
        keys = {k: json.loads(v) for k, v in (line.split(' = ', 1) for line in lines)}
        written = re.search(r'Wrote pack/tabasco\.zip \(images: 2, SHA-1 ([0-9a-f]{40})\)', reply)
        checks.add(f'ui pack prints enabled, url and sha1 {keys}',
                   keys.get('enabled') is True and keys.get('url') == url and written
                   and keys.get('sha1') == written.group(1))
        checks.add('ui pack warns about force = true', 'force = true' in reply)
        checks.add('the log names the image taller than a line', bool(s.lines_since(pos, r'images/logo\.png is 12 px tall')))
        zip_path = os.path.join(data, 'pack', 'tabasco.zip')
        test = subprocess.run(['unzip', '-t', zip_path], capture_output=True, text=True)
        print('  ' + '\n  '.join(test.stdout.strip().splitlines()))
        checks.add('unzip -t finds no error', test.returncode == 0 and 'No errors detected' in test.stdout)
        shasum = subprocess.run(['shasum', zip_path], capture_output=True, text=True).stdout.split()
        checks.add(f'shasum of the file is the printed SHA-1 {shasum[:1]}', shasum[:1] == [keys.get('sha1')])
        loose = sorted(os.path.relpath(os.path.join(d, f), os.path.join(data, 'pack', 'files'))
                       for d, _, fs in os.walk(os.path.join(data, 'pack', 'files')) for f in fs)
        checks.add(f'pack/files holds the files of the pack {loose}', loose == [
            'assets/tabasco/font/img.json', 'assets/tabasco/textures/img/coin.png',
            'assets/tabasco/textures/img/logo.png', 'pack.mcmeta'])
        checks.add('stop ends the server within 30 s', await s.stop())
        paste(os.path.join(s.dir, 'pumpkin.toml'), lines)
        handler = functools.partial(Quiet, directory=os.path.dirname(zip_path))
        httpd = http.server.ThreadingHTTPServer(('127.0.0.1', web), handler)
        threading.Thread(target=httpd.serve_forever, daemon=True).start()
        served = hashlib.sha1(urllib.request.urlopen(url, timeout=5).read()).hexdigest()
        checks.add('the address serves the same file', served == keys.get('sha1'))
        await s.start()
        checks.add('the deleted example does not come back', not os.path.exists(example))
        bot = await join(port, 'TbAlfa', pack_reply=(3, 4, 0))
        offer = [f for t, n, f in bot.log if n == 'config:resource_pack_push']
        print(f'  offer: {offer}')
        checks.add('the bot gets the pack in the configuration phase with the printed address and SHA-1',
                   len(offer) == 1 and offer[0]['url'] == url and offer[0]['hash'] == keys.get('sha1'))
        await asyncio.sleep(2)
        # The example image of the first start keeps its character after it is deleted.
        glyphs_file = os.path.join(data, 'pack', 'glyphs.json')
        written = json.load(open(glyphs_file)) if os.path.exists(glyphs_file) else None
        checks.add(f'pack/glyphs.json after the start {written}', written == {'coin': 'E001', 'heart': 'E000', 'logo': 'E002'})
        heads = [f['header'] for t, n, f in bot.log if n == 'tab_list']
        glyphs = [(text, st) for text, st in texts(heads[-1] if heads else None) if text in ('\ue001', '\ue002')]
        print(f'  glyphs: {glyphs}')
        checks.add('both glyphs reach the header in the font tabasco:img, white',
                   sorted(t for t, _ in glyphs) == ['\ue001', '\ue002']
                   and all(st.get('font') == 'tabasco:img' and st.get('color') == 'white' for _, st in glyphs))
        # A third image, first by name: the two others keep their characters.
        open(os.path.join(data, 'images', 'apple.png'), 'wb').write(png(8, 8, coin))
        open(os.path.join(data, 'tablist.toml'), 'w').write(tablist.replace(HEADER, HEADER.replace('<img:logo>', '<img:logo><img:apple>')))
        pos = s.mark()
        await s.cmd('ui reload')
        await s.cmd('ui pack')
        await s.found('sha1 = ', 5, pos)
        await asyncio.sleep(2)
        heads = [f['header'] for t, n, f in bot.log if n == 'tab_list']
        glyphs = [text for text, st in texts(heads[-1]) if st.get('font') == 'tabasco:img']
        written = json.load(open(glyphs_file))
        print(f'  after a third image: {[hex(ord(g)) for g in glyphs]} {written}')
        checks.add('a third image and ui pack keep the characters of the first two in the header',
                   glyphs == ['\ue001', '\ue002', '\ue003']
                   and written == {'apple': 'E003', 'coin': 'E001', 'heart': 'E000', 'logo': 'E002'})
        # Without the file the images are numbered from the start, by name.
        os.remove(glyphs_file)
        await s.cmd('ui reload')
        await asyncio.sleep(2)
        heads = [f['header'] for t, n, f in bot.log if n == 'tab_list']
        glyphs = [text for text, st in texts(heads[-1]) if st.get('font') == 'tabasco:img']
        written = json.load(open(glyphs_file)) if os.path.exists(glyphs_file) else None
        print(f'  without the file: {[hex(ord(g)) for g in glyphs]} {written}')
        checks.add('without pack/glyphs.json the images are numbered from the start',
                   glyphs == ['\ue001', '\ue002', '\ue000'] and written == {'apple': 'E000', 'coin': 'E001', 'logo': 'E002'})
        checks.add('no packet a vanilla client rejects', not bot.violations)
        checks.add('the bot stayed connected', not bot.closed)
        bot.close()
    finally:
        checks.add('stop ends the server within 30 s', await s.stop())
        if httpd:
            httpd.shutdown()
    errors = s.errors()
    checks.add(f'no ERROR line in the log {errors}', not errors)
    checks.done()


asyncio.run(main())
