"""Generate the Pages demo from the same reviewed examples as the README."""
import itertools
import json
from pathlib import Path
import shutil
import subprocess

root = Path(__file__).resolve().parents[1]
out = root / "target/pages"
policy = root / "examples/billing-enforce.json"
config = json.loads(policy.read_text())
requests = [
    dict(client=client, method=verb, raw_url=f"https://{host}{path}")
    for client, verb, host, path in itertools.product(
        ["billing", "analytics"], ["POST", "GET", "DELETE"],
        ["notify.example", "other.example"], ["/v1/invoices", "/v1/invoices/"])
]
data = "".join(json.dumps(req) + "\n" for req in requests)
process = subprocess.run(
    ["cargo", "run", "--locked", "-q", "-p", "outbound-policy-cli", "--",
     "--json", "evaluate", str(policy), "-"],
    cwd=root, input=data, capture_output=True, text=True, timeout=300)
if process.returncode != 1:
    raise SystemExit(f"Expected mixed CLI verdicts, got exit {process.returncode}: {process.stderr}")
results = json.loads(process.stdout)
allow, deny = json.loads((root / "fixtures/billing-decisions.json").read_text())
if results != [allow] + [deny] * (len(requests) - 1):
    raise SystemExit("Check demo against the billing policy and fixtures")
demo = dict(policy=config, cases=list(zip(requests, results)))
if out.exists():
    shutil.rmtree(out)
out.mkdir(parents=True)
for name in ["index.html", "style.css", "app.js", "route.svg", "icon.svg"]:
    shutil.copyfile(root / "site" / name, out / name)
subprocess.run(["node", "scripts/render-user-docs.cjs", "--check"], cwd=root, check=True)
shutil.copytree(root / "site" / "docs", out / "docs")
(out / "demo.js").write_text("const demo = " + json.dumps(demo) + ";\n")
print(f"Verified {len(results)} CLI decisions for {config['policy_version']}")
