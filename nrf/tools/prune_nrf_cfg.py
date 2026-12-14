"""Phase-1 cleanup: fold the `ar5rm-nrf` cargo feature into the source as always-on.

  #[cfg(not(feature = "ar5rm-nrf"))] <node>   -> node deleted
  #[cfg(feature = "ar5rm-nrf")] <node>        -> attribute dropped (a bare `{ ... }`
                                                 statement block is unwrapped)
  #[cfg_attr(feature = "ar5rm-nrf", X)]       -> #[X]
  cfg!(feature = "ar5rm-nrf")                 -> handled per site (see FIXUPS)

A node is: a `{...}` block, or everything up to the first `;`/`,` at bracket depth 0,
or (for items such as fn/impl/struct) up to the closing `}` of its body.
Correctness is checked by rebuilding and comparing the binary, not by this script.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(sys.argv[1]) if __name__ == "__main__" else None
NOT_ATTR = '#[cfg(not(feature = "ar5rm-nrf"))]'
YES_ATTR = '#[cfg(feature = "ar5rm-nrf")]'
CFG_ATTR = re.compile(r'#\[cfg_attr\(feature = "ar5rm-nrf", ([^\]]*)\)\]')
OPEN, CLOSE = "([{", ")]}"


def skip_ws(s, i):
    while i < len(s) and s[i] in " \t\r\n":
        i += 1
    return i


def node_end(s, i):
    """Index just past the node starting at s[i] (i = first non-ws char).

    - `{` block: up to its matching `}` (plus `else {...}` chains, plus a trailing `,`/`;`).
    - item (fn/impl/struct/enum/mod/trait): up to the `}` that closes its body, or a `;`
      at depth 0 (e.g. `struct X;`).
    - anything else (statement, field, match arm, const): up to the first `;`/`,` at
      depth 0, or just before a closing bracket of the enclosing list/block.
    """
    item = re.match(r'(pub(\([^)]*\))?\s+)?((const\s+|unsafe\s+)?(extern\s+"C"\s+)?fn|impl|struct|enum|mod|trait)\b', s[i:])
    # control-flow statements end at their closing brace, like a block
    block = s[i] == "{" or re.match(r"(if|for|while|loop|match)\b", s[i:]) is not None
    depth, j, in_str = 0, i, False
    while j < len(s):
        c = s[j]
        if in_str:
            if c == "\\":
                j += 2
                continue
            if c == '"':
                in_str = False
        elif s.startswith("//", j):
            j = s.index("\n", j)
            continue
        elif c == '"':
            in_str = True
        elif c in OPEN:
            depth += 1
        elif c in CLOSE:
            if depth == 0:
                return j
            depth -= 1
            if depth == 0 and c == "}" and (item or block):
                k = skip_ws(s, j + 1)
                if s.startswith("else", k):
                    j += 1
                    continue
                if k < len(s) and s[k] in ",;":
                    return k + 1
                return j + 1
        elif depth == 0 and c == ";":
            return j + 1
        elif depth == 0 and c == "," and not item:
            # items (fn with `where` clauses, generics) only end at their body's `}`
            return j + 1
        elif depth == 0 and not item and not block and s.startswith("=>", j):
            # match arm whose body is a block: `pat => { ... }` (comma optional)
            k = skip_ws(s, j + 2)
            if s[k] == "{":
                e = node_end(s, k)
                return e
        j += 1
    raise ValueError("unterminated node")


def remove_line_span(s, a, b):
    """Delete s[a:b] plus the leading indentation and trailing newline if whole lines."""
    la = s.rfind("\n", 0, a) + 1
    if s[la:a].strip() == "":
        a = la
    rb = s.find("\n", b)
    if rb != -1 and s[b:rb].strip() == "":
        b = rb + 1
    return s[:a] + s[b:]


def unwrap_block(s, a, b):
    """s[a:b] is `{ ... }` (optionally followed by nothing): replace with dedented body."""
    body = s[a + 1:b - 1]
    lines = body.split("\n")
    if lines and lines[0].strip() == "":
        lines = lines[1:]
    if lines and lines[-1].strip() == "":
        lines = lines[:-1]
    out = []
    for ln in lines:
        out.append(ln[4:] if ln.startswith("    ") else ln)
    return s[:a] + "\n".join(out).lstrip() + s[b:]


def process(text):
    text = CFG_ATTR.sub(lambda m: f"#[{m.group(1)}]", text)
    while NOT_ATTR in text:
        a = text.index(NOT_ATTR)
        n = skip_ws(text, a + len(NOT_ATTR))
        text = remove_line_span(text, a, node_end(text, n))
    while YES_ATTR in text:
        a = text.index(YES_ATTR)
        n = skip_ws(text, a + len(YES_ATTR))
        if text[n] == "{":
            e = node_end(text, n)
            text = unwrap_block(text, n, e)
        text = remove_line_span(text, a, a + len(YES_ATTR))
    return text


def main():
    global ROOT
    FIXUPS = [
        ("if cfg!(feature = \"ar5rm-nrf\") { 11 } else { 10 }", "11"),
        ("let am = cfg!(feature = \"ar5rm-nrf\")\n            && ", "let am = "),
    ]

    changed = []
    for path in sorted(ROOT.rglob("*.rs")):
        old = path.read_text()
        new = process(old)
        for a, b in FIXUPS:
            new = new.replace(a, b)
        if new != old:
            path.write_text(new)
            changed.append(path)
    print(f"{len(changed)} files changed")
    left = [str(p) for p in ROOT.rglob("*.rs") if "ar5rm-nrf\"" in p.read_text() and 'bench-full-power' not in p.read_text()]
    print("remaining references:", left)


if __name__ == "__main__":
    main()
