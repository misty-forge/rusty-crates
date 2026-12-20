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

    def test_assigns_each_record_to_its_crate_and_reports_line_coverage(self) -> None:
        """Keep crate ownership, line counts, and output names aligned."""
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            paths = ["crates/parent", "crates/parent/nested", "crates/empty"]
            names = ["parent", "nested", "empty"]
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
            nested = "SF:crates/parent/nested/src/lib.rs\nDA:1,0\nDA:2,1\nLF:2\nLH:1\nend_of_record\n"
            source = root / "lcov.info"
            source.write_text(parent.replace("SF:", f"SF:{root}/") + nested + sibling, encoding="utf-8")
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
                {"parent.lcov", "nested.lcov", "parent.json", "nested.json", "empty.json"},
            )
            self.assertEqual((output / "parent.lcov").read_text(encoding="utf-8"), parent + sibling)
            self.assertEqual((output / "nested.lcov").read_text(), nested)
            self.assertIn("| `parent` | 1/2 | 50.00% |", summary.read_text(encoding="utf-8"))
            self.assertIn("| `nested` | 1/2 | 50.00% |", summary.read_text())
            self.assertIn("| `empty` | 0/0 | No data |", summary.read_text())
            self.assertEqual(matrix.read_text(), 'crates=["nested", "parent"]\n')
            for name, percentage in {"parent": "50.00%", "nested": "50.00%", "empty": "No data"}.items():
                self.assertEqual(
                    json.loads((output / f"{name}.json").read_text(encoding="utf-8")),
                    {"schemaVersion": 1, "label": "line coverage", "message": percentage},
                )


if __name__ == "__main__":
    unittest.main()
