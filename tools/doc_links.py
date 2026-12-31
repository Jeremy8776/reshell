"""What the tools for the documentation have in common: which links and headings a Markdown page has. Standard library only.

It knows what our pages use and no more: links in brackets, links in HTML, and headings that begin with #. What stands in
code is no link. Used by check-docs.py and site-links.py.
"""
import re

FENCE = re.compile(r"^( {0,3})(`{3,}|~{3,})(.*)$")
INLINE = re.compile(r"\]\(\s*<?([^)<>\s]+)>?(?:\s+\"[^\"]*\")?\s*\)")
HTML = re.compile(r"\b(?:href|src)=\"([^\"]+)\"")
HEADING = re.compile(r"^ {0,3}#{1,6}\s+(.*?)\s*#*\s*$")
NAMED = re.compile(r"\b(?:id|name)=\"([^\"]+)\"")


def without_code(text):
    """The text with a space for each letter of code, so that every place in it stays the same."""
    out, end = [], None
    for line in text.split("\n"):
        fence = FENCE.match(line)
        if end:
            if fence and fence[2].startswith(end) and not fence[3].strip():
                end = None
            line = " " * len(line)
        elif fence:
            end, line = fence[2], " " * len(line)
        out.append(line)
    blank = lambda m: re.sub(r"[^\n]", " ", m[0])
    return re.sub(r"(?<!`)(`+)(?!`)(?:(?!\n\n).)+?(?<!`)\1(?!`)", blank, "\n".join(out), flags=re.S)


def links(text):
    """Every link and picture: (where its address begins, the address)."""
    prose = without_code(text)
    found = [(m.start(1), m[1]) for kind in (INLINE, HTML) for m in kind.finditer(prose)]
    return sorted(found)


def is_elsewhere(address):
    """Whether it has a scheme, such as https:, and so is no file of ours."""
    return re.match(r"[a-zA-Z][a-zA-Z0-9+.-]*:", address) is not None


def slug(heading):
    """The name that GitHub and mdBook both give a heading."""
    plain = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", heading)
    plain = re.sub(r"<[^>]+>|\*", "", plain).lower().strip()
    return re.sub(r"\s", "-", re.sub(r"[^\w\s-]", "", plain))


def anchors(text):
    """All places in a page that a link can lead to. The second heading with the same words gets a -1, and so on."""
    found, seen, end = set(), {}, None
    for line in text.split("\n"):
        fence = FENCE.match(line)
        if end:
            end = None if fence and fence[2].startswith(end) and not fence[3].strip() else end
            continue
        if fence:
            end = fence[2]
            continue
        found.update(NAMED.findall(line))
        if heading := HEADING.match(line):
            name = slug(heading[1])
            before = seen.get(name, 0)
            seen[name] = before + 1
            found.add(f"{name}-{before}" if before else name)
    return found
