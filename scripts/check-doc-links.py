#!/usr/bin/env python3
"""Check local Markdown links in the docs (offline, stdlib only).

Scans README.md, CHANGELOG.md, CONTRIBUTING.md, ROADMAP.md, docs/**/*.md and
any *.md under schemas/, examples/, fixtures/ and deployments/; ignores
http(s)/mailto links, pure anchors and
links inside fenced code blocks. Also verifies that JSON Schema `$schema`
URLs are not checked (they are remote by design). Exit 0 when every local link
resolves to a file or directory in the repository.
"""
from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SKIP_DIRS = {".git", "target", "node_modules", "public", "bin"}
LINK = re.compile(r"!?\[[^\]]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")


def markdown_files() -> list[pathlib.Path]:
    files = []
    for name in ("README.md", "CHANGELOG.md", "CONTRIBUTING.md", "ROADMAP.md"):
        p = ROOT / name
        if p.exists():
            files.append(p)
    docs = ROOT / "docs"
    if docs.exists():
        for p in sorted(docs.rglob("*.md")):
            if not any(part in SKIP_DIRS for part in p.relative_to(ROOT).parts):
                files.append(p)
    for extra in ("schemas", "examples", "fixtures", "deployments"):
        d = ROOT / extra
        if d.exists():
            for p in sorted(d.rglob("*.md")):
                if not any(part in SKIP_DIRS for part in p.relative_to(ROOT).parts):
                    files.append(p)
    return files


def strip_fences(text: str) -> str:
    out, fenced = [], False
    for line in text.splitlines():
        if line.lstrip().startswith("```"):
            fenced = not fenced
            out.append("")
            continue
        out.append("" if fenced else line)
    return "\n".join(out)


def main() -> int:
    broken: list[str] = []
    checked = 0
    for md in markdown_files():
        text = strip_fences(md.read_text(encoding="utf-8", errors="replace"))
        base = md.parent
        for m in LINK.finditer(text):
            target = m.group(1).strip()
            if not target or target.startswith(("#", "http://", "https://", "mailto:", "tel:", "data:")):
                continue
            target = target.split("#", 1)[0].split("?", 1)[0]
            if not target:
                continue
            checked += 1
            resolved = (base / target).resolve()
            try:
                resolved.relative_to(ROOT.resolve())
            except ValueError:
                broken.append(f"{md.relative_to(ROOT)}: link escapes repo: {m.group(1)}")
                continue
            if not resolved.exists():
                broken.append(f"{md.relative_to(ROOT)}: missing target: {m.group(1)}")
    if broken:
        print(f"doc links: {checked} checked, {len(broken)} broken")
        for line in broken:
            print("  " + line)
        return 1
    print(f"doc links: {checked} checked, 0 broken in {len(markdown_files())} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
