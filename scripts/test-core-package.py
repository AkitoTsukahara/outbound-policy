#!/usr/bin/env python3
"""Rehearse the core release in isolation. Never upload or modify the checkout."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CORE = ROOT / "crates/core"
NAME = "outbound-policy-core"
DATA = {
    "LICENSE": "LICENSE",
    "fixtures/billing.json": "examples/billing.json",
    "fixtures/billing-enforce.json": "examples/billing-enforce.json",
    **{"fixtures/" + f: "fixtures/" + f for f in
       ("conformance.json", "observations.jsonl", "url-policy.json", "urls.json")},
}
FILES = {
    "Cargo.toml", "README.md", *DATA,
    "src/lib.rs", "src/evaluate.rs", "src/offline.rs", "src/report.rs", "src/target.rs",
    "examples/benchmark.rs", "examples/billing.rs",
    "tests/conformance.rs", "tests/contracts.rs", "tests/evaluate.rs", "tests/mutation.rs",
}


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def cargo(directory, *args):
    return subprocess.check_output(["cargo", *args], cwd=directory, text=True)


def unpack(archive, directory, stage):
    expected = FILES | {"Cargo.toml.orig", "Cargo.lock"}
    with tarfile.open(archive) as package:
        for member in package:
            name = member.name.removeprefix(directory.name + "/")
            require(member.isfile() and member.name == f"{directory.name}/{name}" and name in expected,
                    "Unexpected crate entry")
            expected.remove(name)
            data = package.extractfile(member).read()
            if name != "Cargo.toml":
                source = "Cargo.toml" if name == "Cargo.toml.orig" else name
                require(data == (stage / source).read_bytes(), "Stale file: " + name)
            dest = directory / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
            print(name)
    require(not expected, "Missing crate entries: " + ", ".join(sorted(expected)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--registry-dry-run", action="store_true",
                        help="Also check the crates.io index with cargo publish --dry-run")
    args = parser.parse_args()
    for path, source in DATA.items():
        require((CORE / path).read_bytes() == (ROOT / source).read_bytes(), "Drift: " + path)
    metadata = ["metadata", "--offline", "--format-version", "1"]
    workspace = json.loads(cargo(ROOT, *metadata, "--locked", "--no-deps"))
    require(all(p["publish"] == [] for p in workspace["packages"]), "Keep publishing disabled")
    core, = (p for p in workspace["packages"] if p["name"] == NAME)
    stem = NAME + "-" + core["version"]
    dest = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve() / "core-candidates"
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        os.environ["CARGO_TARGET_DIR"] = str(work / "target")
        stage = work / "stage"
        shutil.copytree(CORE, stage, ignore=shutil.ignore_patterns("target", ".git", ".cargo"))
        manifest = stage / "Cargo.toml"
        text = manifest.read_text()
        require(text.count("publish = false") == 1, "Review the publication guard")
        manifest.write_text(text.replace("publish = false", 'publish = ["crates-io"]'))
        # Prune unrelated workspace packages before locking the standalone build.
        shutil.copyfile(ROOT / "Cargo.lock", stage / "Cargo.lock")
        cargo(stage, *metadata)
        cargo(stage, "package", "--offline", "--locked", "--no-verify")
        archive = work / "target/package" / (stem + ".crate")
        package = work / stem
        unpack(archive, package, stage)
        if args.registry_dry_run:
            cargo(stage, "publish", "--dry-run", "--locked", "--registry", "crates-io")
            rehearsed = archive.parent / "tmp-crate" / archive.name
            require(rehearsed.read_bytes() == archive.read_bytes(), "Dry-run archive differs")

        for kind in ("--all-targets", "--doc"):
            print(cargo(package, "test", "--frozen", kind))
        cargo(package, "doc", "--frozen", "--no-deps")
        actual = cargo(package, "run", "--frozen", "--example", "billing")
        require(actual.splitlines() == ["POST  Allow  ExplicitAllow", "GET  Deny  NoMatch"],
                "Unexpected billing decisions")

        consumer = work / "consumer"
        (consumer / "src").mkdir(parents=True)
        (consumer / "Cargo.toml").write_text(
            '[package]\nname = "consumer"\nversion = "0.0.0"\nedition = "2024"\n'
            f'[dependencies]\n{NAME} = {{ path = "../{stem}", version = "={core["version"]}" }}\n')
        example = (package / "README.md").read_text().split("```rust\n", 1)[1].split("```", 1)[0]
        (consumer / "src/main.rs").write_text(example)
        shutil.copyfile(package / "Cargo.lock", consumer / "Cargo.lock")
        cargo(consumer, "run", "--offline")
        dest.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(archive, dest / archive.name)
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        line = f"{digest}  {archive.name}"
        (dest / "SHA256SUMS").write_text(line + "\n")
        print(line)


if __name__ == "__main__":
    main()
