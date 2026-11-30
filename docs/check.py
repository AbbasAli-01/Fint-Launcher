"""Small dependency-free sanity check for the static site.

Run from anywhere: python docs/check.py
"""

from html.parser import HTMLParser
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent


class PageParser(HTMLParser):
    def __init__(self):
        super().__init__()
        self.ids = set()
        self.fragments = []
        self.files = []
        self.buttons_without_type = []

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if "id" in attrs:
            self.ids.add(attrs["id"])
        if tag == "a" and attrs.get("href", "").startswith("#"):
            self.fragments.append(attrs["href"][1:])
        if tag == "button" and attrs.get("type") != "button":
            self.buttons_without_type.append(attrs.get("id", "unnamed"))
        for key in ("src", "href"):
            value = attrs.get(key, "")
            if value and not value.startswith(("#", "http:", "https:", "mailto:")):
                self.files.append(value)


def main():
    failures = []
    html = (ROOT / "index.html").read_text(encoding="utf-8")
    page = PageParser()
    page.feed(html)

    for fragment in page.fragments:
        if fragment not in page.ids:
            failures.append(f"missing anchor target #{fragment}")
    for relative in page.files:
        if not (ROOT / relative).exists():
            failures.append(f"missing local file {relative}")
    if page.buttons_without_type:
        failures.append(f"buttons without type=button: {', '.join(page.buttons_without_type)}")

    css = (ROOT / "styles.css").read_text(encoding="utf-8")
    if css.count("{") != css.count("}"):
        failures.append("unbalanced braces in styles.css")

    node = shutil.which("node")
    if node:
        result = subprocess.run([node, "--check", str(ROOT / "app.js")], capture_output=True, text=True)
        if result.returncode != 0:
            failures.append("app.js failed node --check: " + result.stderr.strip())

    for name in (
        "app.js", "styles.css",
        "assets/SpaceGrotesk.ttf", "assets/SpaceGrotesk-OFL.txt",
        "assets/VT323.ttf", "assets/VT323-OFL.txt", "assets/app-icon.jpg",
    ):
        if not (ROOT / name).exists():
            failures.append(f"missing {name}")

    if failures:
        print("FAIL")
        for failure in failures:
            print(" -", failure)
        return 1
    print("PASS: links, assets, buttons, CSS braces and JS syntax look valid.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
