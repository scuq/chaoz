#!/usr/bin/env python3
"""The semantic versions of the server, the client core, and the app (ADR-032).

Usage:
    scripts/version.py                      show the version of each part
    scripts/version.py get PART             print the version of PART
    scripts/version.py check                exit 1 if a version is not SemVer or the core crates differ
    scripts/version.py bump PART LEVEL      increment PART by LEVEL: major, minor, or patch
    scripts/version.py release PART         print the version if its tag does not exist on origin

PART is server, core, or app. The git tag of a release is PART-vX.Y.Z.
Before 1.0.0, a change that breaks the interface is a minor step, and each other change a patch.
"""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# web/app/core is the core of the web client: its own workspace, with its own Cargo.lock.
CORE_CRATES = ["core", "ffi", "sync", "mcp", "cli", "pdf", "web/app/core"]
FILES = {
    "server": [ROOT / "server" / "Cargo.toml"],
    "core": [ROOT / c / "Cargo.toml" for c in CORE_CRATES],
    "app": [ROOT / "app" / "Chaoz" / "VERSION"],
}
# SemVer 2.0.0, from semver.org, with no build metadata: the build number is separate.
SEMVER = re.compile(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?")
CARGO_VERSION = re.compile(r'^version = "([^"]*)"', re.M)


def read(path):
    text = path.read_text()
    if path.suffix == ".toml":
        m = CARGO_VERSION.search(text)
        return m.group(1) if m else None
    return text.strip()


def versions(part):
    return {p.relative_to(ROOT).as_posix(): read(p) for p in FILES[part]}


def get(part):
    found = set(versions(part).values())
    if len(found) != 1:
        sys.exit(f"{part}: the files have different versions: {versions(part)}")
    return found.pop()


def check():
    bad = []
    for part in FILES:
        vs = versions(part)
        if len(set(vs.values())) != 1:
            bad.append(f"{part}: the files have different versions: {vs}")
        for path, v in vs.items():
            if not v or not SEMVER.fullmatch(v):
                bad.append(f"{path}: {v!r} is not a semantic version")
    for line in bad:
        print(line, file=sys.stderr)
    return 1 if bad else 0


def write(part, version):
    for path in FILES[part]:
        if path.suffix == ".toml":
            text = path.read_text()
            path.write_text(CARGO_VERSION.sub(f'version = "{version}"', text, count=1))
        else:
            path.write_text(version + "\n")
    if part in ("server", "core"):
        # Cargo.lock holds the versions of the workspace crates, and the builds use --locked.
        subprocess.run(["cargo", "update", "--workspace", "--offline", "--quiet"], cwd=ROOT, check=True)
    if part == "core":
        # The web core is a workspace of its own: the image builds it with --locked too.
        subprocess.run(["cargo", "update", "--workspace", "--offline", "--quiet"], cwd=ROOT / "web" / "app" / "core", check=True)


def bump(part, level):
    major, minor, patch = (int(x) for x in SEMVER.fullmatch(get(part)).groups()[:3])
    if level == "major":
        new = f"{major + 1}.0.0"
    elif level == "minor":
        new = f"{major}.{minor + 1}.0"
    elif level == "patch":
        new = f"{major}.{minor}.{patch + 1}"
    else:
        sys.exit(f"unknown level {level!r}: use major, minor, or patch")
    write(part, new)
    print(f"{part} {get(part)}")


def release(part):
    """The version, if origin has no tag for it. Nothing if the version is out already."""
    v = get(part)
    tag = f"{part}-v{v}"
    out = subprocess.run(["git", "ls-remote", "--tags", "origin", f"refs/tags/{tag}"],
                         cwd=ROOT, check=True, capture_output=True, text=True).stdout
    if not out.strip():
        print(v)


def main(args):
    if not args:
        for part in FILES:
            print(f"{part} {get(part)}")
        return 0
    if args == ["check"]:
        return check()
    if len(args) == 2 and args[0] in ("get", "release") and args[1] in FILES:
        if check():
            return 1
        (get_print if args[0] == "get" else release)(args[1])
        return 0
    if len(args) == 3 and args[0] == "bump" and args[1] in FILES:
        if check():
            return 1
        bump(args[1], args[2])
        return 0
    sys.exit(__doc__)


def get_print(part):
    print(get(part))


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
