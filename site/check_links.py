"""Checks the links of the built website.

    python3 -I site/check_links.py SITE

Every href and src of every page of SITE that stays inside the site (no
scheme, not starting with //) must lead to a file there (a folder to its
index.html; an address from the root, to one under /xylem/, where the site
is served; a relative one, from the page's <base> if it has one), and every #anchor to an id of that page. Prints each broken
link as "PAGE: LINK: no such file" or "PAGE: LINK: no such anchor" and exits
with 1 if there is any. Run by site/build.sh, last.
"""

import re
import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote

SCHEME = re.compile(r"[A-Za-z][A-Za-z0-9+.-]*:")
# Where the site is served (book.URL).
ROOT = "/xylem/"


class Page(HTMLParser):
    """The links and the ids of one page."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.links, self.ids, self.base = [], set(), None

    def handle_starttag(self, tag, attrs):
        if tag == "base":
            self.base = dict(attrs).get("href")
            return
        for name, value in attrs:
            if name == "id" and value:
                self.ids.add(value)
            elif name in ("href", "src") and value:
                self.links.append(value)


def parse(path, cache):
    if path not in cache:
        page = Page()
        page.feed(path.read_text(encoding="utf-8", errors="replace"))
        cache[path] = page
    return cache[path]


def resolve(site, path, base, target):
    """The file a link leads to, or None if it leaves the site."""
    if not target:
        return path
    if not target.startswith("/") and base and base.startswith("/"):
        target = base + target
    if target.startswith("/"):
        if not target.startswith(ROOT):
            return None
        return site / target[len(ROOT):]
    return path.parent / target


def check(site: Path) -> list[str]:
    site = Path(site)
    cache, errors = {}, []
    for path in sorted(site.rglob("*.html")):
        page = parse(path, cache)
        for link in page.links:
            if SCHEME.match(link) or link.startswith("//") or link == "#":
                continue
            target, _, anchor = link.split("?")[0].partition("#")
            dest = resolve(site, path, page.base, unquote(target))
            if dest is not None and dest.is_dir():
                dest = dest / "index.html"
            name = path.relative_to(site).as_posix()
            if dest is None or not dest.is_file():
                errors.append(f"{name}: {link}: no such file")
            elif anchor and dest.suffix == ".html" and unquote(anchor) not in parse(dest, cache).ids:
                errors.append(f"{name}: {link}: no such anchor")
    return errors


def main(argv):
    errors = check(Path(argv[0]))
    for error in errors:
        print(error)
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
