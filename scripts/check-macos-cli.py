"""Check the pinned rc.1 CLI in place, without altering macOS security attributes."""
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import platform
import signal
import subprocess
import sys

EXPECTED = "495c0ca791ab3c71c16da8d55c5074f2e5c73c9bd1ef3ab573c5d559d4d680fe"
VERSION = {"version": "0.1.0", "core": "0.1.0"}
SAMPLE = {"op": "inspect", "policy": json.dumps({
    "schema_version": 1, "policy_version": "test", "mode": "enforce", "rules": []
}), "observations": []}


def check(path):
    if path.is_symlink() or hashlib.sha256(path.read_bytes()).hexdigest() != EXPECTED:
        raise SystemExit("Unexpected CLI digest or link")
    attrs = subprocess.run(["/usr/bin/xattr", path], capture_output=True, timeout=15)
    if attrs.returncode:
        raise SystemExit("Cannot inspect file attributes")
    quarantine = b"com.apple.quarantine" in attrs.stdout.splitlines()
    print(f"SHA256 OK, quarantine={quarantine}", flush=True)
    subprocess.run(["codesign", "--verify", "--strict", path], check=True,
                   capture_output=True, timeout=15)
    print("Static signature OK", flush=True)
    for command, data in [("--version", b""), ("ide", json.dumps(SAMPLE).encode() + b"\n")]:
        print(datetime.now(timezone.utc).isoformat(), command, flush=True)
        result = subprocess.run([path, "--json", command], input=data,
                                capture_output=True, timeout=15)
        exists = path.is_file()
        if result.returncode or not exists:
            code = result.returncode
            reason = f"signal={signal.Signals(-code).name}" if code < 0 else f"exit={code}"
            raise SystemExit(f"{reason}, present={exists}")
        reply = json.loads(result.stdout)
        if not isinstance(reply, dict) or any(reply.get(k) != v for k, v in VERSION.items()):
            raise SystemExit("Invalid version")
        if command == "ide" and reply.get("decisions") != []:
            raise SystemExit("Invalid IDE response")
        print("OK", flush=True)


if __name__ == "__main__":
    if len(sys.argv) != 2 or platform.system() != "Darwin" or platform.machine() != "arm64":
        raise SystemExit("Run on native Apple Silicon macOS with the rc.1 CLI path")
    try:
        check(Path(sys.argv[1]).absolute())
    except subprocess.TimeoutExpired:
        raise SystemExit("Check timed out") from None
    except subprocess.CalledProcessError:
        raise SystemExit("Static signature failed") from None
    except (OSError, ValueError):
        raise SystemExit("Cannot access CLI or decode response") from None
