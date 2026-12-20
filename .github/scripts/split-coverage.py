#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///

"""Split a workspace LCOV report by Cargo package and summarize line coverage."""

import json
import os
import subprocess
import sys
from pathlib import Path


def badge_color(hit: int, total: int) -> str:
    """Select a Shields color from the fraction of covered lines."""
    if not total:
        return "lightgrey"
    if 100 * hit >= 90 * total:
        return "green"
    if 100 * hit >= 70 * total:
        return "yellow"
    return "red"


def main() -> None:
    """Write the crate reports and GitHub Actions outputs."""
    source, output = map(Path, sys.argv[1:])
    metadata = json.loads(
        subprocess.check_output(
            [
                "cargo",
                "metadata",
                "--format-version",
                "1",
                "--no-deps",
                "--locked",
            ]
        )
    )
    root = Path(metadata["workspace_root"])
    members = set(metadata["workspace_members"])
    packages = sorted(
        (Path(package["manifest_path"]).parent, package["name"])
        for package in metadata["packages"]
        if package["id"] in members
    )
    # Look for nested packages before their parent packages.
    packages.sort(key=lambda package: len(package[0].parts), reverse=True)
    reports: dict[str, list[str]] = {name: [] for _, name in packages}
    counts = {name: [0, 0] for _, name in packages}

    for record in source.read_text().split("end_of_record\n"):
        if not record.strip():
            continue
        lines = record.splitlines()
        source_index = next(i for i, line in enumerate(lines) if line.startswith("SF:"))
        path = root / lines[source_index][3:]
        name = next((name for directory, name in packages if path.is_relative_to(directory)), None)
        if name is None:
            msg = f"LCOV source has no workspace package: {path}"
            raise ValueError(msg)
        lines[source_index] = f"SF:{path.relative_to(root).as_posix()}"
        reports[name].extend([*lines, "end_of_record"])
        for line in lines:
            if line.startswith("LH:"):
                counts[name][0] += int(line[3:])
            elif line.startswith("LF:"):
                counts[name][1] += int(line[3:])

    crates = [name for name in sorted(reports) if counts[name][1]]
    if not crates:
        msg = "Workspace LCOV report contains no executable lines"
        raise ValueError(msg)
    output.mkdir(parents=True, exist_ok=True)
    for name in crates:
        (output / f"{name}.lcov").write_text("\n".join(reports[name]) + "\n")

    summary = ["## Coverage by crate", "", "| Crate | Covered lines | Line coverage |", "| --- | ---: | ---: |"]
    for name, (hit, total) in sorted(counts.items()):
        percentage = f"{100 * hit / total:.2f}%" if total else "No data"
        summary.append(f"| `{name}` | {hit}/{total} | {percentage} |")
        badge = {"schemaVersion": 1, "label": "coverage", "message": percentage, "color": badge_color(hit, total)}
        (output / f"{name}.json").write_text(json.dumps(badge) + "\n", encoding="utf-8")
    with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a", encoding="utf-8") as stream:
        stream.write("\n".join(summary) + "\n")
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as stream:
        stream.write(f"crates={json.dumps(crates)}\n")


if __name__ == "__main__":
    main()
