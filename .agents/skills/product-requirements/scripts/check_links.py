#!/usr/bin/env python3
"""Check every relative Markdown link, image and #anchor in a requirements vault.

Usage: check_links.py <vault-dir>   e.g. check_links.py apps/calculator/requirements

Checks inline links and images, reference links, <img src>, and heading anchors (GitHub slugs, with -1/-2 for repeats).
Fails on a broken link, a link whose letter case differs from the file on disk, or an Obsidian wikilink/embed.
Exits 2 when the vault is missing or has no Markdown files, so a wrong path cannot pass.
"""
import re
import sys
from pathlib import Path
from urllib.parse import unquote

if len(sys.argv) != 2:
    sys.exit(__doc__)
root = Path(sys.argv[1]).resolve()
pages = sorted(root.rglob('*.md')) if root.is_dir() else []
if not pages:
    print(f'no Markdown files under {sys.argv[1]}', file=sys.stderr)
    sys.exit(2)

FENCE = re.compile(r'^ {0,3}(`{3,}|~{3,}).*?^ {0,3}\1[`~]*[ \t]*$|^ {0,3}(?:`{3,}|~{3,}).*\Z', re.S | re.M)
INLINE_CODE = re.compile(r'(`+)(?!`).+?(?<!`)\1(?!`)', re.S)
INLINE = re.compile(r'!?\[(?:[^\[\]\\]|\\.|\[[^\]]*\])*\]\(\s*(?:<([^>]*)>|([^)\s]*))(?:\s+(?:"[^"]*"|\'[^\']*\'))?\s*\)')
REFDEF = re.compile(r'^[ >]{0,6}\[[^\]]+\]:\s*(?:<([^>]*)>|(\S+))', re.M)
IMG = re.compile(r'<img\b(?:[^>"\']|"[^"]*"|\'[^\']*\')*?\ssrc\s*=\s*(?:"([^"]*)"|\'([^\']*)\'|([^\s>"\']+))', re.I)
SCHEME = re.compile(r'^(?:[a-z][a-z0-9+.-]*:|//)', re.I)


LIST_ITEM = re.compile(r'^ *(?:[-+*]|\d+[.)])[ \t]')


def strip_indented_code(text: str) -> str:
    """Drop 4-space/tab code blocks: indented lines after a blank line that are not inside a list item."""
    out, blank, in_list, in_code = [], True, False, False
    for line in text.split('\n'):
        indented = line.startswith(('    ', '\t'))
        if not line.strip():
            out.append(line); blank = True; continue
        if indented and blank and not in_list:
            in_code = True
        elif not indented:
            in_code = False
            in_list = bool(LIST_ITEM.match(line))
        blank = False
        if not in_code:
            out.append(line)
    return '\n'.join(out)


def strip_front_matter(text: str) -> str:
    return re.sub(r'\A---\n.*?\n---\n', '', text, count=1, flags=re.S)


def strip_code(text: str) -> str:
    text = FENCE.sub('', strip_front_matter(text))
    return INLINE_CODE.sub('', strip_indented_code(text))


def slug(heading: str) -> str:
    heading = re.sub(r'<[^>]+>|[*_`]|!?\[([^\]]*)\]\([^)]*\)', lambda m: m.group(1) or '', heading.lower())
    return re.sub(r' ', '-', re.sub(r'[^\w\- ]', '', heading))


cache: dict[Path, set[str]] = {}


def anchors(path: Path) -> set[str]:
    if path not in cache:
        text = FENCE.sub('', strip_front_matter(path.read_text(encoding='utf-8')))
        heads = [m.group(1).strip() for m in re.finditer(r'^ {0,3}#{1,6}[ \t]+(.+?)[ \t]*#*[ \t]*$', text, re.M)]
        heads += [m.group(1).strip() for m in re.finditer(r'^([^\n]+)\n(?:=+|-+)[ \t]*$', text, re.M)]
        seen: dict[str, int] = {}
        found: set[str] = set()
        for h in heads:
            base = s = slug(h)
            n = seen.get(base, 0)
            while s in found:
                n += 1
                s = f'{base}-{n}'
            seen[base] = n
            found.add(s)
        cache[path] = found
    return cache[path]


def exact_case(path: Path) -> bool:
    """True when every part of path under the vault root matches the case on disk."""
    try:
        rel = path.resolve().relative_to(root)
    except ValueError:
        return True
    cur = root
    for part in rel.parts:
        if part not in {p.name for p in cur.iterdir()}:
            return False
        cur = cur / part
    return True


bad = []
for page in pages:
    name = page.relative_to(root)
    text = strip_code(page.read_text(encoding='utf-8'))
    for m in re.finditer(r'\[\[.+?\]\]', text):
        bad.append(f'{name}: wikilink or embed {m.group(0)} (use a relative link)')
    targets = [next(g for g in m.groups() if g is not None) for pat in (INLINE, REFDEF, IMG) for m in pat.finditer(text)]
    for target in targets:
        if not target or SCHEME.match(target):
            continue
        path, _, frag = target.partition('#')
        path = unquote(path)
        dest = (page.parent / path).resolve() if path and not path.startswith('/') else (root / path.lstrip('/') if path else page)
        if not dest.exists():
            bad.append(f'{name}: {target} does not exist')
        elif not exact_case(dest):
            bad.append(f'{name}: {target} differs in letter case from the file on disk')
        elif frag and dest.suffix == '.md' and unquote(frag).lower() not in anchors(dest):
            bad.append(f'{name}: {target} has no such heading')
print('\n'.join(bad) or f'all links resolve in {len(pages)} pages')
sys.exit(1 if bad else 0)
