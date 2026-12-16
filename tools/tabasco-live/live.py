# Runs Pumpkin for the TabascoUI live checks: one server in its own folder
# on 127.0.0.1, `pumpkin.toml` written before the first start with the
# telemetry on as Pumpkin ships it (off on the runners of GitHub), the debug
# lines of plugins on the console, stopped with `stop` (and by PID when that
# does not end it in 30 s).
#
#   PUMPKIN_0_3_0=/path/to/pumpkin python3 tools/tabasco-live/scenarios/l1.py 0.3.0 25703 [work dir]
#
# The Pumpkin binary of a version comes from PUMPKIN_<version>
# (PUMPKIN_0_3_0); the plugin file is dist/TabascoUI-26.4.wasm (build.sh) or
# TABASCO_WASM.
import asyncio, os, re, shutil, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
# TABASCO_WASM names another plugin file, an older build for instance.
PLUGIN = os.environ.get('TABASCO_WASM') or os.path.join(REPO, 'dist', 'TabascoUI-26.4.wasm')
# The version string the server reports.
VERSIONS = {'0.3.0': '0.3.0+26.4-26.70'}
PORTS = range(25701, 25790)
# Plugin log lines at debug, the rest of the server at info.
LOG_FILTER = 'info,pumpkin_wasm_host=debug'
# A teleport into another world while Pumpkin 0.2.1 still generates the
# chunks around the start or around players who just joined can hang it (T7):
# scenarios join their bots first and teleport after `settle`.
SETTLE_S = 14

# One seed for every run: with a new world each time, the generation of the
# nether sometimes hung a teleport there (and with it `stop`). Pumpkin 0.3.0
# hurts a player inside a block and kicks one who floats: bots in the nether
# stand above its roof (y = 130) and do not fall, so the server allows flight.
CONFIG = '''seed = "1792637105073127561"
allow_flight = true

[networking.java]
address = "127.0.0.1:{port}"
online_mode = false
encryption = false
view_distance = 2
simulation_distance = 2

# The client of the checks does not read the compression of Pumpkin 0.3.0.
[networking.java.compression]
enabled = false

[networking.bedrock]
enabled = false

[networking.query]
enabled = false

[networking.management]
enabled = false

[networking.lan_broadcast]
enabled = false

[commands]
use_tty = false

[update_checker]
enabled = false

[telemetry]
enabled = false

# The plugin reads and writes its config files in its data folder and reads
# the memory of the machine for its own placeholders.
[plugins.overrides.tabasco]
enabled = true
allowed_permissions = ["fs.read.data", "fs.write.data", "sys.info.ram"]
blocked_permissions = []
'''


def args():
    """`<version> <port> [work dir]` of a scenario."""
    if len(sys.argv) < 3 or sys.argv[1] not in VERSIONS or int(sys.argv[2]) not in PORTS:
        sys.exit(f'usage: {sys.argv[0]} <{"|".join(VERSIONS)}> <port {PORTS.start}-{PORTS.stop - 1}> [work dir]')
    work = sys.argv[3] if len(sys.argv) > 3 else os.path.join(tempfile.gettempdir(), 'tabasco-live')
    return sys.argv[1], int(sys.argv[2]), work


def binary(version):
    name = 'PUMPKIN_' + version.replace('.', '_')
    path = os.environ.get(name)
    if not path or not os.path.exists(path):
        sys.exit(f'{name} must name the Pumpkin {version} binary')
    return path


class Server:
    """One Pumpkin in its own folder."""

    def __init__(self, name, version, port, plugins, work=None, extra='', chat_reports=False, telemetry=True):
        assert port in PORTS, f'port {port} is outside {PORTS.start}-{PORTS.stop - 1}'
        self.version, self.port = version, port
        self.dir = os.path.join(work or os.path.join(tempfile.gettempdir(), 'tabasco-live'), name)
        shutil.rmtree(self.dir, ignore_errors=True)
        os.makedirs(os.path.join(self.dir, 'plugins'))
        for p in plugins:
            shutil.copy(p, os.path.join(self.dir, 'plugins'))
        # A key outside every table goes before the first one.
        toml = ('allow_chat_reports = true\n\n' if chat_reports else '') + CONFIG.format(port=port) + extra
        # On, like the servers the checks stand for; never on the runners of GitHub.
        if telemetry and not os.environ.get('GITHUB_ACTIONS'):
            toml = toml.replace('[telemetry]\nenabled = false', '[telemetry]\nenabled = true')
        else:
            assert re.search(r'\[telemetry\]\nenabled = false', toml), 'telemetry must be off'
        open(os.path.join(self.dir, 'pumpkin.toml'), 'w').write(toml)
        self.logf = os.path.join(self.dir, 'console.log')
        self.pos = 0

    async def start(self, timeout=90):
        # A start writes the console log from the beginning.
        self.pos = 0
        out = open(self.logf, 'w')
        env = dict(os.environ, RUST_LOG=LOG_FILTER)
        self.p = subprocess.Popen([binary(self.version)], cwd=self.dir, env=env, stdin=subprocess.PIPE,
                                  stdout=out, stderr=subprocess.STDOUT)
        open(os.path.join(self.dir, 'pid'), 'w').write(str(self.p.pid))
        # The Mac must not sleep while the server runs.
        subprocess.Popen(['caffeinate', '-i', '-w', str(self.p.pid)], stdout=subprocess.DEVNULL,
                         stderr=subprocess.DEVNULL)
        self.started = time.time()
        await self.wait_for('Server is now running', timeout)
        print(f'  Pumpkin {self.version} up on 127.0.0.1:{self.port}, pid {self.p.pid}')

    async def settle(self):
        left = SETTLE_S - (time.time() - self.started)
        if left > 0:
            await asyncio.sleep(left)

    def text(self):
        return re.sub(r'\x1b\[[0-9;]*m', '', open(self.logf, errors='replace').read())

    def mark(self):
        """A position in the console log, for `found` and `lines_since`."""
        return len(self.text())

    async def wait_for(self, needle, timeout=20, start=None):
        end = time.time() + timeout
        while time.time() < end:
            t = self.text()
            i = t.find(needle, self.pos if start is None else start)
            if i >= 0:
                return t[i:t.find('\n', i)]
            if self.p.poll() is not None:
                raise RuntimeError(f'server exited with {self.p.returncode}:\n{t[-1500:]}')
            await asyncio.sleep(0.05)
        raise TimeoutError(f'no "{needle}" in the console within {timeout}s:\n{self.text()[-1500:]}')

    async def found(self, needle, timeout=10, start=0):
        try:
            await self.wait_for(needle, timeout, start)
            return True
        except TimeoutError:
            return False

    async def cmd(self, line, wait=True, timeout=30, quiet=False):
        """A console command; for `tt` of the probe waits for its answer line and returns it."""
        self.pos = self.mark()
        self.p.stdin.write((line + '\n').encode())
        self.p.stdin.flush()
        if not (wait and line.startswith('tt ')):
            await asyncio.sleep(0.3)
            return ''
        got = await self.wait_for(f'TT [{line[3:].rstrip()}] ->', timeout)
        got = got[got.find('->') + 3:]
        if not quiet:
            print(f'  > {line}\n    = {got[:1500]}')
        await asyncio.sleep(0.25)
        return got

    def lines_since(self, pos, pattern):
        return [l for l in self.text()[pos:].splitlines() if re.search(pattern, l)]

    def errors(self):
        return self.lines_since(0, r' ERROR ')

    async def cpu(self):
        """`/ui cpu` from the console: the work, the number of runs and the longest run, in µs;
        the objects waiting in all classes; frames shown and asked, None without animations.
        The full name of the command also reaches older builds, whose short name was /pt."""
        pos = self.mark()
        await self.cmd('tabasco cpu')
        await self.found('Class 3, ', 5, pos)
        text = self.text()[pos:]
        work = re.search(r'Work: (\S+ \S+), runs: ([\d,]+), the longest: (\S+ \S+)', text)
        frames = re.search(r'Animations: ([\d,]+) of ([\d,]+) frames shown', text)
        waiting = re.findall(r'Class \d, [^:]+: ([\d,]+) waiting', text)
        return {'work_us': micros(work[1]), 'runs': count(work[2]), 'longest_us': micros(work[3]),
                'waiting': sum(map(count, waiting)), 'frames': (count(frames[1]), count(frames[2])) if frames else None}

    def memory_mb(self):
        """The physical footprint of the server on macOS (`vmmap`), its resident memory elsewhere."""
        if sys.platform == 'darwin':
            out = subprocess.run(['vmmap', '-summary', str(self.p.pid)], capture_output=True, text=True).stdout
            m = re.search(r'Physical footprint:\s+([\d.]+)([KMG])', out)
            return float(m[1]) * {'K': 1 / 1024, 'M': 1, 'G': 1024}[m[2]]
        return int(re.search(r'VmRSS:\s+(\d+) kB', open(f'/proc/{self.p.pid}/status').read())[1]) / 1024

    async def stop(self):
        """`stop`, then the PID after 30 s. True when `stop` ended the server."""
        if self.p.poll() is None:
            try:
                self.p.stdin.write(b'stop\n')
                self.p.stdin.flush()
            except OSError:
                pass
            for _ in range(300):
                if self.p.poll() is not None:
                    break
                await asyncio.sleep(0.1)
        ok = self.p.poll() is not None
        if not ok:
            self.p.kill()  # by PID only
            print(f'  server pid {self.p.pid} killed after `stop` did not end it in 30 s')
        print(f'  server stopped, exit {self.p.returncode}')
        return ok


def count(text):
    """A number of `/ui cpu`, with its separators of thousands."""
    return int(re.sub(r'\D', '', text))


def micros(took):
    """A time of `/ui cpu` (`85 µs`, `1.5 ms`, `2.0 s`) in microseconds."""
    value, unit = took.split()
    return round(float(value) * {'µs': 1, 'ms': 1e3, 's': 1e6}[unit])


def loadgen(port, n, prefix, log):
    """`n` bots of `loadgen`, the bot generator of PumboProx (LOADGEN): offline, 20 joins a
    second, then they stay until terminated. It is not in this repository."""
    path = os.environ.get('LOADGEN', '')
    if not os.path.exists(path):
        sys.exit('LOADGEN must name the loadgen binary of PumboProx')
    return subprocess.Popen([path, f'127.0.0.1:{port}', '777', str(n), '3600', 'idle', '20', log + '.csv', prefix],
                            stdout=open(log, 'w'), stderr=subprocess.STDOUT)


class Checks:
    def __init__(self):
        self.rows = []

    def add(self, name, ok):
        self.rows.append((name, bool(ok)))
        print(f"{'ok  ' if ok else 'FAIL'} {name}", flush=True)

    def done(self):
        failed = [n for n, ok in self.rows if not ok]
        print(f'{len(self.rows) - len(failed)}/{len(self.rows)} checks hold')
        # Times depend on what else the machine does (the load checks L-P1 and L-P2 most).
        print('load average over 1, 5 and 15 min: %.1f %.1f %.1f on %d cores' % (*os.getloadavg(), os.cpu_count()))
        sys.exit(1 if failed else 0)
