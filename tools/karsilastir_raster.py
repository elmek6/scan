"""Compare Python ScanIt and Rust Scan+ picture processing (scanplus-raster).

Images are never sent over the pipe: both sides build the same picture from the case's own
numbers (a deterministic gradient, or a dark block on light paper), then each side hashes its
own result with SHA-256 and the two hex strings are compared.

GaussianBlur, UnsharpMask, the bicubic `angled()` and LANCZOS resize are not covered here:
Rust uses a true separable Gaussian / bicubic / Lanczos convolution, not Pillow's box-blur
approximation of the same filters, so pixels are close but not identical by design (see
ASAMALAR.md > Bilinen sapmalar). Everything else (colour conversion, invert, balance, levels,
brightness/contrast/gamma, threshold, whole-turn rotation, auto-crop, the demo sheet) must match
exactly.
"""

import hashlib
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, r"C:\DEPO-1\FIXED\pl\Phyton\ScanIt\src")

import numpy as np  # noqa: E402
from PIL import Image  # noqa: E402

from scanit.core.model import ColorMode, Rect  # noqa: E402
from scanit.core.process import Adjustments, ColorBalance, Rotation, apply  # noqa: E402
from scanit.core.session import auto_crop  # noqa: E402
from scanit.core.fake import render_sheet  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]

MODES = {ColorMode.COLOR: "color", ColorMode.GRAY: "gray", ColorMode.BLACK_WHITE: "bw"}
ROTATIONS = {Rotation.NONE: "none", Rotation.RIGHT: "right", Rotation.HALF: "half", Rotation.LEFT: "left"}
BALANCES = {ColorBalance.NONE: "none", ColorBalance.NEUTRAL: "neutral", ColorBalance.WHITE: "white"}


def gradient(w, h, seed):
    arr = np.empty((h, w, 3), np.uint8)
    xs = np.arange(w)
    ys = np.arange(h)
    for c in range(3):
        arr[:, :, c] = (xs[None, :] * 7 + ys[:, None] * 13 + c * 29 + seed) % 256
    return Image.fromarray(arr, "RGB")


def dark_block(w, h, bx, by, bw, bh):
    im = Image.new("RGB", (w, h), (250, 250, 250))
    im.paste((40, 40, 40), (bx, by, min(bx + bw, w), min(by + bh, h)))
    return im


def hash_of(im):
    tag = im.mode
    return f"{im.width}x{im.height} {tag} {hashlib.sha256(im.tobytes()).hexdigest()}"


def cases():
    seeds = (0, 7, 200)
    sizes = ((40, 20), (17, 31))
    for w, h in sizes:
        for seed in seeds:
            for rotation in Rotation:
                yield f"ROTATE\t{w}\t{h}\t{seed}\t{ROTATIONS[rotation]}", None

    combos = [
        # mode, invert, balance, brightness, contrast, gamma, threshold, rotation, mirror, auto_levels, black_clip, white_clip
        (ColorMode.COLOR, 0, ColorBalance.NONE, 0, 0, 1.0, 128, Rotation.NONE, 0, 0, 0.5, 0.5),
        (ColorMode.GRAY, 0, ColorBalance.NONE, 0, 0, 1.0, 128, Rotation.NONE, 0, 0, 0.5, 0.5),
        (ColorMode.BLACK_WHITE, 0, ColorBalance.NONE, 0, 0, 1.0, 100, Rotation.NONE, 0, 0, 0.5, 0.5),
        (ColorMode.BLACK_WHITE, 0, ColorBalance.NONE, 0, 0, 1.0, 160, Rotation.RIGHT, 0, 0, 0.5, 0.5),
        (ColorMode.COLOR, 1, ColorBalance.NONE, 0, 0, 1.0, 128, Rotation.NONE, 0, 0, 0.5, 0.5),
        (ColorMode.COLOR, 0, ColorBalance.NEUTRAL, 0, 0, 1.0, 128, Rotation.NONE, 0, 0, 0.5, 0.5),
        (ColorMode.COLOR, 0, ColorBalance.WHITE, 0, 0, 1.0, 128, Rotation.NONE, 0, 0, 2.0, 1.0),
        (ColorMode.COLOR, 0, ColorBalance.NONE, 40, 0, 1.0, 128, Rotation.NONE, 0, 0, 0.5, 0.5),
        (ColorMode.COLOR, 0, ColorBalance.NONE, 0, -30, 1.0, 128, Rotation.NONE, 0, 0, 0.5, 0.5),
        (ColorMode.COLOR, 0, ColorBalance.NONE, 0, 30, 1.0, 128, Rotation.NONE, 0, 0, 0.5, 0.5),
        (ColorMode.COLOR, 0, ColorBalance.NONE, 0, 0, 1.8, 128, Rotation.NONE, 0, 0, 0.5, 0.5),
        (ColorMode.GRAY, 0, ColorBalance.NONE, 0, 0, 1.0, 128, Rotation.NONE, 0, 1, 0.5, 0.5),
        (ColorMode.COLOR, 0, ColorBalance.NONE, 0, 0, 1.0, 128, Rotation.HALF, 1, 0, 0.5, 0.5),
        (ColorMode.COLOR, 0, ColorBalance.NONE, 0, 0, 1.0, 128, Rotation.LEFT, 0, 0, 0.5, 0.5),
    ]
    for w, h in sizes:
        for seed in seeds:
            for mode, invert, balance, b, c, g, t, rot, mirror, auto, bc, wc in combos:
                fields = (
                    f"APPLY\t{w}\t{h}\t{seed}\t{MODES[mode]}\t{invert}\t{BALANCES[balance]}\t{b}\t{c}\t{g}\t{t}"
                    f"\t{ROTATIONS[rot]}\t{mirror}\t{auto}\t{bc}\t{wc}"
                )
                yield fields, None

    for w, h, bx, by, bw, bh, dpi in (
        (100, 100, 10, 20, 30, 15, 75.0),
        (200, 150, 0, 0, 50, 50, 150.0),
        (80, 80, 70, 70, 5, 5, 75.0),
    ):
        yield f"AUTO_CROP\t{w}\t{h}\t{bx}\t{by}\t{bw}\t{bh}\t{dpi}", None
    yield "AUTO_CROP\t50\t50\t0\t0\t0\t0\t75.0", None  # no block: blank bed

    for dpi, top_row, rows in ((75, 0, 40), (75, 100, 60), (150, 0, 25)):
        yield f"RENDER_SHEET\t{dpi}\t{top_row}\t{rows}", None


def python_result(tag, fields):
    if tag == "ROTATE":
        w, h, seed, rot = int(fields[0]), int(fields[1]), int(fields[2]), fields[3]
        im = gradient(w, h, seed)
        rotation = {v: k for k, v in ROTATIONS.items()}[rot]
        out = im if rotation.transpose is None else im.transpose(rotation.transpose)
        return hash_of(out)
    if tag == "APPLY":
        w, h, seed = int(fields[0]), int(fields[1]), int(fields[2])
        im = gradient(w, h, seed)
        mode = {v: k for k, v in MODES.items()}[fields[3]]
        balance = {v: k for k, v in BALANCES.items()}[fields[5]]
        rotation = {v: k for k, v in ROTATIONS.items()}[fields[10]]
        adj = Adjustments(
            mode=mode,
            invert=fields[4] == "1",
            balance=balance,
            brightness=int(fields[6]),
            contrast=int(fields[7]),
            gamma=float(fields[8]),
            threshold=int(fields[9]),
            rotation=rotation,
            mirror=fields[11] == "1",
            auto_levels=fields[12] == "1",
            black_clip=float(fields[13]),
            white_clip=float(fields[14]),
        )
        return hash_of(apply(im, adj))
    if tag == "AUTO_CROP":
        w, h, bx, by, bw, bh, dpi = (
            int(fields[0]),
            int(fields[1]),
            int(fields[2]),
            int(fields[3]),
            int(fields[4]),
            int(fields[5]),
            float(fields[6]),
        )
        im = dark_block(w, h, bx, by, bw, bh) if bw and bh else Image.new("RGB", (w, h), (250, 250, 250))
        area = auto_crop(im, dpi)
        return "none" if area is None else f"{area.x:.6f},{area.y:.6f},{area.w:.6f},{area.h:.6f}"
    if tag == "RENDER_SHEET":
        dpi, top_row, rows = int(fields[0]), int(fields[1]), int(fields[2])
        bed = Rect(0.0, 0.0, 216.0, 297.0)
        arr = render_sheet(bed, dpi, top_row, rows)
        im = Image.fromarray(arr, "RGB")
        return hash_of(im)
    raise ValueError(f"unknown tag {tag}")


def main():
    all_cases = list(cases())
    stdin_lines = []
    for i, (fields, _) in enumerate(all_cases, 1):
        stdin_lines.append(f"{i}\t{fields}")
    proc = subprocess.run(
        ["cargo", "run", "-q", "-p", "scanplus-raster", "--example", "dump_raster"],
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
    for i, (fields, _) in enumerate(all_cases, 1):
        tag = fields.split("\t")[0]
        case_fields = fields.split("\t")[1:]
        expected = python_result(tag, case_fields)
        _, rust_result = rust_lines[i - 1].split("\t", 1)
        if expected != rust_result:
            diffs.append((i, fields, expected, rust_result))

    if diffs:
        for i, fields, expected, got in diffs[:20]:
            print(f"FARK #{i}: {fields}\n  python: {expected}\n  rust:   {got}")
        print(f"{len(diffs)} FARK")
        sys.exit(1)
    print(f"FARK YOK ({len(all_cases)} vaka)")


if __name__ == "__main__":
    main()
