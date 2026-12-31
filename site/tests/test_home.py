"""Tests of site/home.py, the home page of each language.

    python3 -I -m unittest discover -s site/tests
"""

import re
import sys
import tempfile
import tomllib
import unittest
from contextlib import contextmanager
from pathlib import Path

SITE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SITE))
import home  # noqa: E402

TEMPLATE = (SITE / "home" / "template.html").read_text(encoding="utf-8")


def load(lang):
    with open(SITE / "home" / "text" / f"{lang}.toml", "rb") as f:
        return tomllib.load(f)


def shape(value):
    """The keys of the texts, and how many items each list has."""
    if isinstance(value, dict):
        return {k: shape(v) for k, v in value.items()}
    if isinstance(value, list):
        return [shape(v) for v in value]
    return type(value).__name__


@contextmanager
def tempdir():
    base = Path.home() / ".cache" / "xt-dev"
    base.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=base) as d:
        yield Path(d)


class Inline(unittest.TestCase):
    def test_inline_escapes_html(self):
        self.assertEqual(home.inline('<b> & "x"', ""), "&lt;b&gt; &amp; &quot;x&quot;")

    def test_inline_marks(self):
        out = home.inline("`xy` *one* [How](howto-ssh-copy.md#tags)", "")
        self.assertIn("<code>xy</code>", out)
        self.assertIn("<em>one</em>", out)
        self.assertIn('href="howto-ssh-copy.html#tags"', out)

    def test_inline_keeps_https_links(self):
        out = home.inline("[Releases](https://github.com/andrelnfernandes/xylem/releases)", "")
        self.assertIn('href="https://github.com/andrelnfernandes/xylem/releases"', out)

    def test_inline_rejects_other_links(self):
        for target in ("javascript:alert(1)", "//evil.example", "../x.md", "http://x", "a.md\" onclick=\"x"):
            with self.assertRaises(ValueError, msg=target):
                home.inline(f"[x]({target})", "")

    def test_marks_inside_code_stay_text(self):
        self.assertEqual(home.inline("`*a* [b](c.md)`", ""), "<code>*a* [b](c.md)</code>")


class Page(unittest.TestCase):
    def test_texts_have_the_same_keys(self):
        self.assertEqual(shape(load("en")), shape(load("pt")))

    def test_every_band_has_one_short_line(self):
        # The home shows; the manual explains: one sentence a feature.
        for lang in ("en", "pt"):
            bands = load(lang)["band"]
            self.assertTrue(6 <= len(bands) <= 8, lang)
            for band in bands:
                self.assertLessEqual(len(band["text"].split()), 24, band["title"])

    def test_page_works_without_js(self):
        page = home.render(load("en"), TEMPLATE, "en")
        # The fast way first: the files of the latest release, then every way, with Cargo last.
        self.assertIn('<a class="download" href="https://github.com/andrelnfernandes/xylem/releases/latest">'
                      'Download the latest release</a>', page)
        self.assertIn('<a class="install-more" href="#install">', page)
        names = re.findall(r"<dt>(.*?)</dt>", page)
        self.assertEqual(names[0], ".deb")
        self.assertEqual(names[-1], "Cargo")
        for gif in ("demo-branch", "demo-remote", "demo-formats", "demo-sqlite", "demo-intro"):
            self.assertIn(f'href="assets/screenshots/{gif}.gif"', page)
            self.assertIn(f'src="assets/screenshots/{gif}-cover.png"', page)
        # A band with an animation: its cover, a link to the animation.
        self.assertIn('<a class="band-shot" href="assets/screenshots/demo-bigfile.gif" '
                      'data-gif="assets/screenshots/demo-bigfile.gif">'
                      '<img src="assets/screenshots/demo-bigfile-cover.png"', page)
        # A how-to animation is taller, with the line of its steps under the screen.
        self.assertIn('<img src="assets/screenshots/howto-seek-words-cover.png" width="1104" height="816"', page)
        self.assertIn('<img src="assets/screenshots/demo-bigfile-cover.png" width="1104" height="772"', page)
        # The ways to install it right after the first screen, before the features.
        self.assertLess(page.index('id="install"'), page.index('class="frame band"'))

    def test_the_video_is_local_and_loads_nothing_until_played(self):
        page = home.render(load("pt"), TEMPLATE, "pt")
        video = re.search(r"<video.*?</video>", page, re.S).group(0)
        self.assertIn('preload="none"', video)
        self.assertNotIn("autoplay", video)
        self.assertIn('poster="../assets/screenshots/video-intro-cover.png"', video)
        self.assertIn('<source src="../assets/screenshots/video-intro.mp4" type="video/mp4">', video)
        self.assertIn('<track kind="captions" srclang="en"', video)
        # Without <video>, the link to the file.
        self.assertIn('<a href="../assets/screenshots/video-intro.mp4">O Xylem em três minutos</a>', video)
        # A div: one more section would change the side of every band.
        self.assertIn('<div class="frame film">', page)

    def test_the_zoom_dialog_is_closed_and_labelled(self):
        # Closed (no `open`), so without home.js it never shows: the links open the file.
        page = home.render(load("pt"), TEMPLATE, "pt")
        self.assertIn('<dialog class="zoom" aria-label="Imagem ampliada">'
                      '<button type="button" class="zoom-close">Fechar</button>', page)
        self.assertNotRegex(page, r"<dialog[^>]*\bopen\b")

    def test_the_js_class_is_set_before_the_first_paint(self):
        # The demo shows one panel with the script and six covers without:
        # the class set by the deferred script would come after the first
        # paint, and the hero would jump.
        page = home.render(load("en"), TEMPLATE, "en")
        head = page.split("</head>")[0]
        self.assertIn('<script>document.documentElement.classList.add("js")</script>', head)
        self.assertLess(head.index('classList.add("js")'), head.index('rel="stylesheet"'))
        # Should home.js not load, the first demo still shows.
        self.assertEqual(re.findall(r'<a class="([^"]*)" id="panel-', page), ["tab active", "tab", "tab", "tab", "tab", "tab"])

    def test_nothing_from_other_sites(self):
        page = home.render(load("pt"), TEMPLATE, "pt")
        self.assertNotRegex(page, r'(src|href)="(https?:)?//(?!github\.com/andrelnfernandes/)')
        self.assertEqual(re.findall(r'<script[^>]*src="([^"]+)', page), ["../assets/home/home.js"])
        self.assertEqual(re.findall(r'<link[^>]*rel="stylesheet"[^>]*href="([^"]+)', page),
                         ["../assets/home/home.css"])

    def test_no_placeholder_left(self):
        for lang in ("en", "pt", "zh"):
            page = home.render(load("pt" if lang == "pt" else "en"), TEMPLATE, lang)
            self.assertNotIn("{{", page, lang)

    def test_language_links(self):
        en = home.render(load("en"), TEMPLATE, "en")
        self.assertIn('hreflang="pt" lang="pt" href="pt/index.html"', en)
        pt = home.render(load("pt"), TEMPLATE, "pt")
        self.assertIn('hreflang="en" lang="en" href="../index.html"', pt)
        self.assertIn('hreflang="es" lang="es" href="../es/index.html"', pt)
        self.assertRegex(pt, r'aria-current="page"[^>]*>Português')

    def test_other_languages_get_english_text_and_their_manual(self):
        es = home.render(load("en"), TEMPLATE, "es")
        self.assertIn('<html lang="en"', es)
        self.assertIn('href="manual.html"', es)
        self.assertRegex(es, r'aria-current="page"[^>]*>Español')

    def test_main_writes_every_language(self):
        with tempdir() as d:
            home.main([str(d)])
            for p in ("index.html", "pt/index.html", "zh/index.html",
                      "assets/home/home.css", "assets/home/home.js"):
                self.assertTrue((d / p).is_file(), p)
            self.assertIn('lang="pt"', (d / "pt" / "index.html").read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
