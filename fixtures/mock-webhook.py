#!/usr/bin/env python3
"""Local subprocess contract fixture. No network or profile access."""
import json
import os
import sys
import time
from pathlib import Path

case = Path(sys.argv[2]).name
if case == "stall":
    time.sleep(10)
elif case == "partial":
    print('{"protocol_version":')
elif case == "overflow":
    print(' ' * 1048577 + '{"protocol_version":1,"status":200,"error":null}')
elif case == "hang":
    print('{"protocol_version":1,"status":200,"error":null}', flush=True)
    os.close(1)
    time.sleep(10)
else:
    cases = json.loads(Path(__file__).with_name("webhook-replies.json").read_text())
    code, reply, _ = cases[int(case)]
    print(json.dumps(reply))
    sys.exit(code)
