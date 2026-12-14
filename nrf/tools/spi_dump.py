"""Read-only full dump of the radio's 2 MB SPI NOR flash via the AR-5RM / UV-5RM
custom firmware's raw-read command ('D', 0x44, 64-byte physical chunks).

Only the session handshake, 'D' read frames and the final 'E' (end, radio resets)
can leave this script: send() refuses anything else.

  spi_dump.py /dev/ttyUSB0 out.bin
"""
import struct
import sys
import time
from binascii import crc_hqx

import serial

HANDSHAKE = b"PROGRAMBF-5RH"
HEADER, CMD_RAW, CMD_END, CMD_ERR, ACK = 0xA6, 0x44, 0x45, 0xEE, 0x06
CHUNK, SIZE = 64, 0x20_0000
ALLOWED = {CMD_RAW, CMD_END}


def frame(cmd, addr, data=b""):
    body = struct.pack(">BHH", cmd, addr, len(data)) + data
    return bytes([HEADER]) + body + struct.pack(">H", crc_hqx(body, 0))


def send(port, cmd, addr):
    if cmd not in ALLOWED:
        raise SystemExit(f"REFUSED to send command {cmd:#04x}")
    port.write(frame(cmd, addr))


def read_reply(port, timeout=1.0):
    deadline = time.monotonic() + timeout
    buf = bytearray()
    while time.monotonic() < deadline:
        buf += port.read(max(1, 8 + CHUNK - len(buf)))
        start = buf.find(bytes([HEADER]))
        if start < 0:
            buf.clear()
            continue
        del buf[:start]
        if len(buf) < 6:
            continue
        cmd, addr, n = struct.unpack_from(">BHH", buf, 1)
        if n > 512:
            del buf[0]
            continue
        if len(buf) < 8 + n:
            continue
        body, crc = bytes(buf[1:6 + n]), struct.unpack_from(">H", buf, 6 + n)[0]
        if crc != crc_hqx(body, 0):
            del buf[0]
            continue
        return cmd, addr, body[5:]
    return None


def open_session(port, tries=10):
    for _ in range(tries):
        port.reset_input_buffer()
        port.write(HANDSHAKE)
        deadline = time.monotonic() + 3
        while time.monotonic() < deadline:
            if port.read(1) == bytes([ACK]):
                print("session open", flush=True)
                return
        time.sleep(3)  # let a timed-out session reset the radio back to its main screen
    raise SystemExit("No ACK to handshake: is the radio on its main screen with the cable seated?")


def main():
    port_name, out = sys.argv[1], sys.argv[2]
    with serial.Serial(port_name, 115200, timeout=0.05) as port:
        open_session(port)
        data = bytearray()
        start = time.monotonic()
        reconnects = 0
        for idx in range(SIZE // CHUNK):
            for attempt in range(8):
                if attempt == 4:  # session probably timed out: wait for the reset and reopen
                    reconnects += 1
                    print(f"  reconnecting at chunk {idx} (offset {idx * CHUNK:#08x})", flush=True)
                    time.sleep(3)
                    open_session(port)
                send(port, CMD_RAW, idx)
                r = read_reply(port, 0.5)
                if r and r[0] == CMD_RAW and r[1] == idx and len(r[2]) == CHUNK:
                    data += r[2]
                    break
                if r and r[0] == CMD_ERR:
                    raise SystemExit(f"radio error {r[2].hex()} at chunk {idx}")
                port.reset_input_buffer()
            else:
                open(out + ".partial", "wb").write(data)
                raise SystemExit(f"no valid reply for chunk {idx} (offset {idx * CHUNK:#08x}); partial saved")
            if idx % 2048 == 0:
                el = time.monotonic() - start
                print(f"  {idx * CHUNK:#08x} / {SIZE:#08x}  ({el:.0f}s)", flush=True)

        open(out, "wb").write(data)
        print(f"wrote {len(data)} bytes -> {out} in {time.monotonic() - start:.0f}s, {reconnects} reconnects", flush=True)
        send(port, CMD_END, 0)  # ends the session; the radio resets
        read_reply(port, 1.0)


if __name__ == "__main__":
    main()
