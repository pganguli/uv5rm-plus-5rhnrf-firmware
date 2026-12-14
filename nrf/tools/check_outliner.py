"""Fail if the machine outliner produced a helper that can't return correctly.

  check_outliner.py NM FW.elf FW.bin

An OUTLINED_FUNCTION that makes its own call (bl/blx) overwrites LR, so it must save
LR first (push/str lr) unless it ends in a tail call. With -machine-outliner-reruns=2,
LLVM emitted helpers that `bl` another helper and then return via `bx <reg>` to a
register the call site never loaded, jumping to garbage (the radio froze in
icons::draw_outline). This check catches that pattern. Exit status 1 = unsafe image.
"""
import subprocess
import sys

from capstone import CS_ARCH_ARM, CS_MODE_THUMB, Cs

nm, elf, binf = sys.argv[1:4]
BASE = 0x08001000
image = open(binf, "rb").read()
md = Cs(CS_ARCH_ARM, CS_MODE_THUMB)
md.skipdata = True
bad, total = [], 0
for line in subprocess.run([nm, "-S", "--defined-only", elf], capture_output=True, text=True).stdout.splitlines():
    p = line.split(None, 3)
    if len(p) != 4 or p[2] not in "tT" or not p[3].startswith("OUTLINED_FUNCTION"):
        continue
    total += 1
    a, size = int(p[0], 16) & ~1, int(p[1], 16)
    ins = list(md.disasm(image[a - BASE:a - BASE + size], a))
    calls = [i for i in ins if i.mnemonic in ("bl", "blx")]
    saves_lr = any("lr" in i.op_str and i.mnemonic.startswith(("push", "str")) for i in ins)
    if calls and not saves_lr:
        bad.append(f"{p[3]} @ {a:#010x}: {calls[0].mnemonic} {calls[0].op_str} without saving lr, "
                   f"returns via '{ins[-1].mnemonic} {ins[-1].op_str}'")
for b in bad:
    print("UNSAFE OUTLINED HELPER:", b)
print(f"outliner check: {total} helpers, {len(bad)} unsafe")
sys.exit(1 if bad else 0)
