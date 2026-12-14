"""Prove a refactor only *moved* Rust items: same items, same text, different files.

  move_check.py OLD_FILES... -- NEW_FILES...

Splits every file into top-level items and the items inside `impl X { }` blocks
(fns, consts, with their doc comments and attributes), normalises whitespace and
visibility (`pub(super)`/`pub(crate)` and the absence of one compare equal, since a
split needs wider visibility), and compares the two multisets. Use the binary
equivalence check for edits; use this for moves, where compiler output legitimately
reorders.
"""
import collections
import re
import sys
import pathlib

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from prune_nrf_cfg import node_end, skip_ws  # noqa: E402

ITEM = re.compile(r"^(\s*)(pub(\([^)]*\))? )?((const |unsafe )?(extern \"C\" )?fn|const|static|struct|enum|type|trait|impl|mod|use)\b", re.M)
PRE = re.compile(r"^\s*(///|//!|//|#\[|#!\[)")


def norm(t):
    t = re.sub(r"//![^\n]*", "", t)          # module docs are new headers, ignore
    t = re.sub(r"#!\[[^\]]*\]", "", t)       # inner attributes added by the split
    t = re.sub(r"\bpub\((super|crate|in [a-z_:]+)\) ", "", t)
    return " ".join(t.split())


def items(text):
    out = []
    i = 0
    while True:
        m = ITEM.search(text, i)
        if not m:
            break
        ls = m.start()
        # include preceding doc/attr lines
        a = ls
        while a > 0:
            pl = text.rfind("\n", 0, a - 1) + 1
            if PRE.match(text[pl:a]) and not text[pl:a].lstrip().startswith("//!"):
                a = pl
            else:
                break
        start = skip_ws(text, ls)
        end = node_end(text, start)
        kw = m.group(4)
        if kw == "impl":
            hdr_end = text.index("{", start)
            hdr = norm(text[start:hdr_end])
            body = text[hdr_end + 1:end - 1]
            for it in items(body):
                if not it.startswith("use "):
                    out.append(f"[{hdr}] {it}")
        elif kw in ("mod", "use"):
            pass  # module wiring is expected to change
        else:
            out.append(norm(text[a:end]))
        i = end
    return out


argv = sys.argv[1:]
sep = argv.index("--")
old = collections.Counter(x for f in argv[:sep] for x in items(pathlib.Path(f).read_text()))
new = collections.Counter(x for f in argv[sep + 1:] for x in items(pathlib.Path(f).read_text()))
only_old, only_new = old - new, new - old
for x in only_old:
    print("ONLY IN OLD:", x[:160])
for x in only_new:
    print("ONLY IN NEW:", x[:160])
print(f"items old {sum(old.values())}, new {sum(new.values())}; identical modulo moves: {not only_old and not only_new}")
sys.exit(0 if not only_old and not only_new else 1)
