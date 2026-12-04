"""Tests of site/check_links.py: every link inside the built site leads to a
file there, and every #anchor to an id of that file."""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_links  # noqa: E402


class CheckLinks(unittest.TestCase):
    def site(self, files):
        base = Path.home() / ".cache" / "xt-dev"
        base.mkdir(parents=True, exist_ok=True)
        tmp = tempfile.TemporaryDirectory(dir=base)
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        for name, text in files.items():
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text(text, encoding="utf-8")
        return root

    def test_good_links_pass(self):
        d = self.site({
            "a.html": '<a href="b.html#x">b</a><a href="dir/">d</a><img src="dir/i.png"><a href="#top" id="top">t</a>',
            "b.html": '<h2 id="x">x</h2>',
            "dir/index.html": '<a href="../a.html">a</a>',
            "dir/i.png": "",
        })
        self.assertEqual(check_links.check(d), [])

    def test_missing_file(self):
        d = self.site({"a.html": '<a href="c.html">c</a>'})
        self.assertEqual(check_links.check(d), ["a.html: c.html: no such file"])

    def test_missing_anchor(self):
        d = self.site({"a.html": '<a href="b.html#y">b</a>', "b.html": '<p id="x">x</p>'})
        self.assertEqual(check_links.check(d), ["a.html: b.html#y: no such anchor"])

    def test_missing_anchor_on_the_same_page(self):
        d = self.site({"a.html": '<a href="#y">y</a><p id="x">x</p>'})
        self.assertEqual(check_links.check(d), ["a.html: #y: no such anchor"])

    def test_external_links_are_not_followed(self):
        d = self.site({
            "a.html": '<a href="https://example.org/x.html">e</a><script src="//cdn.example/x.js"></script>'
            '<a href="mailto:someone@example.org">m</a><a href="#">top</a>',
        })
        self.assertEqual(check_links.check(d), [])

    def test_links_of_pages_in_folders_are_relative_to_them(self):
        d = self.site({"pt/a.html": '<a href="../b.html">b</a><a href="c.html">c</a>', "b.html": ""})
        self.assertEqual(check_links.check(d), ["pt/a.html: c.html: no such file"])

    def test_addresses_from_the_root_of_the_site(self):
        # The site is served under /xylem/; mdBook's 404 page links there
        # and sets <base>, since it is shown at any address.
        d = self.site({
            "pt/404.html": '<base href="/xylem/pt/"><a href="/xylem/">home</a><a href="a.html">a</a>'
            '<a href="/xylem/b.html">b</a><a href="/elsewhere/">x</a>',
            "index.html": "",
            "pt/a.html": "",
        })
        self.assertEqual(
            check_links.check(d),
            ["pt/404.html: /xylem/b.html: no such file", "pt/404.html: /elsewhere/: no such file"],
        )


if __name__ == "__main__":
    unittest.main()
