#!/usr/bin/env python3
"""Registry of the dependencies of chaoz: write docs/dependencies.md, or check for updates.

Usage:
    scripts/deps.py          write docs/dependencies.md from the files that pin each dependency
    scripts/deps.py check    report newer versions and known vulnerabilities, exit 1 on a vulnerability

The registry lists container images, Alpine packages, vendored C libraries, toolchains, GitHub
Actions, runners, fonts, and all Rust crates of Cargo.lock, each with the parts that use it:
server, client (the app and the command-line tool), test, build, or other platforms.

The write mode reads the Containerfile, the workflows, the tests, Cargo.lock, the Swift packages,
and the fonts. It also reads the Alpine package index of the pinned Alpine release, because the
build of the image installs the newest package of that release.

The check mode asks these services:
    api.osv.dev          known vulnerabilities of the Rust crates and the Alpine packages
    index.crates.io      the newest version of each direct crate and each vendored C library
    hub.docker.com       the newest tags of the container images
    api.github.com       the newest release of each GitHub Action
It sends only the names and versions of public packages.
"""

import io
import json
import re
import struct
import subprocess
import sys
import tarfile
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs" / "dependencies.md"
CONTAINERFILE = ROOT / "server" / "Containerfile"
SERVER_TARGET = "aarch64-unknown-linux-musl"
CLIENT_TARGET = "aarch64-apple-darwin"
CLIENT_MEMBERS = {"chaoz-ffi", "chaoz-cli"}
SERVER_MEMBERS = {"chaoz-server"}
# Crates that carry C code into the binaries, with the library that each carries.
VENDORED = {
    "libsqlite3-sys": "SQLite",
    "sqlcipher-src": "SQLCipher",
    "openssl-src": "OpenSSL",
}
USER_AGENT = "chaoz-deps-check"


def get(url, data=None, headers=None):
    req = urllib.request.Request(url, data=data, headers={"User-Agent": USER_AGENT, **(headers or {})})
    with urllib.request.urlopen(req, timeout=30) as r:
        return r.read()


def get_json(url, body=None):
    data = json.dumps(body).encode() if body is not None else None
    return json.loads(get(url, data, {"Content-Type": "application/json"} if data else None))


# ---- sources ----------------------------------------------------------------------------------

def containerfile():
    """The images and Alpine packages of the Containerfile."""
    text = CONTAINERFILE.read_text()
    images = re.findall(r"^FROM\s+(\S+)", text, re.M)
    apk = []
    for m in re.finditer(r"apk add\s+(.*)", text):
        apk += [w for w in m.group(1).split() if not w.startswith("-")]
    return images, apk


def alpine_release(images):
    for image in images:
        m = re.search(r"alpine(\d+\.\d+)", image)
        if m:
            return m.group(1)
    return None


def apk_versions(release, names):
    """The newest version of each package in the index of the release, for aarch64."""
    found = {}
    for repo in ("main", "community"):
        url = f"https://dl-cdn.alpinelinux.org/alpine/v{release}/{repo}/aarch64/APKINDEX.tar.gz"
        try:
            raw = get(url)
        except OSError as e:
            print(f"warning: {url}: {e}", file=sys.stderr)
            continue
        with tarfile.open(fileobj=io.BytesIO(raw)) as t:
            index = t.extractfile("APKINDEX").read().decode()
        for block in index.split("\n\n"):
            fields = dict(line.split(":", 1) for line in block.splitlines() if ":" in line[:2])
            if fields.get("P") in names and fields.get("P") not in found:
                found[fields["P"]] = fields["V"]
    return found


def test_images():
    out = []
    for f in sorted((ROOT / "server" / "tests").glob("*.rs")):
        for m in re.finditer(r'const IMAGE: &str = "([^"]+)"', f.read_text()):
            out.append((m.group(1), f.relative_to(ROOT).as_posix()))
    return out


def workflows():
    """The actions and runners of each workflow."""
    actions, runners = {}, {}
    for f in sorted((ROOT / ".github" / "workflows").glob("*.yml")):
        name = f.relative_to(ROOT).as_posix()
        text = f.read_text()
        for m in re.finditer(r"uses:\s*([\w.-]+/[\w.-]+)@(\S+)", text):
            actions.setdefault((m.group(1), m.group(2)), set()).add(name)
        for m in re.finditer(r"runs-on:\s*(\S+)", text):
            runners.setdefault(m.group(1), set()).add(name)
    return actions, runners


def swift_packages():
    out = []
    for p in sorted((ROOT / "app").glob("*/Package.swift")):
        text = p.read_text()
        tools = re.search(r"swift-tools-version:\s*([\d.]+)", text)
        macos = re.search(r'\.macOS\("([\d.]+)"\)', text)
        urls = re.findall(r'\.package\(url:\s*"([^"]+)"', text)
        out.append((p.parent.name, tools and tools.group(1), macos and macos.group(1), urls))
    return out


def font_version(path):
    """The version string of an OpenType font: name ID 5 of the name table."""
    data = path.read_bytes()
    count = struct.unpack(">H", data[4:6])[0]
    for i in range(count):
        tag, _, offset, _ = struct.unpack(">4sIII", data[12 + 16 * i: 28 + 16 * i])
        if tag != b"name":
            continue
        _, n, strings = struct.unpack(">HHH", data[offset: offset + 6])
        for j in range(n):
            pid, eid, _, nid, length, off = struct.unpack(">HHHHHH", data[offset + 6 + 12 * j: offset + 18 + 12 * j])
            if nid == 5:
                raw = data[offset + strings + off: offset + strings + off + length]
                return raw.decode("utf-16-be") if pid in (0, 3) else raw.decode("latin-1")
    return "unknown"


def fonts():
    families = {}
    for f in sorted((ROOT / "app" / "Chaoz" / "Resources" / "Fonts").glob("*.[ot]tf")):
        family = f.stem.split("-")[0]
        families.setdefault(family, (font_version(f), []))[1].append(f.stem.split("-", 1)[-1])
    return families


def tree(packages, target, edges):
    """The crates that cargo tree resolves for the packages, with the features of those packages only."""
    args = ["cargo", "tree", "--locked", "--target", target, "-e", edges, "--prefix", "none", "--format", "{p}"]
    for p in packages:
        args += ["-p", p]
    out = subprocess.run(args, cwd=ROOT, check=True, capture_output=True, text=True).stdout
    found = set()
    for line in out.splitlines():
        m = re.match(r"(\S+) v(\S+)( \(([^)]*)\))?", line)
        if m and not (m.group(4) or "").startswith("/"):
            found.add((m.group(1), m.group(2)))
    return found


def crates():
    """Each crate of Cargo.lock with its uses, the members that name it directly, and its license."""
    meta = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked"],
        cwd=ROOT, check=True, capture_output=True, text=True,
    ).stdout)
    members = set(meta["workspace_members"])
    by_id = {p["id"]: p for p in meta["packages"]}
    info = {(p["name"], p["version"]): p.get("license") or "" for p in meta["packages"] if p["id"] not in members}
    direct = {}
    for n in meta["resolve"]["nodes"]:
        if n["id"] in members:
            for d in n["deps"]:
                if d["pkg"] not in members:
                    q = by_id[d["pkg"]]
                    direct.setdefault((q["name"], q["version"]), set()).add(by_id[n["id"]]["name"])
    server = tree(sorted(SERVER_MEMBERS), SERVER_TARGET, "normal,build")
    client = tree(sorted(CLIENT_MEMBERS), CLIENT_TARGET, "normal,build")
    every = set()
    names = sorted(by_id[m]["name"] for m in members)
    for target in (SERVER_TARGET, CLIENT_TARGET):
        every |= tree(names, target, "normal,build,dev")
    out = {}
    for key, lic in info.items():
        roles = [r for r, s_ in (("server", server), ("client", client)) if key in s_]
        if not roles:
            roles = ["test"] if key in every else ["other platforms"]
        out[key] = (roles, sorted(direct.get(key, ())), lic)
    return out




def npm_packages():
    """The npm packages that web/app names directly, and the count of all packages of its lock file."""
    lock = json.loads((ROOT / "web" / "app" / "package-lock.json").read_text())
    root = lock["packages"][""]
    roles = {"svelte": "web client"}
    direct = []
    for group in ("dependencies", "devDependencies"):
        for name in sorted(root.get(group, {})):
            # A package of the group dependencies is in the files of the client.
            role = "web client" if group == "dependencies" else roles.get(name, "test" if name == "playwright" else "build")
            direct.append((name, lock["packages"][f"node_modules/{name}"]["version"], role))
    return direct, len(lock["packages"]) - 1


def web_crates(all_crates):
    """The crates of the lock file of the web core that Cargo.lock does not have, and the count of all."""
    text = (ROOT / "web" / "app" / "core" / "Cargo.lock").read_text()
    found = re.findall(r'\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"\nsource = ', text)
    return sorted(c for c in set(found) if c not in all_crates), len(set(found))


def vendored_versions(crate_list):
    """The C library version that each vendored crate carries."""
    out = {}
    for (name, version) in crate_list:
        if name not in VENDORED:
            continue
        lib = VENDORED[name]
        if name == "openssl-src":
            out[lib] = (version.split("+", 1)[-1], name, version)
        elif name == "sqlcipher-src":
            m = re.search(r"sqlcipher-([\d.]+)-sqlite-([\d.]+)", version)
            out[lib] = (f"{m.group(1)} (SQLite {m.group(2)})" if m else version, name, version)
        elif name == "libsqlite3-sys":
            home = Path.home() / ".cargo" / "registry" / "src"
            hdr = next(home.glob(f"*/libsqlite3-sys-{version}/sqlite3/sqlite3.h"), None)
            m = hdr and re.search(r'#define SQLITE_VERSION\s+"([\d.]+)"', hdr.read_text(errors="replace"))
            out[lib] = (m.group(1) if m else "unknown", name, version)
    return out


# ---- write ------------------------------------------------------------------------------------

def write():
    images, apk = containerfile()
    release = alpine_release(images)
    apkv = apk_versions(release, set(apk)) if release else {}
    actions, runners = workflows()
    all_crates = crates()
    vendored = vendored_versions(all_crates)
    rust_image = next((i for i in images if i.startswith("rust:")), "")
    rust_version = re.match(r"rust:([\d.]+)", rust_image)
    used = {}
    for (name, version), (roles, _, _) in all_crates.items():
        if name in VENDORED:
            used[VENDORED[name]] = roles

    lines = []
    w = lines.append
    w("# chaoz dependencies - the registry of all images, libraries, and tools")
    w("")
    w("## BLUF")
    w("")
    w("This file lists each container image, Alpine package, vendored C library, toolchain, GitHub Action, font, and Rust crate of chaoz.")
    w("Each entry has its version and the parts that use it: server, client, test, or build.")
    w("`scripts/deps.py` writes this file, so do not edit it by hand.")
    w("Run `scripts/deps.py check` to find newer versions and known vulnerabilities.")
    w("")
    w("## Description")
    w("")
    w("The parts that use a dependency:")
    w("")
    w("- Server: the image of `chaoz-server`.")
    w("- Client: the macOS app and the command-line tool.")
    w("- Test: the tests and the benchmarks only.")
    w("- Build: a tool that builds or publishes chaoz, which no binary contains.")
    w("- Other platforms: a crate of Cargo.lock for a target that chaoz does not build, for example Windows.")
    w("")
    w("After each change of a pinned version, run `scripts/deps.py` and commit this file with the change.")
    w("The pinned versions are in `server/Containerfile`, `Cargo.lock`, `.github/workflows/`, `server/tests/`, and `app/*/Package.swift`.")
    w("")
    w("## Container images")
    w("")
    w("| Image | Version | Used by | Pinned in |")
    w("|---|---|---|---|")
    for image in images:
        name, _, tag = image.partition(":")
        role = "server, runtime" if name == "scratch" else "server, build stage"
        w(f"| `{name}` | {tag or 'none, an empty image'} | {role} | `server/Containerfile` |")
    for image, path in test_images():
        name, _, tag = image.partition(":")
        w(f"| `{name}` | {tag} | test | `{path}` |")
    w("")
    w(f"## Alpine packages of the build stage")
    w("")
    w(f"The build stage installs the newest package of Alpine {release} for each name.")
    w("No package is in the image of the server.")
    w("")
    w("| Package | Version | Used by |")
    w("|---|---|---|")
    for name in apk:
        w(f"| `{name}` | {apkv.get(name, 'unknown')} | server, build stage |")
    w("")
    w("## Vendored C libraries")
    w("")
    w("A crate compiles each of these libraries into the binary.")
    w("")
    w("| Library | Version | Crate | Used by |")
    w("|---|---|---|---|")
    for lib, (version, crate, cv) in sorted(vendored.items()):
        w(f"| {lib} | {version} | `{crate}` {cv} | {', '.join(used.get(lib, []))} |")
    w("")
    w("## Toolchains")
    w("")
    w("| Tool | Version | Used by | Pinned in |")
    w("|---|---|---|---|")
    if rust_version:
        w(f"| Rust | {rust_version.group(1)} | server, build stage | `server/Containerfile` |")
    w("| Rust | stable, not pinned | client, build on GitHub | `.github/workflows/app.yml` |")
    for pkg, tools, macos, _ in swift_packages():
        w(f"| Swift tools | {tools} | client, `{pkg}` | `app/{pkg}/Package.swift` |")
    macos_versions = sorted({m for _, _, m, _ in swift_packages() if m})
    for m in macos_versions:
        w(f"| macOS SDK and minimum system | {m} | client | `app/*/Package.swift` |")
    w("")
    swift_urls = [(p, u) for p, _, _, urls in swift_packages() for u in urls]
    w("## Swift packages")
    w("")
    if swift_urls:
        w("| Package | Source | Used by |")
        w("|---|---|---|")
        for p, u in swift_urls:
            w(f"| `{p}` | {u} | client |")
    else:
        w("The Swift packages of the app use only the packages of this repository and the system frameworks.")
    w("")
    w("## GitHub Actions and runners")
    w("")
    w("| Action or runner | Version | Workflow |")
    w("|---|---|---|")
    for (name, ref), files in sorted(actions.items()):
        w(f"| `{name}` | {ref} | {', '.join(f'`{f}`' for f in sorted(files))} |")
    for name, files in sorted(runners.items()):
        w(f"| runner `{name}` | not pinned | {', '.join(f'`{f}`' for f in sorted(files))} |")
    w("")
    w("## Fonts")
    w("")
    w("| Font | Version | Styles | Used by |")
    w("|---|---|---|---|")
    for family, (version, styles) in sorted(fonts().items()):
        w(f"| {family} | {version} | {', '.join(sorted(styles))} | client, app bundle |")
    w("")
    w("## Rust crates")
    w("")
    w(f"Cargo.lock has {len(all_crates)} crates from crates.io.")
    w("A crate with a member in Direct is a dependency of that member, and each other crate comes through one.")
    w("")
    w("| Crate | Version | Used by | Direct | License |")
    w("|---|---|---|---|---|")
    for (name, version), (roles, direct, lic) in sorted(all_crates.items()):
        w(f"| `{name}` | {version} | {', '.join(roles)} | {', '.join(d.removeprefix('chaoz-') for d in direct)} | {lic.replace('|', ' or ')} |")
    w("")
    w("## Web client")
    w("")
    w("The web client (`web/app`, ADR-034) is in the image of the server as files.")
    w("`scripts/deps.py check` does not look for newer versions or vulnerabilities of this section yet.")
    w("")
    direct, all_npm = npm_packages()
    w(f"`web/app/package-lock.json` has {all_npm} npm packages. The build puts the packages with the use web client into the files of the client, with the packages that they need.")
    w("")
    w("| npm package | Version | Used by |")
    w("|---|---|---|")
    for name, version, role in direct:
        w(f"| `{name}` | {version} | {role} |")
    w("")
    web = web_crates(all_crates)
    w(f"`web/app/core/Cargo.lock` has {web[1]} crates. These are not in `Cargo.lock` of the repository with the same version:")
    w("")
    w("| Crate | Version | Used by |")
    w("|---|---|---|")
    for name, version in web[0]:
        w(f"| `{name}` | {version} | web client |")
    w("")
    w("## See also")
    w("")
    w("- [server.md](server.md)")
    w("- [principles.md](principles.md)")
    OUT.write_text("\n".join(lines) + "\n")
    print(f"wrote {OUT.relative_to(ROOT)}: {len(all_crates)} crates, {len(images)} images, {len(apk)} Alpine packages")


# ---- check ------------------------------------------------------------------------------------

def newest_crate(name):
    n = name.lower()
    path = f"{len(n)}/{n}" if len(n) <= 2 else f"3/{n[0]}/{n}" if len(n) == 3 else f"{n[:2]}/{n[2:4]}/{n}"
    best = None
    for line in get(f"https://index.crates.io/{path}").decode().splitlines():
        e = json.loads(line)
        if e.get("yanked") or "-" in e["vers"].split("+")[0]:
            continue
        best = e["vers"]
    return best


def vkey(v):
    return [int(x) if x.isdigit() else 0 for x in re.split(r"[.+-]", v.lstrip("v"))]


def newest_tag(repo, pattern):
    url = f"https://hub.docker.com/v2/repositories/{repo}/tags?page_size=100&ordering=last_updated"
    tags = [t["name"] for t in get_json(url)["results"] if re.fullmatch(pattern, t["name"])]
    return max(tags, key=vkey) if tags else None


def osv(queries):
    """The ids of the known vulnerabilities for each query, in the same order."""
    out = []
    for i in range(0, len(queries), 500):
        res = get_json("https://api.osv.dev/v1/querybatch", {"queries": queries[i:i + 500]})
        out += [[v["id"] for v in r.get("vulns", [])] for r in res["results"]]
    return out


def check():
    vulnerable = 0
    images, apk = containerfile()
    release = alpine_release(images)
    all_crates = crates()

    print("Rust crates, known vulnerabilities (OSV):")
    keys = sorted(all_crates)
    found = osv([{"package": {"ecosystem": "crates.io", "name": n}, "version": v} for n, v in keys])
    hits = [(k, ids) for k, ids in zip(keys, found) if ids]
    for (n, v), ids in hits:
        print(f"  VULNERABLE {n} {v}: {', '.join(ids)} ({', '.join(all_crates[n, v][0])})")
    vulnerable += len(hits)
    if not hits:
        print("  none")

    print("Rust crates, newer versions of direct dependencies and vendored C libraries:")
    names = sorted({(n, v) for (n, v), (_, direct, _) in all_crates.items() if direct or n in VENDORED})
    newer = 0
    for n, v in names:
        try:
            latest = newest_crate(n)
        except OSError as e:
            print(f"  {n}: {e}")
            continue
        if latest and vkey(latest) > vkey(v):
            newer += 1
            print(f"  {n} {v} -> {latest}")
    if not newer:
        print("  none")

    print(f"Alpine {release} packages, known vulnerabilities (OSV):")
    apkv = apk_versions(release, set(apk)) if release else {}
    keys = sorted(apkv.items())
    found = osv([{"package": {"ecosystem": f"Alpine:v{release}", "name": n}, "version": v} for n, v in keys]) if keys else []
    hits = [(k, ids) for k, ids in zip(keys, found) if ids]
    for (n, v), ids in hits:
        print(f"  VULNERABLE {n} {v}: {', '.join(ids)}")
    vulnerable += len(hits)
    if not hits:
        print("  none")

    print("Container images, newer tags (Docker Hub):")
    for image in images + [i for i, _ in test_images()]:
        name, _, tag = image.partition(":")
        if name == "scratch":
            continue
        repo = name if "/" in name else f"library/{name}"
        m = re.fullmatch(r"([\d.]+)-alpine([\d.]+)", tag)
        pattern = r"\d+\.\d+\.\d+-alpine\d+\.\d+" if m else r"v\d+\.\d+\.\d+" if tag.startswith("v") else r"\d+\.\d+\.\d+"
        try:
            latest = newest_tag(repo, pattern)
        except OSError as e:
            print(f"  {image}: {e}")
            continue
        state = "current" if latest == tag else f"-> {latest}"
        print(f"  {image} {state}")

    print("GitHub Actions, newest releases:")
    actions, _ = workflows()
    for (name, ref) in sorted(actions):
        if ref in ("stable", "nightly", "beta"):
            print(f"  {name}@{ref}: follows a channel, not pinned")
            continue
        try:
            latest = get_json(f"https://api.github.com/repos/{name}/releases/latest")["tag_name"]
        except OSError as e:
            print(f"  {name}@{ref}: {e}")
            continue
        major = latest.split(".")[0]
        state = "current" if major == ref else f"-> {latest}"
        print(f"  {name}@{ref} {state}")

    print("Not checked automatically: the fonts, the Swift tools, the macOS SDK, the runners, and the")
    print("C libraries apart from their crates. Compare them with docs/dependencies.md by hand.")
    return 1 if vulnerable else 0


if __name__ == "__main__":
    if sys.argv[1:] == ["check"]:
        sys.exit(check())
    if sys.argv[1:]:
        sys.exit(__doc__)
    write()
