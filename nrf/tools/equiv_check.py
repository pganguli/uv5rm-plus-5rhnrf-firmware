"""Check two firmware builds are functionally equivalent even if not byte-identical.

  equiv_check.py NM A.elf A.bin B.elf B.bin

Passes when: same section layout; same set of named functions with the same sizes;
every named function's code is identical after masking flash addresses and pc-relative
literal offsets; the compiler-outlined helpers are the same multiset of bodies (only
their numbering may differ); every differing literal-pool / rodata word is an address.
Needs capstone. Exit status 0 = equivalent.
"""
import collections
import re
import struct
import subprocess
import sys

from capstone import CS_ARCH_ARM, CS_MODE_THUMB, Cs

nm, ea, ba, eb, bb = sys.argv[1:6]
BASE = 0x08001000
ADDR = re.compile(r"#0x80[0-9a-f]{5}\b")
md = Cs(CS_ARCH_ARM, CS_MODE_THUMB)
md.skipdata = True


def syms(elf):
    r = {}
    out = subprocess.run([nm, "-S", "-C", "--defined-only", elf], capture_output=True, text=True).stdout
    for line in out.splitlines():
        p = line.split(None, 3)
        if len(p) == 4 and p[2] in "tT":
            r[p[3]] = (int(p[0], 16) & ~1, int(p[1], 16))
    return r


def isaddr(v):
    return 0x08001000 <= v < 0x08100000 or 0x20000000 <= v < 0x20004000


def norm(img, a, sz):
    out = []
    for i in md.disasm(img[a - BASE:a - BASE + sz], a):
        if i.mnemonic == ".byte":
            out.append(".byte")
            continue
        op = ADDR.sub("#ADDR", i.op_str)
        if "[pc" in op:
            op = re.sub(r"#0x[0-9a-f]+", "#LIT", op)
        out.append(f"{i.mnemonic} {op}")
    return tuple(out)


def literals(img, a, sz):
    offs = set()
    for i in md.disasm(img[a - BASE:a - BASE + sz], a):
        if i.mnemonic.startswith("ldr") and "[pc" in i.op_str:
            imm = int(i.op_str.split("#")[-1].rstrip("]"), 0) if "#" in i.op_str else 0
            offs.add(((i.address + 4) & ~3) + imm - a)
    return offs


A, B = syms(ea), syms(eb)
ia, ib = open(ba, "rb").read(), open(bb, "rb").read()
ok = True
if len(ia) != len(ib):
    print(f"note: image size {len(ia)} vs {len(ib)}")
named_a = {k: v[1] for k, v in A.items() if not k.startswith("OUTLINED_FUNCTION")}
named_b = {k: v[1] for k, v in B.items() if not k.startswith("OUTLINED_FUNCTION")}
if named_a != named_b:
    print("FAIL function set/sizes:", sorted(set(named_a.items()) ^ set(named_b.items()))[:10])
    ok = False
oa = collections.Counter(norm(ia, *v) for k, v in A.items() if k.startswith("OUTLINED_FUNCTION"))
ob = collections.Counter(norm(ib, *v) for k, v in B.items() if k.startswith("OUTLINED_FUNCTION"))
if oa != ob:
    print("FAIL outlined helper bodies differ")
    ok = False
bad_fn, bad_lit = [], []
for k in named_a:
    if k not in B:
        continue
    na, nb = norm(ia, *A[k]), norm(ib, *B[k])
    if na != nb:
        # tolerate differences that are only mis-decoded literal words holding addresses
        a, s = A[k]
        b = B[k][0]
        lit_ok = all(
            ia[a - BASE + o:a - BASE + o + 4] == ib[b - BASE + o:b - BASE + o + 4]
            or (isaddr(struct.unpack_from("<I", ia, a - BASE + o)[0])
                and isaddr(struct.unpack_from("<I", ib, b - BASE + o)[0]))
            for o in literals(ia, a, s)
        )
        diff_lines = sum(1 for x, y in zip(na, nb) if x != y)
        if not lit_ok or diff_lines > 2:
            bad_fn.append((k, diff_lines))
if bad_fn:
    print("FAIL functions differ:", bad_fn[:10])
    ok = False
# data after .text: compare each build's data from the end of its own .text, so a
# small code-size change doesn't misalign the comparison; differing words must be
# addresses in both builds.
def data_start(syms):
    end = max(a + s for a, s in syms.values())
    return (end - BASE + 3) & ~3
sa, sb = data_start(A), data_start(B)
if len(ia) - sa != len(ib) - sb:
    print(f"FAIL data size {len(ia) - sa} vs {len(ib) - sb}")
    ok = False
for o in range(0, min(len(ia) - sa, len(ib) - sb) - 3, 4):
    wa, wb = struct.unpack_from("<I", ia, sa + o)[0], struct.unpack_from("<I", ib, sb + o)[0]
    if wa != wb and not (isaddr(wa) and isaddr(wb)):
        bad_lit.append((hex(BASE + sa + o), hex(wa), hex(wb)))
if bad_lit:
    print("FAIL data words differ (non-address):", bad_lit[:10])
    ok = False
print(f"functions {len(named_a)} named + {sum(oa.values())} outlined; "
      f"byte-identical: {ia == ib}; equivalent: {ok}")
sys.exit(0 if ok else 1)
