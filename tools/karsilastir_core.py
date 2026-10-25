"""Compare Python ScanIt and Rust Scan+ core (model/rulers/process/session, image-free parts)."""

import itertools
import subprocess
import sys
from datetime import datetime
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, r"C:\DEPO-1\FIXED\pl\Phyton\ScanIt\src")

from scanit.core.model import ColorMode, Rect, dpi_text  # noqa: E402
from scanit.core.process import (  # noqa: E402
    Rotation,
    _clip_points,
    _stretch,
    angled_point,
    angled_size,
    flipped_upside_down,
    normal_angle,
    oriented,
    tone_curve,
    turn_to,
    turned_left,
    turned_right,
    unangled_point,
)
from scanit.core.rulers import Ruler, RulerKind, Turn  # noqa: E402
from scanit.core.session import ScanSettings, estimated_size, stamp_name  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]

ROTATIONS = {Rotation.NONE: "none", Rotation.RIGHT: "right", Rotation.HALF: "half", Rotation.LEFT: "left"}
TURNS = {Turn.RIGHT: "right", Turn.LEFT: "left", Turn.FLIP: "flip", Turn.FLIP_DOWN: "flipdown"}
KINDS = {RulerKind.PLAIN: "plain", RulerKind.OVERRIDE: "override", RulerKind.PERCENT: "percent"}
MODES = {ColorMode.COLOR: "color", ColorMode.GRAY: "gray", ColorMode.BLACK_WHITE: "bw"}


def num(value):
    return f"{value:.6f}"


def rect_str(r):
    return "-" if r is None else f"{num(r.x)},{num(r.y)},{num(r.w)},{num(r.h)}"


def cases():
    for x, y, w, h, dpi in itertools.product(
        (0.0, 25.4, -5.0, 10.3), (0.0, 50.8, 290.0, 12.7), (1.0, 25.4, 300.0), (12.7, 100.0, 0.4), (75, 100, 300, 600)
    ):
        r = Rect(x, y, w, h)
        yield f"RECT_PIXELS\t{num(x)}\t{num(y)}\t{num(w)}\t{num(h)}\t{dpi}", str(r.to_pixels(dpi))

    for x, y, w, h, bw, bh in itertools.product(
        (-5.0, 0.0, 10.0, 500.0), (290.0, 0.0, -20.0), (300.0, 1.0, 0.0), (20.0, 500.0), (216.0,), (297.0,)
    ):
        r = Rect(x, y, w, h).clamped(bw, bh)
        yield (
            f"RECT_CLAMP\t{num(x)}\t{num(y)}\t{num(w)}\t{num(h)}\t{num(bw)}\t{num(bh)}",
            f"{num(r.x)},{num(r.y)},{num(r.w)},{num(r.h)}",
        )

    for dpi in (300, 147.62, 150.04, 1.0, 9999.95, 0.05, 72, 600.5):
        yield f"DPI\t{num(dpi)}", dpi_text(dpi)

    for x1, y1, x2, y2, scale, kind, dpi, tw, th, turn in itertools.product(
        (0.0, 10.0, -40.0),
        (0.0, 20.0, 300.0),
        (310.0, -10.0),
        (20.0, 400.0),
        (1.0, 0.5, 2.5),
        (RulerKind.PLAIN, RulerKind.OVERRIDE, RulerKind.PERCENT),
        (300.0, 75.0),
        (400.0, 100.0),
        (100.0, 400.0),
        (Turn.RIGHT, Turn.LEFT, Turn.FLIP, Turn.FLIP_DOWN),
    ):
        ruler = Ruler(x1, y1, x2, y2, scale, kind)
        turned = ruler.turned(turn, tw, th)
        out = (
            f"{num(ruler.length_mm(dpi))}|{ruler.label}|{num(ruler.angle())}|"
            f"{num(turned.x1)},{num(turned.y1)},{num(turned.x2)},{num(turned.y2)}"
        )
        yield (
            f"RULER\t{num(x1)}\t{num(y1)}\t{num(x2)}\t{num(y2)}\t{num(scale)}\t{KINDS[kind]}"
            f"\t{num(dpi)}\t{num(tw)}\t{num(th)}\t{TURNS[turn]}",
            out,
        )

    for b, c, g in itertools.product((-100, -50, 0, 50, 100), (-100, -50, 0, 50, 100), (0.2, 1.0, 2.5, 4.0)):
        lut = tone_curve(b, c, g)
        yield f"TONE\t{b}\t{c}\t{num(g)}", ",".join(map(str, lut))

    hists = [
        [0] * 256,
        [1] * 256,
        [100 if 50 <= i <= 200 else 0 for i in range(256)],
        [i for i in range(256)],
    ]
    for hist, bp, wp in itertools.product(hists, (0.0, 0.5, 5.0, 50.0), (0.0, 0.5, 5.0, 50.0)):
        lo, hi = _clip_points(hist, bp, wp)
        yield (
            f"CLIP\t{','.join(map(str, hist))}\t{num(bp)}\t{num(wp)}",
            f"{lo},{hi}|{','.join(map(str, _stretch(lo, hi)))}",
        )

    for lo, hi in itertools.product((0, 1, 50, 128, 254), (0, 1, 128, 200, 255)):
        yield f"STRETCH\t{lo}\t{hi}", ",".join(map(str, _stretch(lo, hi)))

    for w, h, angle in itertools.product((1, 50, 200, 201), (1, 40, 100, 199), (0.0, 0.1, 12.0, 30.0, 90.0, 180.5, 359.9)):
        yield f"ANGLE_SIZE\t{w}\t{h}\t{num(angle)}", str(angled_size(w, h, angle))

    for x, y, w, h, angle in itertools.product(
        (0.0, 40.0, 150.0, 199.0), (0.0, 70.0, 100.0), (200,), (100,), (0.0, 12.0, 33.0, 90.0, -40.0)
    ):
        ap = angled_point(x, y, w, h, angle)
        up = unangled_point(x, y, w, h, angle)
        yield f"ANGLE_POINT\t{num(x)}\t{num(y)}\t{w}\t{h}\t{num(angle)}", f"{num(ap[0])},{num(ap[1])}|{num(up[0])},{num(up[1])}"

    for angle in (0.0, 1.0, 180.0, 181.0, 270.0, -190.0, 360.0, -400.0, 720.5):
        yield f"NORMAL_ANGLE\t{num(angle)}", num(normal_angle(angle))

    for line_angle, target in itertools.product((0.0, 45.0, 354.29, 180.0), (0.0, 90.0, 270.0)):
        yield f"TURN_TO\t{num(line_angle)}\t{num(target)}", num(turn_to(line_angle, target))

    for rot, mirror in itertools.product(Rotation, (False, True)):
        yield f"TURNED_RIGHT\t{ROTATIONS[rot]}\t{str(mirror).lower()}", ROTATIONS[turned_right(rot, mirror)]
        yield f"TURNED_LEFT\t{ROTATIONS[rot]}\t{str(mirror).lower()}", ROTATIONS[turned_left(rot, mirror)]
        r2, m2 = flipped_upside_down(rot, mirror)
        yield f"FLIPPED\t{ROTATIONS[rot]}\t{str(mirror).lower()}", f"{ROTATIONS[r2]},{str(m2).lower()}"
        for turn in Turn:
            r3, m3 = oriented(turn, rot, mirror)
            yield (
                f"ORIENTED\t{TURNS[turn]}\t{ROTATIONS[rot]}\t{str(mirror).lower()}",
                f"{ROTATIONS[r3]},{str(m3).lower()}",
            )

    for mode, pdpi, sdpi, crop, preview in itertools.product(
        MODES, (300, 75), (300, 600, 1200), (None, Rect(1.0, 2.0, 3.0, 4.0)), (False, True)
    ):
        settings = ScanSettings(mode=mode, preview_dpi=pdpi, scan_dpi=sdpi, crop=crop)
        req = settings.request(preview)
        yield (
            f"REQUEST\t{MODES[mode]}\t{pdpi}\t{sdpi}\t{rect_str(crop)}\t{str(preview).lower()}",
            f"{req.dpi}|{MODES[req.mode]}|{rect_str(req.area)}",
        )

    for mode, sdpi, crop, bw, bh in itertools.product(
        MODES, (100, 300, 600), (None, Rect(0.0, 0.0, 25.4, 25.4), Rect(5.0, 5.0, 50.0, 60.0)), (216.0,), (297.0,)
    ):
        settings = ScanSettings(mode=mode, scan_dpi=sdpi, crop=crop)
        bed = Rect(0.0, 0.0, bw, bh)
        yield (
            f"ESTIMATED\t{MODES[mode]}\t{sdpi}\t{rect_str(crop)}\t{num(bw)}\t{num(bh)}",
            str(estimated_size(settings, bed)),
        )

    for y, mo, d, hh, mm, ss in itertools.product((2026,), (1, 10, 12), (1, 3, 31), (0, 13, 23), (0, 54, 59), (0, 43, 59)):
        when = datetime(y, mo, d, hh, mm, ss)
        yield f"STAMP\t{y}\t{mo}\t{d}\t{hh}\t{mm}\t{ss}", stamp_name(when)


def main():
    all_cases = list(cases())
    request = "".join(f"{input_line}\n" for input_line, _ in all_cases)
    result = subprocess.run(
        ["cargo", "run", "-q", "-p", "scanplus-core", "--example", "dump_core"],
        cwd=ROOT,
        input=request,
        capture_output=True,
        check=False,
        text=True,
    )
    if result.returncode:
        sys.stderr.write(result.stderr)
        return result.returncode

    expected = [output for _, output in all_cases]
    actual = result.stdout.splitlines()
    differences = [
        (index, expected[index] if index < len(expected) else "<yok>", actual[index] if index < len(actual) else "<yok>")
        for index in range(max(len(expected), len(actual)))
        if index >= len(expected) or index >= len(actual) or expected[index] != actual[index]
    ]
    if not differences:
        print(f"FARK YOK ({len(expected)} vaka)")
        return 0
    for index, python_value, rust_value in differences[:20]:
        print(f"{index + 1}: Python={python_value!r} Rust={rust_value!r}")
    print(f"{len(differences)} FARK")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
