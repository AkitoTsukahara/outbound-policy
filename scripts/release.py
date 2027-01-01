#!/usr/bin/env python3
"""Build local candidates only. No credentials, uploads, tags or registry writes."""
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve()
NODE = Path("packages/core")
IDE = Path("integrations/intellij")
PACKAGE = json.loads((NODE / "package.json").read_text())
VERSION = PACKAGE["version"]


def output(*args, cwd=ROOT):
    return subprocess.check_output(args, cwd=cwd, text=True).strip()


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def versions():
    workspace = json.loads(output("cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"))
    for crate in workspace["packages"]:
        allowed = ["crates-io"] if crate["name"] == "outbound-policy-core" else []
        require(crate["version"] == VERSION and crate["publish"] == allowed and crate["license"] == "MIT",
                f"Check version, license or publish flag for {crate['name']}")
    gradle = (IDE / "build.gradle.kts").read_text()
    require(re.findall(r'^version = "([^"]+)"', gradle, re.M) == [VERSION], "Gradle version mismatch")
    require(VERSION == "0.1.0" and PACKAGE["name"] == "@akito_tsukahara/outbound-policy"
            and "private" not in PACKAGE and PACKAGE["license"] == "MIT"
            and PACKAGE["publishConfig"] == {"access": "public", "registry": "https://registry.npmjs.org/"},
            "Check approved package, version and registry")
    print(f"Candidate {VERSION} · {len(workspace['packages'])} crates · npm · IntelliJ")


def notices(target, packages, destination):
    # Include build tooling as a conservative superset. This does not audit
    # embedded third-party sources or override upstream distribution terms.
    meta = json.loads(output("cargo", "metadata", "--locked", "--format-version", "1",
                             "--filter-platform", target))
    by_id = {(p["name"], p["version"]): p for p in meta["packages"]}
    roots = [arg for package in packages for arg in ("-p", package)]
    lines = output("cargo", "tree", "--locked", "--target", target, "--edges", "normal,build",
                   "--prefix", "none", *roots).splitlines()
    selected = set()
    for line in lines:
        if line.strip():  # cargo tree separates workspace roots with empty lines
            name, version, *_ = line.split()
            selected.add((name, version.removeprefix("v")))
    require(("outbound-policy-core", VERSION) in selected, "Expected core dependency missing")
    sections = []
    for key in sorted(selected):
        p = by_id[key]
        if p["id"] in meta["workspace_members"]:
            continue
        folder = Path(p["manifest_path"]).parent
        files = sorted(f for f in folder.iterdir() if f.is_file()
                       and f.name.upper().startswith(("LICENSE", "LICENCE", "NOTICE", "COPYING")))
        require(files and p["license"], f"Review missing notices for {key}")
        if target == "wasm32-unknown-unknown":
            reviewed = {"MIT", "MIT OR Apache-2.0", "Apache-2.0 OR MIT", "Unlicense OR MIT",
                        "Unicode-3.0", "(MIT OR Apache-2.0) AND Unicode-3.0"}
            require(p["license"] in reviewed, f"Review new Wasm license for {key}")
            if "Unicode-3.0" in p["license"]:
                require(any("UNICODE LICENSE V3" in f.read_text().upper() for f in files),
                        f"Review Unicode notice for {key}")
        header = f"{p['name']} {p['version']} · {p['license']}\n{p['repository'] or ''}"
        sections.append(header + "\n" + "\n".join(f.read_text(encoding="utf8") for f in files))
    destination.write_text("\n\n".join(sections), encoding="utf8")
    print(f"{len(sections)} third-party entries for {target}")


def wasm_notices():
    require(output("wasm-bindgen", "--version") == "wasm-bindgen 0.2.131",
            "Review wasm-bindgen CLI version and NOTICES.txt")
    require(output("rustc", "-V").split()[1] == Path("scripts/npm-rust-version").read_text().strip(),
            "Use the pinned npm Rust version (see docs/development/npm.md)")
    dest = NODE / "dist/THIRD_PARTY.txt"
    notices("wasm32-unknown-unknown", ["outbound-policy-wasm"], dest)
    docs = Path(output("rustc", "--print", "sysroot")) / "share/doc/rust"
    copyright_file = docs / "COPYRIGHT-library.html"
    require(copyright_file.is_file(), "Install rust-docs for the active toolchain")
    shutil.copyfile(copyright_file, NODE / "dist" / copyright_file.name)
    with dest.open("a", encoding="utf8") as f:
        f.write("\nRust standard library · " + output("rustc", "-V") + "\nSee COPYRIGHT-library.html\n")
        for name in ("MIT", "Apache-2.0", "LLVM-exception", "Unicode-3.0"):
            f.write((docs / "licenses" / (name + ".txt")).read_text(encoding="utf8") + "\n")


def verify_npm(path):
    allowed = {"README.md", "package.json", "NOTICES.txt", "index.js", "index.d.ts",
               "webhook.js", "webhook.d.ts", "dist/bindings.js", "dist/bindings_bg.wasm",
               "dist/THIRD_PARTY.txt", "dist/COPYRIGHT-library.html", "dist/LICENSE"}
    require(PACKAGE["name"] == "@akito_tsukahara/outbound-policy" and not PACKAGE.get("scripts")
            and not PACKAGE.get("dependencies"), "Unexpected npm package configuration")
    with tarfile.open(path) as archive:
        names = archive.getnames()
        require(len(names) == len(allowed) and set(names) == {"package/" + f for f in allowed},
                "Unexpected or missing npm archive entries")
        for name in names:
            member = archive.getmember(name)
            require(member.isfile(), "Only regular npm files are allowed")
            data = archive.extractfile(member).read()
            print(hashlib.sha256(data).hexdigest(), name)
            require(data == (NODE / name.removeprefix("package/")).read_bytes(), "Stale file: " + name)
            if name.endswith((".wasm", ".js")):
                paths = [str(ROOT), str(Path.home()), os.getenv("CARGO_HOME"), "/var/folders/", "/Users/", "/home/"]
                require(not any(p and p.encode() in data for p in paths), "Local path in " + name)
    require((NODE / "dist/LICENSE").read_bytes() == Path("LICENSE").read_bytes(), "MIT license mismatch")
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    print(digest, path.name)
    require(digest == Path("scripts/npm-candidate.sha256").read_text().strip(),
            "Unexpected npm candidate digest (see docs/development/npm.md)")


def verify_ide(path):
    with zipfile.ZipFile(path) as archive:
        jars = [entry.filename for entry in archive.infolist() if not entry.is_dir()]
        require(jars == [f"outbound-policy-idea/lib/outbound-policy-idea-{VERSION}.jar"],
                "Unexpected plugin payload")
        with zipfile.ZipFile(io.BytesIO(archive.read(jars[0]))) as plugin:
            require(len(set(plugin.namelist())) == len(plugin.namelist()), "Duplicate plugin entry")
            xml = ET.fromstring(plugin.read("META-INF/plugin.xml"))
            profile = "https://github.com/AkitoTsukahara"
            vendors = xml.findall("vendor")
            require(len(vendors) == 1 and vendors[0].text == "AkitoTsukahara"
                    and vendors[0].get("url") == profile, "Unexpected Marketplace vendor")
            require(xml.get("url") == profile + "/outbound-policy", "Unexpected plugin homepage")
            description = xml.findtext("description") or ""
            require(all(text in description for text in ("Check CLI", "2026.3", "trusted project",
                    "docs/intellij.en.md", "/issues", "/LICENSE")), "Missing setup or support information")
            require(xml.findtext("version") == VERSION and xml.findtext("id") == "dev.outboundpolicy.idea",
                    "IDE archive metadata mismatch")
            require(plugin.read("META-INF/LICENSE") == Path("LICENSE").read_bytes(), "Missing IDE license")
            require(plugin.read("dev/outboundpolicy/cli-version.txt").decode().strip() == VERSION,
                    "Incorrect CLI version in plugin")
            require(xml.findtext("name") == "Outbound Policy" and xml.findtext("change-notes")
                    and plugin.read("META-INF/pluginIcon.svg"), "Incomplete Marketplace listing")
            require(xml.find("idea-version").attrib == {"since-build": "263", "until-build": "263.*"},
                    "Unexpected IDE range")
            optional = {dep.text: dep.get("config-file") for dep in xml.findall("depends")
                        if dep.get("optional") == "true"}
            require(optional == {"com.intellij.java": "java.xml", "com.intellij.modules.json": "json.xml"},
                    "Unexpected optional dependencies")
            for descriptor in optional.values():
                ET.fromstring(plugin.read("META-INF/" + descriptor))
            for name in ("billing.json", "billing-decisions.json", "observations.jsonl"):
                src = Path("examples" if name == "billing.json" else "fixtures") / name
                require(plugin.read("dev/outboundpolicy/fixtures/" + name) == src.read_bytes(),
                        "Stale IDE fixture")


def host_target():
    return re.search(r"^host: (.+)$", output("rustc", "-vV"), re.M)[1]


def native_notices(destination):
    notices(host_target(), ["outbound-policy-cli", "outbound-policy-webhook"], destination)


def smoke_native(folder):
    cli = folder / "outbound-policy"
    hook = folder / "outbound-policy-webhook"
    versions = {"version": VERSION, "core": VERSION}
    require(json.loads(output(cli, "--json", "--version")) == versions, "CLI version mismatch")
    require(json.loads(output(hook, "--version")) == dict(versions, protocol_version=1),
            "Webhook version mismatch")

    def invoke(args, payload, code):
        result = subprocess.run(args, cwd=folder, input=payload, text=True, capture_output=True, timeout=15)
        require(result.returncode == code, "Unexpected exit code for " + args[0].name)
        return json.loads(result.stdout)

    policy = ROOT / "examples/billing-enforce.json"
    data = (ROOT / "fixtures/observations.jsonl").read_text()
    expected = json.loads((ROOT / "fixtures/billing-decisions.json").read_text())
    require(invoke([cli, "--json", "evaluate", policy, "-"], data, 1) == expected, "CLI decisions")
    query = dict(op="inspect", policy=policy.read_text(), observations=[json.loads(x) for x in data.splitlines()])
    require(invoke([cli, "--json", "ide"], json.dumps(query), 0) == dict(versions, decisions=expected),
            "IDE protocol mismatch")
    reply = invoke([hook, "post-json", ROOT / "fixtures/webhook.json",
                    ROOT / "fixtures/webhook-policy.json"], "{}", 1)
    require(reply["error"] == "address_forbidden" and reply["status"] is None
            and reply["event"]["outcome"] == "not_sent", "Expected offline Webhook rejection")


def native_archive(stage, host):
    native_notices(stage / "THIRD_PARTY.txt")
    binaries = [TARGET / host / "release" / name for name in ("outbound-policy", "outbound-policy-webhook")]
    files = binaries + [Path("LICENSE"), Path("SECURITY.md"), Path("integrations/php/Webhook.php"),
                        stage / "THIRD_PARTY.txt"]
    name = stage / f"outbound-policy-{VERSION}-{host}.tar.gz"
    with tarfile.open(name, "w:gz") as archive:
        for path in files:
            require(path.is_file() and not path.is_symlink(), "Expected regular file " + path.name)
            entry = archive.gettarinfo(str(path), arcname=path.name)
            entry.uname = entry.gname = ""
            entry.uid = entry.gid = entry.mtime = 0
            entry.mode = 0o755 if path in binaries else 0o644
            with path.open("rb") as source:
                archive.addfile(entry, source)
    with tempfile.TemporaryDirectory() as scratch, tarfile.open(name) as archive:
        require(archive.getnames() == [p.name for p in files], "Unexpected native files")
        for path in files:
            member = archive.getmember(path.name)
            require(member.isfile() and member.mode == (0o755 if path in binaries else 0o644),
                    "Invalid native entry")
            data = archive.extractfile(member).read()
            require(data == path.read_bytes(), "Stale native file")
            dest = Path(scratch) / path.name
            dest.write_bytes(data)
            dest.chmod(member.mode)
        smoke_native(Path(scratch))


def bundle(native_only=False):
    host = host_target()
    require(host == os.getenv("EXPECTED_HOST", host), "Runner architecture mismatch")
    cargo_home = Path(os.getenv("CARGO_HOME", Path.home() / ".cargo")).resolve()
    env = os.environ.copy()
    flags = env.get("CARGO_ENCODED_RUSTFLAGS", "").split("\x1f") if "CARGO_ENCODED_RUSTFLAGS" in env else env.get("RUSTFLAGS", "").split()
    flags.extend([f"--remap-path-prefix={ROOT}=/workspace", f"--remap-path-prefix={cargo_home}=/cargo"])
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
    subprocess.run(["cargo", "build", "--locked", "--release", "--target", host,
                    "-p", "outbound-policy-cli", "-p", "outbound-policy-webhook"], check=True, env=env)
    commit = output("git", "rev-parse", "--short=12", "HEAD")
    stage = TARGET / ("native-candidates" if native_only else "candidates") / f"{VERSION}-{commit}-{host}"
    stage.mkdir(parents=True, exist_ok=False)
    native_archive(stage, host)
    if not native_only:
        subprocess.run(["scripts/build-node.sh"], check=True)
        plugin = IDE / f"build/distributions/outbound-policy-idea-{VERSION}.zip"
        verify_ide(plugin)
        shutil.copy(plugin, stage)
        name = output("npm", "pack", "--silent", "--offline", "--ignore-scripts",
                      "--pack-destination", stage, cwd=NODE)
        verify_npm(stage / name)
    sums = [f"{hashlib.sha256(f.read_bytes()).hexdigest()}  {f.name}" for f in sorted(stage.iterdir())]
    (stage / "SHA256SUMS").write_text("\n".join(sums) + "\n")
    subprocess.run(["shasum", "-a", "256", "-c", "SHA256SUMS"], cwd=stage, check=True)
    print(stage)


if __name__ == "__main__":
    versions()
    if sys.argv[1:] == ["wasm"]:
        wasm_notices()
    elif len(sys.argv) == 3 and sys.argv[1] == "npm":
        verify_npm(Path(sys.argv[2]))
    elif sys.argv[1:] == ["native"]:
        TARGET.mkdir(exist_ok=True, parents=True)
        native_notices(TARGET / "THIRD_PARTY.txt")
    elif sys.argv[1:] == ["native-bundle"]:
        bundle(native_only=True)
    elif sys.argv[1:] == ["bundle"]:
        bundle()
    elif len(sys.argv) == 4 and sys.argv[1] == "ide-signed":
        before, after = map(Path, sys.argv[2:])
        verify_ide(before)
        verify_ide(after)
        with zipfile.ZipFile(before) as original, zipfile.ZipFile(after) as signed:
            for entry in original.infolist():
                if not entry.is_dir():
                    require(original.read(entry) == signed.read(entry.filename), "Signed plugin payload changed")
    elif sys.argv[1:] == ["ide"]:
        verify_ide(IDE / f"build/distributions/outbound-policy-idea-{VERSION}.zip")
    elif sys.argv[1:]:
        raise SystemExit("Usage: release.py [wasm|npm ARCHIVE|native|native-bundle|ide|ide-signed ORIGINAL SIGNED|bundle]")
