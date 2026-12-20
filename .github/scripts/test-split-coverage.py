#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///

"""Check LCOV attribution and coverage summaries."""

import json
import os
import runpy
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch


class SplitCoverageTest(unittest.TestCase):
    """Exercise the splitter against a small workspace report."""

    def test_badge_color_uses_unrounded_coverage(self) -> None:
        """Keep values that round up to a cutoff in the lower color band."""
        script = Path(__file__).with_name("split-coverage.py")
        color = runpy.run_path(str(script))["badge_color"]
        self.assertEqual(color(13_999, 20_000), "red")
        self.assertEqual(color(17_999, 20_000), "yellow")

    def test_assigns_each_record_to_its_crate_and_reports_line_coverage(self) -> None:
        """Keep crate ownership, line counts, and output names aligned."""
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            paths = ["crates/parent", "crates/parent/nested", "crates/empty", "crates/high"]
            names = ["parent", "nested", "empty", "high"]
            metadata = {
                "workspace_root": directory,
                "workspace_members": names,
                "packages": [
                    {"id": name, "name": name, "manifest_path": str(root / path / "Cargo.toml")}
                    for name, path in zip(names, paths, strict=False)
                ],
            }
            parent = "SF:crates/parent/src/lib.rs\nDA:1,1\nLF:1\nLH:1\nend_of_record\n"
            sibling = "SF:crates/parent/src/other.rs\nDA:1,0\nLF:1\nLH:0\nend_of_record\n"
            nested_hits, high_hits = 7, 9
            nested = (
                "SF:crates/parent/nested/src/lib.rs\n"
                + "".join(f"DA:{line},{int(line <= nested_hits)}\n" for line in range(1, 11))
                + f"LF:10\nLH:{nested_hits}\nend_of_record\n"
            )
            high = (
                "SF:crates/high/src/lib.rs\n"
                + "".join(f"DA:{line},{int(line <= high_hits)}\n" for line in range(1, 11))
                + f"LF:10\nLH:{high_hits}\nend_of_record\n"
            )
            source = root / "lcov.info"
            source.write_text(parent.replace("SF:", f"SF:{root}/") + nested + sibling + high, encoding="utf-8")
            output, summary, matrix = (root / name for name in ("reports", "summary", "matrix"))
            script = Path(__file__).with_name("split-coverage.py")
            with (
                patch("subprocess.check_output", return_value=json.dumps(metadata)),
                patch("sys.argv", [str(script), str(source), str(output)]),
                patch.dict(os.environ, GITHUB_STEP_SUMMARY=str(summary), GITHUB_OUTPUT=str(matrix)),
            ):
                runpy.run_path(str(script), run_name="__main__")

            self.assertEqual(
                {path.name for path in output.iterdir()},
                {"parent.lcov", "nested.lcov", "high.lcov", "parent.json", "nested.json", "high.json", "empty.json"},
            )
            self.assertEqual((output / "parent.lcov").read_text(encoding="utf-8"), parent + sibling)
            self.assertEqual((output / "nested.lcov").read_text(), nested)
            self.assertIn("| `parent` | 1/2 | 50.00% |", summary.read_text(encoding="utf-8"))
            self.assertIn("| `nested` | 7/10 | 70.00% |", summary.read_text())
            self.assertIn("| `empty` | 0/0 | No data |", summary.read_text())
            self.assertEqual(matrix.read_text(), 'crates=["high", "nested", "parent"]\n')
            badges = {
                "parent": ("50.00%", "red"),
                "nested": ("70.00%", "yellow"),
                "high": ("90.00%", "green"),
                "empty": ("No data", "lightgrey"),
            }
            for name, (percentage, color) in badges.items():
                self.assertEqual(
                    json.loads((output / f"{name}.json").read_text(encoding="utf-8")),
                    {"schemaVersion": 1, "label": "coverage", "message": percentage, "color": color},
                )


if __name__ == "__main__":
    unittest.main()
