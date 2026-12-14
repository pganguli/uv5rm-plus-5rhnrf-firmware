"""Split drivers/fd6818b.rs into drivers/fd6818b/{mod,consts,<group>}.rs.

Pure move: consts go to consts.rs (made pub(super)), types and core methods stay in
mod.rs, and the rest of `impl Fd6818` is split into per-topic `impl` blocks. Method
symbol names don't change, so the result can be checked with equiv_check.py.

  split_fd6818b.py SRC_DIR   (SRC_DIR = .../firmware-source/src)
"""
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from prune_nrf_cfg import node_end, skip_ws  # noqa: E402

GROUPS = {
    "power": "init wake sleep power_rx idle rx_on tx_on state_on_prefix",
    "band": "set_gpio_bit select_band set_tx_band set_band_uhf set_band_vhf set_band_quiet "
            "set_tx_band_off set_frequency_hz correct_measured_freq_word set_wide_bandwidth",
    "audio": "set_dac_gain set_af_out apply_modulation af_response_coeffs set_af_response "
             "apply_af_calibration set_scramble",
    "tx": "pa_enable pa_off rf_off tx_single_tone_on tx_single_tone_off tx_single_tone_off_idle "
          "afsk_config_tones afsk_set_tone afsk_disable_tones afsk_set_tone1_freq afsk_enable_tone1 "
          "enter_tx_tone_state tone_reg_word apply_tx_mic_gain send_tail",
    "subaudio": "subaudio_reg_word dcs_encode write_dcs_codeword set_subaudio_tx enable_rx_subaudio "
                "tail_detected subaudio_matched set_subaudio_scan_filter detect_subaudio_raw "
                "ctcss_raw_to_tenths_hz find_standard_ctcss find_standard_dcs",
    "rx": "set_squelch_level squelch_band_offset squelch_open am_squelch_open get_rssi set_agc_fix "
          "wait_rssi_settled read_rf_gains adjust_rf_gain freq_scan_enable freq_scan_disable "
          "check_freq_scan",
    "data": "enter_dtmf_mode exit_dtmf_mode set_dtmf_digit dtmf_digit_ready read_dtmf_digit "
            "enter_fsk_mode exit_fsk_mode fsk_transmit fsk_rx_ready fsk_receive "
            "enter_mdc1200_mode exit_mdc1200_mode mdc1200_tone_tx",
}
KEEP = set("new set_xtal_adjust set_pa_calibration pa_target set_audio_calibration "
           "set_squelch_cal write_bits read_bits write_reg read_reg chip_id".split())
HEADERS = {
    "power": "Chip power states and the init sequence (stock 5RH NRF v0.14 0x08008AE8).",
    "band": "Frequency, bandwidth and the RX/TX band-switch GPIOs (stock front_end 0x08008DC0).",
    "audio": "AF output routing, volume, demodulation mode, AF filters and scrambler.",
    "tx": "PA control, TX tones / AFSK, mic gain and the squelch-tail tone.",
    "subaudio": "CTCSS / DCS encode, decode and tone scanning.",
    "rx": "Squelch, RSSI, AGC / RF gain and the frequency-scan engine.",
    "data": "DTMF, FSK and MDC1200 data modes.",
}
owner = {m: g for g, ms in GROUPS.items() for m in ms.split()}

src = pathlib.Path(sys.argv[1])
path = src / "drivers" / "fd6818b.rs"
s = path.read_text()
METHOD = re.compile(r"^    (pub(\([a-z]+\))? )?(const )?fn ([a-z_0-9]+)", re.M)
PREAMBLE = re.compile(r"^\s*(///|//|#\[)")


def preamble_start(text, line_start):
    """Walk back over doc comments / attributes / comments directly above line_start."""
    a = line_start
    while a > 0:
        pl = text.rfind("\n", 0, a - 1) + 1
        if PREAMBLE.match(text[pl:a]):
            a = pl
        else:
            break
    return a


# ---- locate the main impl block
m = re.search(r"^(#\[allow\(dead_code\)\]\n)?impl<'a> Fd6818<'a> \{\n", s, re.M)
impl_start, body_start = m.start(), m.end()
impl_end = node_end(s, skip_ws(s, s.index("impl<'a> Fd6818<'a>", impl_start)))  # after closing }
body_end = s.rindex("}", impl_start, impl_end)

# ---- split the impl body into method chunks
body = s[body_start:body_end]
starts = []
for mm in METHOD.finditer(body):
    ls = body.rfind("\n", 0, mm.start()) + 1
    starts.append((preamble_start(body, ls), mm.group(4)))
chunks = {g: [] for g in GROUPS}
kept = []
lead = body[:starts[0][0]]
for i, (a, name) in enumerate(starts):
    b = starts[i + 1][0] if i + 1 < len(starts) else len(body)
    chunk = body[a:b].rstrip() + "\n"
    if name in KEEP:
        kept.append(chunk)
    elif name in owner:
        chunks[owner[name]].append(chunk)
    else:
        sys.exit(f"method {name} has no group")
missing = set(owner) - {n for _, n in starts}
if missing:
    sys.exit(f"grouped methods not found: {missing}")

# ---- move top-level consts (with their preambles) to consts.rs
head = s[:impl_start]
tail = s[impl_end:]
CONST = re.compile(r"^(pub(\([a-z]+\))? )?const [A-Z_0-9]+", re.M)
const_spans = []
for cm in CONST.finditer(head):
    a = preamble_start(head, cm.start())
    e = node_end(head, cm.start())
    eol = head.find("\n", e)
    rest = head[e:eol].strip()
    if rest == "" or rest.startswith("//"):   # keep a same-line trailing comment with its item
        e = eol + 1
    const_spans.append((a, e))
consts_text = []
for a, e in const_spans:
    item = head[a:e]
    item = re.sub(r"^const ", "pub(super) const ", item, count=1, flags=re.M)
    consts_text.append(item)
new_head = head
for a, e in reversed(const_spans):
    new_head = new_head[:a] + new_head[e:]
new_head = re.sub(r"\n{3,}", "\n\n", new_head)

out = src / "drivers" / "fd6818b"
out.mkdir()
(out / "consts.rs").write_text(
    "//! FD6818 register addresses, bit fields, values and tables.\n"
    "//! See nrf/STOCK-PARITY.md for which values come from the stock firmware.\n\n"
    "#![allow(dead_code)]\n\n" + "".join(consts_text))
mods = "mod audio;\nmod band;\nmod consts;\nmod data;\nmod power;\nmod rx;\nmod subaudio;\nmod tx;\n\nuse consts::*;\n"
attr = "#[allow(dead_code)]\n" if m.group(1) else ""
mod_rs = (new_head.rstrip() + "\n\n" + mods + "\n" + attr + "impl<'a> Fd6818<'a> {\n" + lead
          + "\n".join(kept).rstrip() + "\n}\n" + tail)
(out / "mod.rs").write_text(mod_rs)
for g, cs in chunks.items():
    (out / f"{g}.rs").write_text(
        f"//! {HEADERS[g]}\n\nuse super::*;\n\n{attr}impl<'a> Fd6818<'a> {{\n"
        + "\n".join(cs).rstrip() + "\n}\n")
path.unlink()
print("split into:", sorted(p.name for p in out.iterdir()))
print("lines:", {p.name: p.read_text().count("\n") for p in sorted(out.iterdir())})
