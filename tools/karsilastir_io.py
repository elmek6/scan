"""Compare Rust Scan+ saved files (scanplus-io) with what Pillow would have produced.

Rust writes each case's file to a temp directory and prints its path; this script opens that
file with Pillow and checks its pixels (and, where meaningful, its dpi) against the picture it
was asked to encode (the same deterministic gradient used in `karsilastir_raster.py`).

JPEG is lossy by design (`AGENTS.md`: Rust's JPEG bytes need not match Pillow's, only decode
close to the original) and is checked by max pixel difference, not exact equality. TIFF with a
`Bilevel` picture is written as 8-bit gray, not Pillow's packed 1-bit Group 4 (see
ASAMALAR.md > Bilinen sapmalar) and is checked the same way: decode, compare pixels.
"""

import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, r"C:\DEPO-1\FIXED\pl\Phyton\ScanIt\src")

import numpy as np  # noqa: E402
from PIL import Image  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]


def gradient_array(w, h, space, seed):
    channels = {"gray": 1, "rgb": 3, "bw": 1}[space]
    arr = np.empty((h, w, channels), np.uint16)
    xs = np.arange(w)
    ys = np.arange(h)
    for c in range(channels):
        arr[:, :, c] = (xs[None, :] * 7 + ys[:, None] * 13 + c * 29 + seed) % 256
    if space == "bw":
        return np.where(arr[:, :, 0] >= 128, 255, 0).astype(np.uint8)
    if space == "gray":
        return arr[:, :, 0]
    return arr


def cases():
    for w, h in ((9, 5), (33, 20)):
        for seed in (0, 11):
            for dpi in (75.0, 300.0):
                for space in ("gray", "rgb"):
                    yield f"PNG\t{w}\t{h}\t{seed}\t{space}\t{dpi}", "png", space, dpi
                    yield f"TIFF_NONE\t{w}\t{h}\t{seed}\t{space}\t{dpi}", "tiff", space, dpi
                    yield f"JPEG\t{w}\t{h}\t{seed}\t{space}\t{dpi}", "jpeg", space, dpi
                yield f"PNG\t{w}\t{h}\t{seed}\tbw\t{dpi}", "png", "bw", dpi
                yield f"TIFF_LZW\t{w}\t{h}\t{seed}\trgb\t{dpi}", "tiff", "rgb", dpi


def main():
    all_cases = list(cases())
    stdin_lines = [f"{i}\t{fields}" for i, (fields, *_rest) in enumerate(all_cases, 1)]
    proc = subprocess.run(
        ["cargo", "run", "-q", "-p", "scanplus-io", "--example", "dump_io"],
        cwd=ROOT,
        input="\n".join(stdin_lines) + "\n",
        capture_output=True,
        text=True,
        check=True,
    )
    lines = proc.stdout.strip("\n").split("\n")
    if len(lines) != len(all_cases):
        print(f"beklenmeyen satir sayisi: {len(lines)} / {len(all_cases)} (stderr: {proc.stderr[:2000]})")
        sys.exit(1)

    diffs = []
    for i, (fields, kind, space, dpi) in enumerate(all_cases, 1):
        parts = fields.split("\t")
        w, h, seed = int(parts[1]), int(parts[2]), int(parts[3])
        _, path = lines[i - 1].split("\t", 1)
        im = Image.open(path)
        expected = gradient_array(w, h, space, seed)
        got = np.array(im)
        if im.mode == "1":
            got = np.where(got, 255, 0).astype(np.uint8)
        if kind == "jpeg":
            if got.shape != expected.shape:
                diffs.append((i, fields, "shape", expected.shape, got.shape))
                continue
            max_diff = int(np.max(np.abs(got.astype(int) - expected.astype(int))))
            if max_diff > 60:
                diffs.append((i, fields, "max-diff", 60, max_diff))
            continue
        if got.tolist() != expected.tolist():
            diffs.append((i, fields, "pixels", "gradyan", "farkli"))
            continue
        got_dpi = im.info.get("dpi")
        if got_dpi is not None and abs(got_dpi[0] - dpi) > 1.0:
            diffs.append((i, fields, "dpi", dpi, got_dpi))

    if diffs:
        for i, fields, what, expected, got in diffs[:20]:
            print(f"FARK #{i} ({what}): {fields}\n  beklenen: {expected}\n  rust:     {got}")
        print(f"{len(diffs)} FARK")
        sys.exit(1)
    print(f"FARK YOK ({len(all_cases)} vaka)")


if __name__ == "__main__":
    main()
