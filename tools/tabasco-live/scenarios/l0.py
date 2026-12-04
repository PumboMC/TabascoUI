# L0: the plugin loads and `ui version` names the plugin version and the Pumpkin version.
import asyncio, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import live  # noqa: E402


async def main():
    version, port, work = live.args()
    cargo = open(os.path.join(live.REPO, 'plugins/pumbo-tabasco-pumpkin/Cargo.toml')).read()
    plugin = re.search(r'^version = "(.+)"', cargo, re.M).group(1)
    s = live.Server(f'l0-{version}', version, port, [live.PLUGIN], work)
    checks = live.Checks()
    await s.start()
    try:
        checks.add(f'plugin loaded ({plugin})', await s.found(f'Loaded pumbotabasco ({plugin})', 5))
        pos = s.mark()
        await s.cmd('ui version')
        checks.add(f'ui version names PumboTabasco {plugin}', await s.found(f'PumboTabasco {plugin}', 10, pos))
        checks.add(f'ui version names Pumpkin {live.VERSIONS[version]}',
                   await s.found(f'Pumpkin {live.VERSIONS[version]}', 10, pos))
    finally:
        checks.add('stop ends the server within 30 s', await s.stop())
    checks.add('no ERROR line in the log', not s.errors())
    checks.done()


asyncio.run(main())
