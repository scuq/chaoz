#!/usr/bin/env python3
"""The text of a release in CHANGELOG.md, for the notes of a GitHub release.

Usage:
    scripts/changelog.py PART VERSION    print the section whose heading names "PART VERSION"

PART is server, core, or app. The output is empty if no heading names the version.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def section(text, part, version):
    """The lines under the first ## heading that names `part version`, up to the next ## heading."""
    name = re.compile(r"\b%s %s\b" % (re.escape(part), re.escape(version)))
    out, inside = [], False
    for line in text.splitlines():
        if line.startswith("## "):
            if inside:
                break
            inside = bool(name.search(line))
            continue
        if inside:
            out.append(line)
    return "\n".join(out).strip()


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__.strip())
    print(section((ROOT / "CHANGELOG.md").read_text(), sys.argv[1], sys.argv[2]))
