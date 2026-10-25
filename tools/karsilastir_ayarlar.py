"""Compare all stored setting names in Rust with the Python enum definitions."""

import ast
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, r"C:\DEPO-1\FIXED\pl\Phyton\ScanIt\src")

ROOT = Path(__file__).resolve().parents[1]
PYTHON_FILE = Path(
    r"C:\DEPO-1\FIXED\pl\Phyton\ScanIt\src\scanit\ui\settings.py"
)
ENUM_NAMES = ("Setting", "AdjustSetting", "PrintSetting")


def python_names():
    source = PYTHON_FILE.read_text(encoding="utf-8")
    parsed = ast.parse(source, filename=str(PYTHON_FILE))
    enum_classes = [
        node
        for node in parsed.body
        if isinstance(node, ast.ClassDef) and node.name in ENUM_NAMES
    ]
    module = ast.Module(
        body=[
            ast.ImportFrom(
                module="enum",
                names=[ast.alias(name="Enum"), ast.alias(name="auto")],
                level=0,
            ),
            *enum_classes,
        ],
        type_ignores=[],
    )
    ast.fix_missing_locations(module)
    namespace = {}
    exec(compile(module, str(PYTHON_FILE), "exec"), namespace)
    return [
        f"{enum_name}\t{member.value}"
        for enum_name in ENUM_NAMES
        for member in namespace[enum_name]
    ]


def main():
    result = subprocess.run(
        ["cargo", "run", "-q", "-p", "scanplus-settings", "--example", "dump_ayarlar"],
        cwd=ROOT,
        capture_output=True,
        check=False,
        text=True,
    )
    if result.returncode:
        sys.stderr.write(result.stderr)
        return result.returncode

    expected = python_names()
    actual = result.stdout.splitlines()
    if actual == expected:
        print(f"FARK YOK ({len(expected)} anahtar)")
        return 0

    differences = [
        (index, expected[index] if index < len(expected) else "<yok>",
         actual[index] if index < len(actual) else "<yok>")
        for index in range(max(len(expected), len(actual)))
        if index >= len(expected) or index >= len(actual) or expected[index] != actual[index]
    ]
    for index, python_value, rust_value in differences[:20]:
        print(f"{index + 1}: Python={python_value!r} Rust={rust_value!r}")
    print(f"{len(differences)} FARK")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
