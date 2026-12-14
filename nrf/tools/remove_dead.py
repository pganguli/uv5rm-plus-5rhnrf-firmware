"""Delete items rustc reports as dead code (never used / never constructed).

  remove_dead.py CRATE_DIR DIAGNOSTICS.jsonl

Reads `cargo build --message-format=json` output, and for every dead-code warning
whose primary span is an item name (const/static/fn/method/struct/enum/type), deletes
the whole item including its doc comments and attributes. Enum variants and fields are
reported but left for manual handling. Prints what it removed.
"""
import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from prune_nrf_cfg import node_end, skip_ws  # noqa: E402

crate = pathlib.Path(sys.argv[1])
ITEM = re.compile(r"\s*(pub(\([^)]*\))?\s+)?(const fn|unsafe fn|fn|const|static|struct|enum|type)\b")
targets = {}  # file -> set of byte offsets of item names
manual = []
for line in open(sys.argv[2]):
    try:
        m = json.loads(line)
    except json.JSONDecodeError:
        continue
    msg = m.get("message") or {}
    if m.get("reason") != "compiler-message" or (msg.get("code") or {}).get("code") != "dead_code":
        continue
    text = msg["message"]
    for sp in msg["spans"]:
        if not sp["is_primary"]:
            continue
        f = crate / sp["file_name"]
        if "variant" in text or "field" in text:
            manual.append(f"{sp['file_name']}:{sp['line_start']}: {text}")
        else:
            targets.setdefault(f, set()).add(sp["byte_start"])

for f, starts in targets.items():
    s = f.read_text()
    spans = []
    for b in starts:
        ls = s.rfind("\n", 0, b) + 1
        if not ITEM.match(s[ls:b + 1] + "x"):
            manual.append(f"{f.relative_to(crate)}: not a plain item at byte {b}: {s[ls:s.find(chr(10), b)]!r}")
            continue
        start = skip_ws(s, ls)
        end = node_end(s, start)
        # pull in preceding doc comments / attributes / blank-free comment lines
        a = ls
        while True:
            pl = s.rfind("\n", 0, a - 1) + 1
            prev = s[pl:a].strip()
            if a > 0 and (prev.startswith("///") or prev.startswith("#[") or prev.startswith("//")):
                a = pl
            else:
                break
        eol = s.find("\n", end)
        if eol != -1 and s[end:eol].strip() == "":
            end = eol + 1
        spans.append((a, end, s[ls:s.find("\n", ls)].strip()))
    for a, e, desc in sorted(spans, reverse=True):
        s = s[:a] + s[e:]
        print(f"removed {f.relative_to(crate)}: {desc[:90]}")
    f.write_text(s)
for x in manual:
    print("MANUAL:", x)
