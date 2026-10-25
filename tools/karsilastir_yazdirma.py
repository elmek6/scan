"""Compare Python ScanIt and Rust Scan+ print-layout results for a generated case matrix."""

import itertools
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, r"C:\DEPO-1\FIXED\pl\Phyton\ScanIt\src")

from scanit.core.printing import (  # noqa: E402
    PrintOptions,
    RangeMode,
    Scaling,
    fmt_mm,
    grid,
    layout,
    print_pixels,
    select_pages,
    size_points,
    with_copies,
)

ROOT = Path(__file__).resolve().parents[1]
MODES = (
    ("all", RangeMode.ALL),
    ("ticked", RangeMode.TICKED),
    ("current", RangeMode.CURRENT),
    ("range", RangeMode.RANGE),
)
SCALES = (
    ("fit", Scaling.FIT),
    ("none", Scaling.NONE),
    ("shrink", Scaling.SHRINK),
    ("zoom:0.5", 0.5),
)
ARRANGEMENTS = (1, 2, 4, 6, 9)
PAPERS = ((595.0, 842.0), (842.0, 595.0))
MARGINS = ((0.0, 0.0), (15.25, 23.5))


def number(value):
    return f"{value:.6f}"


def format_pages(pages):
    return ",".join(str(page) for page in pages)


def format_sheets(sheets):
    return "/".join(
        ",".join(
            f"{item.page}@{number(item.rect[0])},{number(item.rect[1])},"
            f"{number(item.rect[2])},{number(item.rect[3])},"
            f"{item.rotation}:{number(item.scale)}"
            for item in sheet.placements
        )
        for sheet in sheets
    )


def make_case(case_id, count, mode, scale, per_sheet, paper, margin, copies, collate):
    current = None if count == 0 else count // 2
    ticked = [count + 2, 3, 1, 1]
    first = (case_id % (count + 3)) + 1
    last = first + (case_id % 4)
    reverse = case_id % 2 == 0
    rotate = (0, 90, -90, 270, 180)[case_id % 5]
    auto_rotate = case_id % 3 != 0
    auto_center = case_id % 2 != 0
    position = (-20.0, paper[1] + 40.0) if not auto_center else None
    origin = margin
    sizes = [
        (80.0 + 27.0 * i, 110.0 + 41.0 * i)
        for i in range(count)
    ]
    pixels = [
        (200 + 37 * i, 300 + 53 * i)
        for i in range(count)
    ]
    dpi = (72.0, 300.0, 600.0)[case_id % 3]
    source_dpi = (0.0, 1.0, 300.0)[(case_id // 3) % 3]
    options = PrintOptions(
        range_mode=mode[1],
        first=first,
        last=last,
        reverse=reverse,
        copies=copies,
        collate=collate,
        scaling=scale[1],
        per_sheet=per_sheet,
        rotate=rotate,
        auto_rotate=auto_rotate,
        auto_center=auto_center,
        position=position,
    )
    selected = select_pages(count, current, ticked, options)
    sheets = layout(
        {index: size for index, size in enumerate(sizes)},
        selected,
        (origin[0], origin[1], paper[0], paper[1]),
        options,
    )
    copied_sheets = with_copies(sheets, options)
    columns, rows = grid(per_sheet, *paper)
    rendered = [
        f"{width}x{height}"
        for sheet in sheets
        for item in sheet.placements
        for width, height in [print_pixels(item, pixels[item.page], dpi)]
    ]
    physical_sizes = [
        f"{number(width)}x{number(height)}"
        for width, height in (size_points(size, source_dpi) for size in pixels)
    ]
    millimetres = [
        fmt_mm(sheet.placements[0].rect[2])
        for sheet in sheets
        if sheet.placements
    ]
    output = (
        f"{case_id}|sel={format_pages(selected)}|grid={columns},{rows}"
        f"|sheets={format_sheets(sheets)}|copies={format_sheets(copied_sheets)}"
        f"|pixels={','.join(rendered)}|sizes={','.join(physical_sizes)}"
        f"|mm={','.join(millimetres)}"
    )
    fields = [
        str(case_id),
        str(count),
        mode[0],
        "-" if current is None else str(current),
        ",".join(map(str, ticked)),
        str(first),
        str(last),
        str(reverse).lower(),
        scale[0],
        str(per_sheet),
        str(rotate),
        str(auto_rotate).lower(),
        str(auto_center).lower(),
        "true",
        "-" if position is None else f"{position[0]},{position[1]}",
        f"{origin[0]},{origin[1]}",
        "|".join(f"{width},{height}" for width, height in sizes) or "-",
        "|".join(f"{width},{height}" for width, height in pixels) or "-",
        f"{paper[0]},{paper[1]}",
        str(copies),
        str(collate).lower(),
        str(dpi),
        str(source_dpi),
    ]
    return "\t".join(fields), output


def cases():
    case_id = 0
    for dimensions in itertools.product(
        (0, 1, 5),
        MODES,
        SCALES,
        ARRANGEMENTS,
        PAPERS,
        MARGINS,
        (1, 2),
        (True, False),
    ):
        yield make_case(case_id, *dimensions)
        case_id += 1


def main():
    all_cases = list(cases())
    request = "".join(f"{input_line}\n" for input_line, _ in all_cases)
    result = subprocess.run(
        [
            "cargo",
            "run",
            "-q",
            "-p",
            "scanplus-print",
            "--example",
            "dump_yazdirma",
        ],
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
        (index, expected[index] if index < len(expected) else "<yok>",
         actual[index] if index < len(actual) else "<yok>")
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
