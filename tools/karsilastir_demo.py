"""Compare Python ScanIt's demo scanner (fake.DemoScanner) with Rust Scan+'s, full-bed scans
at a few resolutions and colour modes. Only the first 300 bytes of the finished picture are
hashed (as plain hex, to keep the output short); dimensions are compared in full."""

import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, r"C:\DEPO-1\FIXED\pl\Phyton\ScanIt\src")

from scanit.core.fake import DemoBackend  # noqa: E402
from scanit.core.model import ColorMode, ScanRequest  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
MODES = {ColorMode.COLOR: "color", ColorMode.GRAY: "gray"}


def cases():
    for dpi in (75, 150):
        for mode in (ColorMode.COLOR, ColorMode.GRAY):
            yield f"{dpi}\t{MODES[mode]}", dpi, mode


def python_result(dpi, mode):
    scanner = DemoBackend().open(DemoBackend().devices()[0])
    (image,) = scanner.scan(ScanRequest(dpi, mode))
    data = image.tobytes()
    return f"{image.width}x{image.height} {data[:300].hex()}"


def main():
    all_cases = list(cases())
    stdin_lines = [f"{i}\t{fields}" for i, (fields, _, _) in enumerate(all_cases, 1)]
    proc = subprocess.run(
        ["cargo", "run", "-q", "-p", "scanplus-device", "--example", "dump_demo"],
        cwd=ROOT,
        input="\n".join(stdin_lines) + "\n",
        capture_output=True,
        text=True,
        check=True,
    )
    rust_lines = proc.stdout.strip("\n").split("\n")
    if len(rust_lines) != len(all_cases):
        print(f"beklenmeyen satir sayisi: {len(rust_lines)} / {len(all_cases)} (stderr: {proc.stderr[:2000]})")
        sys.exit(1)

    diffs = []
    for i, (fields, dpi, mode) in enumerate(all_cases, 1):
        expected = python_result(dpi, mode)
        _, got = rust_lines[i - 1].split("\t", 1)
        if expected != got:
            diffs.append((i, fields, expected, got))

    if diffs:
        for i, fields, expected, got in diffs[:20]:
            print(f"FARK #{i}: {fields}\n  python: {expected}\n  rust:   {got}")
        print(f"{len(diffs)} FARK")
        sys.exit(1)
    print(f"FARK YOK ({len(all_cases)} vaka)")


if __name__ == "__main__":
    main()
