"""Checks the Markdown files: every link to a file or a heading of ours leads somewhere, and the site has every page.

    python tools/check-docs.py

It goes by the names that git knows, with capitals, because Windows does not mind them and GitHub does. It never goes online,
so links to other sites are not looked at. The exit code is 1 when something is wrong.
"""
import posixpath
import subprocess
import sys
from pathlib import Path
from urllib.parse import unquote

from doc_links import anchors, is_elsewhere, links

ROOT = Path(__file__).resolve().parent.parent
SUMMARY = "docs/SUMMARY.md"


def known():
    """Every file that git has or would take."""
    said = subprocess.run(["git", "ls-files", "-z", "-co", "--exclude-standard"], cwd=ROOT, check=True, capture_output=True)
    return {f for f in said.stdout.decode("utf-8").split("\0") if f and (ROOT / f).is_file()}


def wrong_link(page, address, files, folders, places):
    """What is wrong with it, or None. `places` gives the headings of a page."""
    path, _, place = address.partition("#")
    path, place = unquote(path), unquote(place)
    if path.startswith("/"):
        return "begins with a stroke. Write it from the folder of this page"
    target = posixpath.normpath(posixpath.join(posixpath.dirname(page), path)) if path else page
    if target.startswith(".."):
        return "leads out of the repository"
    if target not in files and target not in folders and target != ".":
        near = next((f for f in files if f.lower() == target.lower()), None)
        return f"has other capitals than {near}" if near else "leads to no file"
    if place and target.endswith(".md") and place not in places(target):
        return "leads to no heading there"
    return None


def main():
    files = known()
    folders = {str(p).replace("\\", "/") for f in files for p in Path(f).parents}
    pages = sorted(f for f in files if f.endswith(".md"))
    texts = {p: (ROOT / p).read_text(encoding="utf-8") for p in pages}
    seen = {}

    def places(page):
        return seen.setdefault(page, anchors(texts[page]))

    wrong, number = [], 0
    for page in pages:
        for at, address in links(texts[page]):
            if is_elsewhere(address):
                continue
            number += 1
            if why := wrong_link(page, address, files, folders, places):
                line = texts[page].count("\n", 0, at) + 1
                wrong.append(f"{page}:{line}: {address} {why}")
    if SUMMARY in texts:
        has = {posixpath.join("docs", a) for _, a in links(texts[SUMMARY])}
        for page in pages:
            if posixpath.dirname(page) == "docs" and page != SUMMARY and page not in has:
                wrong.append(f"{SUMMARY}: {page} is missing, so the site does not have it")
    for w in wrong:
        print(w)
    print(f"{len(pages)} pages, {number} links of our own, {len(wrong)} wrong")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
