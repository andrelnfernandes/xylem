"""Writes the home page of the website in each language.

    python3 -I site/home.py SITE

The home is not a page of the mdBook: it is site/home/template.html filled
with the texts of site/home/text/LANG.toml (English where a language has no
file), written over the index.html of each book (SITE/index.html and
SITE/LANG/index.html), with its style and script in SITE/assets/home/. The
texts are plain text with three marks (`code`, *emphasis*, [a link](t.md)):
everything else is escaped, and a link goes only to a topic of the manual or
to an https:// address.
"""

import html
import re
import shutil
import sys
import tomllib
from pathlib import Path

SITE = Path(__file__).resolve().parent
sys.path.insert(0, str(SITE))
from book import DESCRIPTION, LANGUAGES, URL  # noqa: E402

HOME = SITE / "home"
NAMES = {"en": "English", "pt": "Português", "es": "Español", "fr": "Français", "de": "Deutsch", "zh": "中文"}
LINK = re.compile(r"\[([^\]]+)\]\(([^)]*)\)")
EMPHASIS = re.compile(r"\*([^*]+)\*")
TOPIC = re.compile(r"([a-z0-9-]+)\.md(#[a-z0-9-]+)?")
HTTPS = re.compile(r"https://[A-Za-z0-9./_-]+")
SLOT = re.compile(r"\{\{(\w+)\}\}")


def attr(text):
    return html.escape(text, quote=True)


def link(target, base):
    """The address of a link of the texts: a topic of the manual or https."""
    if m := TOPIC.fullmatch(target):
        return f"{base}{m.group(1)}.html{m.group(2) or ''}"
    if HTTPS.fullmatch(target):
        return target
    raise ValueError(f"link not allowed: {target}")


def inline(text, base):
    """Plain text to HTML: escaped, then `code`, *emphasis* and links."""
    parts = html.escape(text, quote=True).split("`")
    out = []
    for i, part in enumerate(parts):
        if i % 2:
            out.append(f"<code>{part}</code>")
            continue
        part = LINK.sub(lambda m: f'<a href="{link(html.unescape(m.group(2)), base)}">{m.group(1)}</a>', part)
        out.append(EMPHASIS.sub(r"<em>\1</em>", part))
    return "".join(out)


def languages(lang):
    """The links to the home of each language, the current one marked."""
    items = []
    for other in LANGUAGES:
        if other == lang:
            href, current = "index.html", ' aria-current="page"'
        else:
            up = "" if lang == "en" else "../"
            href, current = up + ("index.html" if other == "en" else f"{other}/index.html"), ""
        items.append(f'<li><a hreflang="{other}" lang="{other}" href="{href}"{current}>{NAMES[other]}</a></li>')
    return "\n".join(items)


def render(texts, template, lang):
    """The home page of the book of `lang`, with the texts given."""
    assets = "assets/" if lang == "en" else "../assets/"
    shots = f"{assets}screenshots/"
    t = lambda text: inline(text, "")  # noqa: E731
    tabs, tablist = [], []
    for i, tab in enumerate(texts["tab"]):
        gif, name = attr(shots + tab["gif"] + ".gif"), attr(tab["id"])
        tablist.append(
            f'<button type="button" role="tab" id="tab-{name}" aria-controls="panel-{name}" '
            f'aria-selected="{"true" if i == 0 else "false"}" hidden>{t(tab["label"])}</button>'
        )
        tabs.append(
            f'<a class="tab{" active" if i == 0 else ""}" id="panel-{name}" role="tabpanel" aria-labelledby="tab-{name}" '
            f'href="{gif}" data-gif="{gif}"><img src="{attr(shots + tab["gif"])}-cover.png" '
            f'width="1104" height="772" alt="{attr(tab["alt"])}">'
            f'<span class="caption">{t(tab["label"])}</span></a>'
        )
    bands = []
    for band in texts["band"]:
        # A band with a `gif` shows its cover, and home.js plays the animation once
        # the band comes into view; without JS the cover is a link to it.
        if "gif" in band:
            gif = attr(shots + band["gif"] + ".gif")
            shot, link = attr(shots + band["gif"] + "-cover.png"), f'href="{gif}" data-gif="{gif}"'
        else:
            shot = attr(shots + band["shot"] + ".png")
            link = f'href="{shot}"'
        # The how-to animations are taller: a line under the screen names each step.
        height = int(band.get("height", 772))
        bands.append(
            f'<section class="frame band">\n<h2 class="frame-title">{t(band["title"])}</h2>\n'
            f'<div class="band-text"><p class="band-line">{t(band["text"])}</p>'
            f'<p class="howto">{t(band["howto"])}</p></div>\n'
            f'<a class="band-shot" {link}><img src="{shot}" width="1104" height="{height}" '
            f'loading="lazy" alt="{attr(band["alt"])}"></a>\n</section>'
        )
    values = {
        "html_lang": "pt" if lang == "pt" else "en",
        "page_title": attr(texts["page_title"]),
        "description": attr(DESCRIPTION.get(lang, DESCRIPTION["en"])),
        "url": URL if lang == "en" else f"{URL}{lang}/",
        "site_url": URL,
        "assets": assets,
        "languages": languages(lang),
        "title": t(texts["title"]),
        "lead": t(texts["lead"]),
        "platforms": t(texts["platforms"]),
        "install_more": t(texts["install_more"]),
        "tablist": "\n".join(tablist),
        "tabs": "\n".join(tabs),
        "bands": "\n".join(bands),
        "free_title": t(texts["free"]["title"]),
        "free": t(texts["free"]["text"]),
        "craft": t(texts["free"]["craft"]),
        "help": t(texts["free"]["help"]),
        "closing_title": t(texts["closing"]["title"]),
        "closing": t(texts["closing"]["text"]),
        "install_links": t(texts["install_links"]),
        "install_items": "\n".join(f"<dt>{t(i['name'])}</dt><dd>{t(i['text'])}</dd>" for i in texts["install"]),
        "footer": t(texts["footer"]),
        **{key: attr(value) for key, value in texts["nav"].items()},
    }
    return SLOT.sub(lambda m: values[m.group(1)], template)


def load(lang):
    path = HOME / "text" / f"{lang}.toml"
    with open(path if path.exists() else HOME / "text" / "en.toml", "rb") as f:
        return tomllib.load(f)


def main(argv):
    site = Path(argv[0])
    template = (HOME / "template.html").read_text(encoding="utf-8")
    for lang in LANGUAGES:
        out = site if lang == "en" else site / lang
        out.mkdir(parents=True, exist_ok=True)
        (out / "index.html").write_text(render(load(lang), template, lang), encoding="utf-8")
    (site / "assets" / "home").mkdir(parents=True, exist_ok=True)
    for name in ("home.css", "home.js"):
        shutil.copy(HOME / name, site / "assets" / "home" / name)


if __name__ == "__main__":
    main(sys.argv[1:])
