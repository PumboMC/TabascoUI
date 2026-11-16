# What the scenarios of the measurement plugin share: the live tools one folder
# up, the probe file and the files of other plugins from the environment.
#   PUMPKIN_PIE_WASM   a PumpkinPIE build (t2, t6, perms.py pie)
#   PUMBOPERMS_WASM    a PumboPerms build (perms.py)
import os, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
from live import Server  # noqa: E402,F401
from mc import *  # noqa: E402,F401,F403

PROBE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PLUGIN = os.path.join(PROBE, 'target', 'wasm32-wasip2', 'release', 'tabtest.wasm')
PIE = os.environ.get('PUMPKIN_PIE_WASM', '')
PERMS = os.environ.get('PUMBOPERMS_WASM', '')
# Pack files of t5 and cfgpack.py.
ROOT = os.path.join(tempfile.gettempdir(), 'tabasco-live')
