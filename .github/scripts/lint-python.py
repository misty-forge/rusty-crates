#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.12"
# dependencies = ["mypy==1.19.1", "pylint==4.0.5", "ruff==0.17.6"]
# ///
"""Lint, format, and type check the repository's Python files."""

import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT_NAME = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*\.py")
MODULE_NAME = re.compile(r"[a-z][a-z0-9]*\.py")
SCRIPT_HEADER = "#!/usr/bin/env -S uv run --script\n# /// script\n"


def valid_name(path: Path) -> bool:
    """Check script and library naming and require inline script metadata."""
    if (path.parent / "__init__.py").is_file():
        return path.name == "__init__.py" or MODULE_NAME.fullmatch(path.name) is not None
    text = path.read_text(encoding="utf-8")
    return SCRIPT_NAME.fullmatch(path.name) is not None and text.startswith(SCRIPT_HEADER) and "\n# ///\n" in text


def main() -> None:
    """Run the selected check or format action."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("check", "fix", "format"), nargs="?", default="check")
    args = parser.parse_args()
    files = subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z", "--", "*.py"],
        cwd=ROOT,
        encoding="utf-8",
    )
    paths = sorted({name for name in files.split("\0") if name and (ROOT / name).is_file()})
    invalid = [path for path in paths if not valid_name(ROOT / path)]
    for path in invalid:
        print(f"{path}: expected a kebab-case uv script or a lowercase package module", file=sys.stderr)
    if invalid:
        sys.exit(1)

    commands: dict[str, list[tuple[str, ...]]] = {
        "check": [("ruff", "check"), ("ruff", "format", "--check"), ("pylint",), ("mypy",)],
        "fix": [("ruff", "check", "--fix"), ("ruff", "format")],
        "format": [("ruff", "format")],
    }
    results = [
        subprocess.run([sys.executable, "-m", *command, *paths], cwd=ROOT, check=False).returncode
        for command in commands[args.action]
        if paths
    ]
    sys.exit(any(results))


if __name__ == "__main__":
    main()
