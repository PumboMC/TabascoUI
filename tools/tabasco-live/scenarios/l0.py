#!/usr/bin/env python3
"""L0: the plugin loads and `pt version` names the plugin version and the Pumpkin version.

Usage: l0.py <pumpkin binary> <expected Pumpkin version, e.g. 0.2.2+26.3-26.60> <port 25701-25789> <work dir>

Runs one Pumpkin on 127.0.0.1 with telemetry off (written before the first start), loads
dist/PumboTabasco-26.3.wasm, asks `pt version` on the console and stops the server with `stop`
(by PID when it does not end in 30 s). Exit code 0 when everything holds.
"""
import os, re, shutil, subprocess, sys, time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
PLUGIN = os.path.join(ROOT, 'dist', 'PumboTabasco-26.3.wasm')

CONFIG = '''[networking.java]
address = "127.0.0.1:{port}"
online_mode = false
encryption = false
view_distance = 2
simulation_distance = 2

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
'''


def main():
    binary, expected, port, work = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
    assert 25701 <= port <= 25789, 'ports 25701-25789 only'
    version = re.search(r'^version = "(.+)"', open(os.path.join(ROOT, 'plugins/pumbo-tabasco-pumpkin/Cargo.toml')).read(), re.M).group(1)
    srv = os.path.join(work, f'l0-{expected.split("+")[0]}')
    shutil.rmtree(srv, ignore_errors=True)
    os.makedirs(os.path.join(srv, 'plugins'))
    shutil.copy(PLUGIN, os.path.join(srv, 'plugins'))
    open(os.path.join(srv, 'pumpkin.toml'), 'w').write(CONFIG.format(port=port))
    log_path = os.path.join(srv, 'console.log')
    with open(log_path, 'w') as log:
        server = subprocess.Popen([binary], cwd=srv, stdin=subprocess.PIPE, stdout=log, stderr=subprocess.STDOUT)
    subprocess.Popen(['caffeinate', '-i', '-w', str(server.pid)])
    text = lambda: re.sub(r'\x1b\[[0-9;]*m', '', open(log_path, errors='replace').read())

    def wait_for(needle, start=0, timeout=90):
        end = time.time() + timeout
        while time.time() < end:
            if needle in text()[start:]:
                return True
            if server.poll() is not None:
                return False
            time.sleep(0.1)
        return False

    checks = []
    try:
        checks.append(('server up', wait_for('Server is now running')))
        checks.append((f'plugin loaded ({version})', f'Loaded pumbotabasco ({version})' in text()))
        start = len(text())
        server.stdin.write(b'pt version\n')
        server.stdin.flush()
        checks.append((f'pt version names PumboTabasco {version}', wait_for(f'PumboTabasco {version}', start, 10)))
        checks.append((f'pt version names Pumpkin {expected}', wait_for(f'Pumpkin {expected}', start, 10)))
    finally:
        start = len(text())
        if server.poll() is None:
            server.stdin.write(b'stop\n')
            server.stdin.flush()
        try:
            server.wait(30)
            checks.append(('stop ends the server within 30 s', True))
        except subprocess.TimeoutExpired:
            server.kill()
            checks.append(('stop ends the server within 30 s (killed by PID)', False))
    errors = [l for l in text().splitlines() if ' ERROR ' in l]
    checks.append(('no ERROR line in the log', not errors))
    for name, ok in checks:
        print(f"{'ok  ' if ok else 'FAIL'} {name}")
    for l in errors[:5]:
        print('     ' + l)
    reply = [l for l in text().splitlines() if 'PumboTabasco' in l or 'Platform:' in l]
    print('\n'.join('     ' + l for l in reply[-4:]))
    sys.exit(0 if all(ok for _, ok in checks) else 1)


main()
