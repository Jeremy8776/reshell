"""Makes links out of the folder docs work on the site: mdBook runs it over each page, see book.toml.

On GitHub a page can lead to ../skins/dock/skin.toml. The site only has the folder docs, so there such a link has to go to
GitHub. Links between pages of the site, and to files in docs that are no pages, stay as they are. The Markdown files are
not changed.
"""
import json
import posixpath
import sys
from pathlib import Path
from urllib.parse import quote, unquote

from doc_links import is_elsewhere, links

ROOT = Path(__file__).resolve().parent.parent
BOOK = "docs"
OWNER = "Jeremy8776/reshell"
PICTURES = (".png", ".jpg", ".jpeg", ".gif", ".svg")


def moved(address, page, pages):
    """The address for the site. `page` and `pages` are named from the folder docs."""
    if is_elsewhere(address) or address.startswith("#"):
        return address
    path, hash_, place = address.partition("#")
    target = posixpath.normpath(posixpath.join(BOOK, posixpath.dirname(page), unquote(path)))
    if target == f"{BOOK}/README.md":
        # The first page of the site.
        return address.replace("README.md", "index.md")
    inside = target.startswith(BOOK + "/")
    if inside and (target[len(BOOK) + 1:] in pages or not target.endswith(".md")):
        return address
    if target.lower().endswith(PICTURES):
        return f"https://raw.githubusercontent.com/{OWNER}/main/{quote(target)}"
    kind = "tree" if (ROOT / target).is_dir() else "blob"
    return f"https://github.com/{OWNER}/{kind}/main/{quote(target)}{hash_}{place}"


def rewrite(text, page, pages):
    out, done = [], 0
    for at, address in links(text):
        out += [text[done:at], moved(address, page, pages)]
        done = at + len(address)
    return "".join(out) + text[done:]


def chapters(items):
    for item in items:
        # A line or a heading between the pages is no chapter.
        if isinstance(item, dict) and "Chapter" in item:
            yield item["Chapter"]
            yield from chapters(item["Chapter"]["sub_items"])


def main():
    if sys.argv[1:2] == ["supports"]:
        return
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8")
    _, book = json.load(sys.stdin)
    # README.md is called index.md by now, so what counts is the name of the file.
    all_ = [c for c in chapters(book["items"]) if c.get("source_path")]
    pages = {c["source_path"].replace("\\", "/") for c in all_}
    for c in all_:
        c["content"] = rewrite(c["content"], c["source_path"].replace("\\", "/"), pages)
    json.dump(book, sys.stdout)


if __name__ == "__main__":
    main()
