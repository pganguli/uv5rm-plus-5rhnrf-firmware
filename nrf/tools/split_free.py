"""Move named top-level functions out of a module file into topic submodules.

  split_free.py FILE.rs GROUPS.json [REQUIRE_PREFIX]

FILE.rs (not a mod.rs) becomes FILE/mod.rs plus FILE/<group>.rs; each group file gets
`use super::*;`, and mod.rs gets `mod <group>; use <group>::*;` so existing references
(e.g. a table of function pointers) keep resolving. Functions keep their visibility
scope (private -> pub(super), pub(super) -> pub(in super::super)). Everything not
listed stays in mod.rs. With REQUIRE_PREFIX, every top-level fn starting with it must
be assigned to a group. Relative `super::` paths inside moved items get one more
`super::`. Pure move otherwise: check with move_check.py.
"""
import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from prune_nrf_cfg import node_end  # noqa: E402

path, groups = pathlib.Path(sys.argv[1]), json.loads(pathlib.Path(sys.argv[2]).read_text())
prefix = sys.argv[3] if len(sys.argv) > 3 else None
owner = {f: g for g, spec in groups.items() for f in spec["fns"]}
s = path.read_text()
FN = re.compile(r'^(pub(\([^)]*\))? )?((unsafe )?(extern "C" )?fn) ([a-z_0-9]+)', re.M)
PRE = re.compile(r"^\s*(///|//|#\[)")


def preamble_start(text, ls):
    a = ls
    while a > 0:
        pl = text.rfind("\n", 0, a - 1) + 1
        line = text[pl:a]
        if PRE.match(line):
            a = pl
        elif line.strip() == "" and pl > 0:
            hl = text.rfind("\n", 0, pl - 1) + 1
            head = text[hl:pl].strip()
            if head.startswith("//") and not head.startswith("///"):
                a = hl
            else:
                break
        else:
            break
    return a


def widen(item):
    m = FN.search(item)
    vis = (m.group(1) or "").strip()
    new = {"": "pub(super) ", "pub(super)": "pub(in super::super) "}.get(vis)
    if new is None:
        return item
    return item[:m.start()] + new + item[m.start(3):]


spans, found = [], set()
for m in FN.finditer(s):
    name = m.group(6)
    found.add(name)
    if name not in owner:
        if prefix and name.startswith(prefix):
            sys.exit(f"{name} is not assigned to a group")
        continue
    a = preamble_start(s, m.start())
    e = node_end(s, m.start())
    eol = s.find("\n", e)
    if s[e:eol].strip() == "":
        e = eol + 1
    spans.append((a, e, name))
missing = set(owner) - found
if missing:
    sys.exit(f"not found: {sorted(missing)}")
moved = {g: [] for g in groups}
rest = s
for a, e, name in sorted(spans, reverse=True):
    # the item now lives one module deeper: relative `super::` paths need one more hop
    # (before widen(), so the visibility it adds isn't rewritten too)
    item = widen(re.sub(r"(?<![A-Za-z_:])super::", "super::super::", s[a:e]))
    moved[owner[name]].insert(0, item.rstrip() + "\n")
    rest = rest[:a] + rest[e:]
rest = re.sub(r"\n{3,}", "\n\n", rest)
# wire the submodules in after the last top-level `use` line
uses = list(re.finditer(r"^use [^;]*;\n", rest, re.M))
at = uses[-1].end() if uses else 0
wiring = "\n" + "".join(f"mod {g};\n" for g in sorted(groups)) + "".join(f"use {g}::*;\n" for g in sorted(groups))
outdir = path.with_suffix("")
outdir.mkdir()
(outdir / "mod.rs").write_text(rest[:at] + wiring + rest[at:])
for g, spec in groups.items():
    (outdir / f"{g}.rs").write_text(f"//! {spec['doc']}\n\nuse super::*;\n\n" + "\n".join(moved[g]))
path.unlink()
print({p.name: p.read_text().count("\n") for p in sorted(outdir.iterdir())})
