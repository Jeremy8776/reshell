"""Tells what has changed in the default skins between two versions, as Markdown for the release notes. People who made a copy of one
read there what their base has got. Python 3.11 or newer, nothing to install:

    python tools/base-changes.py v0.2.0 v0.2.1
    python tools/base-changes.py v0.2.1 HEAD packs/frosted-glass

It only asks git and prints. The last word is the folder with the skins, "skins" without it. What makes a copy harder to keep comes
first: panels, parts, states and other names that are gone, because a copy may use them.
"""
import subprocess
import sys
import tomllib

LONGEST = 70  # letters of a value
MOST = 40  # lines of one kind in one skin
# In these, the next name is one that the skin has made up.
NAMED = {"panel": "panel", "part": "part", "data": "source", "colors": "colour", "ask": "question", "windows": "arrangement"}


def git(*args):
    done = subprocess.run(["git", *args], capture_output=True)
    if done.returncode:
        sys.exit(done.stderr.decode("utf-8", "replace").strip())
    return done.stdout


def files(version, folder):
    """Name inside the folder -> the number that git has for the contents."""
    out = {}
    for line in git("ls-tree", "-r", "-z", "--full-tree", version, folder + "/").decode("utf-8").split("\0"):
        if line:
            about, name = line.split("\t", 1)
            out[name[len(folder) + 1 :]] = about.split()[2]
    return out


def flat(value, path=()):
    """Every setting with its whole name, such as ("part", "clock", "font")."""
    if not isinstance(value, dict) or not value:
        return {path: value}
    return {k: v for name, inner in value.items() for k, v in flat(inner, path + (name,)).items()}


def dotted(path):
    return ".".join(p if p.replace("_", "").replace("-", "").isalnum() else f'"{p}"' for p in path)


def code(text):
    """In backticks, whatever is in it."""
    fence = "``" if "`" in text else "`"
    return f"{fence}{text}{fence}"


def toml(value):
    if isinstance(value, bool):
        return str(value).lower()
    if isinstance(value, str):
        return '"' + value.replace("\n", "\\n") + '"'
    if isinstance(value, list):
        return "[" + ", ".join(map(toml, value)) + "]"
    if isinstance(value, dict):
        return "{ " + ", ".join(f"{k} = {toml(v)}" for k, v in value.items()) + " }" if value else "{}"
    return str(value)


def shown(value):
    text = toml(value)
    return code(text if len(text) <= LONGEST else text[:LONGEST] + "…")


def names(doc):
    """What a copy can refer to: where it is in the file -> (kind, name)."""
    out = {(group, name): (kind, name) for group, kind in NAMED.items() for name in doc.get(group, {})}
    for group in ("panel", "part"):
        for name, one in doc.get(group, {}).items():
            if isinstance(one, dict) and isinstance(one.get("when"), dict):
                out |= {(group, name, "when", state): ("state", f"{group}.{name} {state}") for state in one["when"]}
    return out


def some(lines):
    return lines[:MOST] + ([f"- and {len(lines) - MOST} more"] if len(lines) > MOST else [])


def settings(old, new):
    """The lines about two versions of a TOML file."""
    old, new = tomllib.loads(old), tomllib.loads(new)
    was, now = names(old), names(new)
    a, b = flat(old), flat(new)
    # What is in something that is gone, or that is new, needs no line of its own.
    left, came = was.keys() - now.keys(), now.keys() - was.keys()
    within = lambda path, heads: path[:2] in heads or path[:4] in heads
    # The same goes for the states of a part.
    say = lambda all_, heads: [f"- {kind} {code(name)}" for kind, name in sorted(all_[h] for h in heads if len(h) == 2 or h[:2] not in heads)]
    parts = [
        ("Gone, so look whether your copy uses them", say(was, left)),
        ("New names", say(now, came)),
        ("Settings added", [f"- {code(dotted(p))} = {shown(b[p])}" for p in sorted(b.keys() - a.keys()) if not within(p, came)]),
        ("Settings removed", [f"- {code(dotted(p))}, was {shown(a[p])}" for p in sorted(a.keys() - b.keys()) if not within(p, left)]),
        ("Settings changed", [f"- {code(dotted(p))}: {shown(a[p])} to {shown(b[p])}" for p in sorted(a.keys() & b.keys()) if a[p] != b[p]]),
    ]
    out = []
    for title, lines in parts:
        if lines:
            out += [f"{title}:", "", *some(lines), ""]
    return out or ["Only its comments and spaces.", ""]


def skins(all_files):
    """Folders with a skin.toml. The files of each, by their name in it."""
    out = {}
    for name, blob in all_files.items():
        if name.endswith("skin.toml") and (name == "skin.toml" or name.endswith("/skin.toml")):
            root = name[: -len("skin.toml")]
            out[root.rstrip("/") or "."] = {n[len(root) :]: b for n, b in all_files.items() if n.startswith(root)}
    return out


def read(blob):
    return git("cat-file", "blob", blob).decode("utf-8")


def changes(old, new):
    """The lines about one skin that is in both versions."""
    out = []
    for name in sorted(old.keys() | new.keys()):
        if old.get(name) == new.get(name) or name == "preview.png":
            continue
        if name not in new:
            out += [f"File {code(name)} is gone.", ""]
        elif name not in old:
            out += [f"File {code(name)} is new.", ""]
        elif name.endswith(".toml"):
            out += [] if name == "skin.toml" else [f"In {code(name)}:", ""]
            out += settings(read(old[name]), read(new[name]))
        else:
            out += [f"File {code(name)} is different.", ""]
    return out


def main():
    if len(sys.argv) not in (3, 4) or any(a.startswith("-") for a in sys.argv[1:]):
        sys.exit(__doc__)
    old, new = sys.argv[1:3]
    folder = (sys.argv[3] if len(sys.argv) == 4 else "skins").replace("\\", "/").strip("/")
    a, b = skins(files(old, folder)), skins(files(new, folder))
    if not a and not b:
        sys.exit(f"There is no skin in {folder}, neither in {old} nor in {new}.")
    out = ["## Changes in the skins that others are made from", ""]
    out += ["If you have made a copy of one of these, `reshell --base your-skin` shows what that means for yours. See docs/BASES.md.", ""]
    begins = len(out)
    for name in sorted(a.keys() | b.keys()):
        if name not in b:
            out += [f"### {name}", "", "It is gone. A copy goes on working, and follows nothing from now on.", ""]
        elif name not in a:
            out += [f"### {name}", "", "It is new.", ""]
        else:
            lines = changes(a[name], b[name])
            out += [f"### {name}", "", *lines] if lines else []
    if len(out) == begins:
        out = [f"No skin in {folder} has changed between {old} and {new}."]
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    print("\n".join(out).rstrip())


if __name__ == "__main__":
    main()
