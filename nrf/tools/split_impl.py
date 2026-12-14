"""Split one type's `impl` block across topic files in a new module directory.

  split_impl.py FILE.rs TYPE GROUPS.json

FILE.rs (e.g. src/device/radio.rs) becomes FILE/mod.rs plus FILE/<group>.rs. Every
item outside `impl<..> TYPE<..> { }` stays in mod.rs; methods named in GROUPS.json
({"group": {"doc": "...", "methods": [...]}}) move to that group's file inside their
own `impl` block. Methods not listed stay in mod.rs. Moved items keep exactly the
same visibility scope: private -> pub(super), pub(super) -> pub(in super::super);
pub / pub(crate) unchanged. Pure move: check it with move_check.py.
"""
import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from prune_nrf_cfg import node_end, skip_ws  # noqa: E402

path, typ, groups_file = pathlib.Path(sys.argv[1]), sys.argv[2], pathlib.Path(sys.argv[3])
groups = json.loads(groups_file.read_text())
owner = {m: g for g, spec in groups.items() for m in spec["methods"]}
s = path.read_text()

MEMBER = re.compile(r"^    (pub(\([^)]*\))? )?((const )?fn ([a-z_0-9]+)|const ([A-Z_0-9]+):)", re.M)
PRE = re.compile(r"^\s*(///|//|#\[)")


def preamble_start(text, ls):
    """Start of the doc comments / attributes above a member, plus a `// section`
    heading separated from it by a single blank line (it introduces what follows)."""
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


def widen(chunk):
    """Keep the same visibility scope one module deeper."""
    def fix(m):
        vis = m.group(1) or ""
        if vis == "":
            return "    pub(super) " + m.group(3)
        if vis.strip() == "pub(super)":
            return "    pub(in super::super) " + m.group(3)
        return m.group(0)
    return MEMBER.sub(fix, chunk, count=1)


hdr = re.search(rf"^(#\[[^\n]*\]\n)*impl(<[^>]*>)? {typ}(<[^>]*>)? \{{\n", s, re.M)
if not hdr:
    sys.exit(f"impl {typ} not found")
impl_start, body_start = hdr.start(), hdr.end()
impl_kw = s.index("impl", impl_start)
impl_end = node_end(s, impl_kw)
body_end = s.rindex("}", impl_start, impl_end)
impl_line = s[impl_kw:body_start]           # e.g. "impl<'a> Radio<'a> {\n"
attrs = s[impl_start:impl_kw]

body = s[body_start:body_end]
starts = []
for mm in MEMBER.finditer(body):
    ls = body.rfind("\n", 0, mm.start()) + 1
    starts.append((preamble_start(body, ls), mm.group(5) or mm.group(6)))
lead = body[:starts[0][0]]
kept, moved = [], {g: [] for g in groups}
for i, (a, name) in enumerate(starts):
    b = starts[i + 1][0] if i + 1 < len(starts) else len(body)
    chunk = body[a:b].rstrip() + "\n"
    if name in owner:
        moved[owner[name]].append(widen(chunk))
    else:
        kept.append(chunk)
missing = set(owner) - {n for _, n in starts}
if missing:
    sys.exit(f"methods not found in impl {typ}: {sorted(missing)}")

if path.name == "mod.rs":           # already a module dir: put topic files beside it
    outdir = path.parent
    clash = [g for g in groups if (outdir / f"{g}.rs").exists() or (outdir / g).exists()]
    if clash:
        sys.exit(f"group names clash with existing modules: {clash}")
else:
    outdir = path.with_suffix("")
    outdir.mkdir()
mods = "".join(f"mod {g};\n" for g in sorted(groups))
new_mod = (s[:impl_start].rstrip() + "\n\n" + mods + "\n" + attrs + impl_line + lead
           + "\n".join(kept).rstrip() + "\n}\n" + s[impl_end:])
(outdir / "mod.rs").write_text(new_mod)
for g, spec in groups.items():
    (outdir / f"{g}.rs").write_text(
        f"//! {spec['doc']}\n\nuse super::*;\n\n{attrs}{impl_line}"
        + "\n".join(moved[g]).rstrip() + "\n}\n")
if path.name != "mod.rs":
    path.unlink()
print({p.name: p.read_text().count("\n") for p in sorted(outdir.iterdir()) if p.suffix == ".rs" and (p.name == "mod.rs" or p.stem in groups)})
