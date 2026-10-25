"""Compare Python ScanIt and Rust Scan+ Canon protocol results for a generated case list.

Every case is one input line. Python runs the real ScanIt code (canon_iclass.Session and
CanonScanner) over a recording fake port; the Rust dump example answers the same lines.

Conventions both sides follow:
- numbers are decimal, byte strings are hex, "-" means no bytes;
- an error prints as "<op> err <kind>", kind is busy, toolarge, incomplete, damaged or
  "refused <status hex>". Python's ValueError from numpy means the raw data is too short
  (incomplete).
- linelen follows the inline formula in CanonScanner.scan (raw width times 3 for colour).
"""

import random
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, r"C:\DEPO-1\FIXED\pl\Phyton\ScanIt\src")

from scanit.core import canon_iclass as ic  # noqa: E402
from scanit.core.model import BackendKind, DeviceInfo  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
RNG = random.Random(20251025)
OK = b"\x06\x06"
BUSY = b"\x14\x14"
FAILED = b"\x15\x15"


class RecordingPort:
    """Stands in for the USB port: remembers what is written and answers with `reply` once."""

    def __init__(self, reply=b""):
        self.reply = reply
        self.written = []
        self.reads = []

    def write(self, data, timeout=5.0):
        self.written.append(bytes(data))

    def read(self, size, timeout=5.0):
        self.reads.append(size)
        reply, self.reply = self.reply, b""
        return reply


def hexs(data):
    return bytes(data).hex() or "-"


def bits(value):
    return struct.pack(">d", value).hex()


def kind(error):
    if isinstance(error, ic.ScannerBusy):
        return "busy"
    if isinstance(error, OverflowError):
        return "toolarge"
    if isinstance(error, ValueError):
        return "incomplete"
    text = str(error)
    if "incomplete" in text:
        return "incomplete"
    if "damaged" in text:
        return "damaged"
    found = re.search(r"status ([0-9a-f]{4})", text)
    if found:
        return f"refused {found.group(1)}"
    raise error


def rand_bytes(count):
    return bytes(RNG.randrange(256) for _ in range(count))


def expect(op, action):
    """The Python output line of `op`: its result, or its error kind."""
    try:
        return f"{op} {action()}"
    except Exception as error:  # noqa: BLE001 - every failure must map to a kind, or re-raise
        return f"{op} err {kind(error)}"


def cases_make():
    datas = (b"", bytes([1, 0, 0, 4, 0, 0, 0, 0, 0]), rand_bytes(45), rand_bytes(1), rand_bytes(200))
    for cmd in ic.Cmd:
        for data in datas:
            for answer_len in (0, 12, 1000):
                line = f"make {int(cmd)} {hexs(data)} {answer_len}"
                yield line, expect("make", lambda c=cmd, d=data, n=answer_len: hexs(ic.make_command(c, d, n)))
    line = f"make {int(ic.Cmd.STATUS)} - 70000"
    yield line, expect("make", lambda: hexs(ic.make_command(ic.Cmd.STATUS, b"", 70000)))


def answer_variants():
    for data_len in (0, 1, 12, 45):
        for _ in range(3):
            payload = rand_bytes(max(data_len - 1, 0))
            good_body = payload + bytes([ic._checksum(payload)]) if data_len else payload
            yield data_len, OK + good_body
            if data_len:
                bad = bytearray(good_body)
                bad[-1] ^= 0x01
                yield data_len, OK + bytes(bad)
                yield data_len, OK + good_body + b"\x00"
                yield data_len, OK + good_body[:-1]
    yield 12, BUSY
    yield 0, BUSY
    yield 0, FAILED
    yield 0, b"\x12\x34"
    yield 12, b"\x12\x34" + rand_bytes(12)
    yield 0, b""
    yield 4, b"\x06"
    yield 0, b"\x06"


def cases_answer():
    for data_len, answer in answer_variants():
        line = f"answer {data_len} {hexs(answer)}"

        def action(d=data_len, a=answer):
            session = ic.Session(RecordingPort(a))
            return hexs(session.exec(ic.Cmd.STATUS, b"", d))

        yield line, expect("answer", action)


def cases_param():
    for xdpi in (75, 150, 300, 600, 1200):
        for ydpi in (xdpi, 300):
            for color in (0, 1):
                x, y = RNG.randrange(0, 5000), RNG.randrange(0, 5000)
                raw_w, h = 32 * RNG.randrange(0, 300), RNG.randrange(0, 20000)
                line = f"param {xdpi} {ydpi} {x} {y} {raw_w} {h} {color}"
                yield line, expect(
                    "param",
                    lambda: hexs(ic.scan_param_block(xdpi, ydpi, x, y, raw_w, h, bool(color))),
                )


def cases_planar():
    for lines in range(0, 4):
        for width in range(0, 7):
            need = lines * width * 3
            for extra in (0, 1, 5):
                raw = rand_bytes(need + extra)
                yield f"planar {lines} {width} {hexs(raw)}", expect(
                    "planar", lambda r=raw, n=lines, w=width: hexs(_planar(r, n, w))
                )
            if need:
                raw = rand_bytes(need - 1)
                yield f"planar {lines} {width} {hexs(raw)}", expect(
                    "planar", lambda r=raw, n=lines, w=width: hexs(_planar(r, n, w))
                )


def _planar(raw, lines, width):
    import numpy as np

    return np.ascontiguousarray(ic.planar_to_rgb(raw, lines, width)).tobytes()


def cases_raw_width():
    widths = list(range(0, 100)) + [1000, 1023, 1024, 1025, 10000, 65535, 2**31]
    for width in widths:
        yield f"rawwidth {width}", f"rawwidth {(width + 31) // 32 * 32}"


def cases_line_len():
    for raw_w in (0, 32, 96, 640, 1024):
        for color in (0, 1):
            yield f"linelen {raw_w} {color}", f"linelen {raw_w * (3 if color else 1)}"


PIDS = (0x26B4, 0x26A3, 0x2684, 0x1234, 0, 0xFFFF)


def cases_model():
    for pid in PIDS:
        model = ic.MODELS.get(pid)
        if model is None:
            yield f"model {pid}", "model -"
            continue
        caps = ic.CanonScanner(DeviceInfo("x", model.name, BackendKind.USB), model).caps
        dpis = ",".join(str(d) for d in caps.resolutions)
        expected = (
            f"model {model.name}|{model.width_75}|{model.height_75}|{model.max_dpi}"
            f"|{int(model.has_adf)}|{dpis}|{bits(caps.bed_w)},{bits(caps.bed_h)}"
        )
        yield f"model {pid}", expected


def cases_max_pixels():
    for pid in PIDS:
        model = ic.MODELS.get(pid)
        for dpi in (1, 75, 150, 300, 600, 1000, 1200):
            if model is None:
                yield f"maxpx {pid} {dpi}", "maxpx -"
            else:
                w = model.width_75 * dpi // 75
                h = model.height_75 * dpi // 75
                yield f"maxpx {pid} {dpi}", f"maxpx {w} {h}"


def cases_identify():
    for vid in (ic.CANON_VID, 0x04A8, 0x1234):
        for pid in (0x26B4, 0x26A3, 0x2684, 0x1234):
            model = ic.MODELS.get(pid)
            known = vid == ic.CANON_VID and model is not None
            yield f"identify {vid} {pid}", f"identify {model.name}" if known else "identify -"


def cases_activate():
    for x in (0, 1, 4, 7, 255):
        yield f"activate {x}", expect(
            "activate", lambda v=x: hexs(_written(lambda s: s.activate(v)))
        )


def cases_select():
    for feeder in (0, 1):
        yield f"select {feeder}", expect(
            "select", lambda f=feeder: hexs(_written(lambda s: s.select_source(bool(f))))
        )


def _written(action):
    port = RecordingPort(OK)
    action(ic.Session(port))
    return port.written[0]


def cases_block_request():
    for flag in (0, 1, 4, 6, 255):
        yield f"blockreq {flag}", f"blockreq {hexs(_block_request(flag))}"


def _block_request(flag):
    port = RecordingPort(OK + bytes(6))
    ic.Session(port).request_block(flag)
    return port.written[0]


def cases_block_header():
    for length in range(0, 11):
        for status in (OK, FAILED, b"\x12\x34"):
            answer = status + rand_bytes(length)
            yield f"block {hexs(answer)}", expect(
                "block", lambda a=answer: _block_header(a)
            )


def _block_header(answer):
    info, size = ic.Session(RecordingPort(answer)).request_block(0)
    return f"{info:02x} {size}"


def cases_read_chunk():
    lefts = [0, 1, 7, 511, 512, 513, 1023, 4095, 4096, 4097, 8192, 10000, 123456]
    lefts += [RNG.randrange(0, 20000) for _ in range(10)]
    for left in lefts:
        port = RecordingPort(b"")
        ic.Session(port).read_block(left)
        size = port.reads[0] if port.reads else 0
        yield f"chunk {left}", f"chunk {size}"


def cases_last():
    for info in range(256):
        yield f"last {info}", f"last {int(bool(info & 0x38))}"


def build_cases():
    groups = (
        cases_make(),
        cases_answer(),
        cases_param(),
        cases_planar(),
        cases_raw_width(),
        cases_line_len(),
        cases_model(),
        cases_max_pixels(),
        cases_identify(),
        cases_activate(),
        cases_select(),
        cases_block_request(),
        cases_block_header(),
        cases_read_chunk(),
        cases_last(),
    )
    return [case for group in groups for case in group]


def run_rust(lines):
    cargo = shutil.which("cargo") or str(Path.home() / ".cargo" / "bin" / "cargo")
    text = "\n".join(lines) + "\n"
    done = subprocess.run(
        [cargo, "run", "-q", "-p", "scanplus-canon", "--example", "dump_canon"],
        input=text,
        capture_output=True,
        text=True,
        encoding="utf-8",
        cwd=ROOT,
    )
    if done.returncode != 0:
        print(done.stderr)
        sys.exit(1)
    return done.stdout.splitlines()


def main():
    cases = build_cases()
    inputs = [line for line, _ in cases]
    expected = [want for _, want in cases]
    got = run_rust(inputs)
    if len(got) != len(expected):
        print(f"Rust gave {len(got)} lines for {len(expected)} cases")
        sys.exit(1)
    diffs = [
        (line, want, have)
        for line, want, have in zip(inputs, expected, got)
        if want != have
    ]
    if not diffs:
        print(f"FARK YOK ({len(cases)} vaka)")
        return
    for line, want, have in diffs[:20]:
        print(f"{line}\n  python: {want}\n  rust:   {have}")
    print(f"{len(diffs)} FARK")
    sys.exit(1)


if __name__ == "__main__":
    main()
