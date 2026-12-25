#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Check how the performance gate selects crates, prepares the base and judges the counts."""

import runpy
import tomllib
import unittest
from pathlib import Path
from typing import Any

GATE = runpy.run_path(str(Path(__file__).with_name("perf-gate.py")))
Row = GATE["Row"]
CRATE = GATE["Crate"]("one", "one-bench", "benchmarks/one", ("perf_gate",))
DIRECTORIES = {"one": "crates/one", "one-bench": "benchmarks/one", "two": "crates/two", "sibling": "crates/sibling"}


def lock(memchr: str = "2.8.0", unrelated: str = "1.0.0") -> dict[str, Any]:
    """Return a lockfile where the workload depends on a crate, its sibling and memchr."""
    registry = "registry+https://example.com"
    return {
        "package": [
            {"name": "one-bench", "version": "0.1.0", "dependencies": ["one"]},
            {"name": "one", "version": "0.1.0", "dependencies": [f"memchr {memchr}", "sibling"]},
            {"name": "sibling", "version": "0.1.0", "dependencies": ["one"]},
            {"name": "two", "version": "0.1.0", "dependencies": ["memchr 1.0.0", "unrelated"]},
            {"name": "memchr", "version": "1.0.0", "source": registry},
            {"name": "memchr", "version": memchr, "source": registry},
            {"name": "unrelated", "version": unrelated, "source": registry},
        ]
    }


class SelectionTest(unittest.TestCase):
    """Select a crate only when its measurement can change."""

    def affected(self, *changed: str, head: dict[str, Any] | None = None) -> bool:
        """Check whether the crate is affected by changed files and a changed lockfile."""
        return bool(GATE["is_affected"](CRATE, changed, DIRECTORIES, (lock(), head or lock())))

    def test_files(self) -> None:
        """Follow the crate, its workload and its workspace dependencies."""
        self.assertTrue(self.affected("crates/one/src/lib.rs"))
        self.assertTrue(self.affected("crates/sibling/src/lib.rs"))
        self.assertTrue(self.affected("benchmarks/one/benches/perf_gate.rs"))
        self.assertFalse(self.affected("crates/two/src/lib.rs", "crates/one-more/src/lib.rs", "README.md", ""))

    def test_locked_dependencies(self) -> None:
        """Follow only the dependencies of the workload in the lockfile."""
        self.assertTrue(self.affected(head=lock(memchr="2.9.0")))
        self.assertFalse(self.affected(head=lock(unrelated="1.1.0")))

    def test_new_member_does_not_change_the_root_manifest(self) -> None:
        """Ignore the member list but not the build profiles."""
        strip = GATE["without_members"]
        base = {"workspace": {"members": ["a"], "resolver": "3"}}
        self.assertEqual(strip(base), strip({"workspace": {"members": ["a", "b"], "resolver": "3"}}))
        self.assertNotEqual(strip(base), strip({**base, "profile": {"bench": {"lto": True}}}))


class BaseTest(unittest.TestCase):
    """Make the manifests of the base accept the workload of the head."""

    def test_relaxes_only_path_requirements(self) -> None:
        """Accept an older version of the crate itself."""
        manifest = '[dev-dependencies]\nglob = { version = "0.3" }\none = { path = "../one", version = "0.2.0" }\n'
        dependencies = tomllib.loads(GATE["relax_path_requirements"](manifest))["dev-dependencies"]
        self.assertEqual(dependencies, {"glob": {"version": "0.3"}, "one": {"path": "../one", "version": "*"}})

    def test_rejects_a_path_requirement_it_cannot_relax(self) -> None:
        """Fail instead of reporting every case as new."""
        with self.assertRaises(ValueError):
            GATE["relax_path_requirements"]('[dev-dependencies.one]\npath = "../one"\nversion = "0.2.0"\n')

    def test_adds_a_missing_member_once(self) -> None:
        """Register a workload that the base doesn't have."""
        manifest = GATE["add_member"]('[workspace]\nmembers = [\n  "crates/one",\n]\n', "benchmarks/one")
        self.assertEqual(tomllib.loads(manifest)["workspace"]["members"], ["benchmarks/one", "crates/one"])
        self.assertEqual(GATE["add_member"](manifest, "benchmarks/one"), manifest)


class ReportTest(unittest.TestCase):
    """Judge each case on its own."""

    def test_threshold(self) -> None:
        """Fail only above the threshold, and never for a new case."""
        self.assertFalse(Row("one", "a", 1000, 1010).exceeds(1.0))
        self.assertTrue(Row("one", "a", 1000, 1011).exceeds(1.0))
        self.assertFalse(Row("one", "a", None, 1011).exceeds(1.0))

    def test_report(self) -> None:
        """Name the label for a failure, and tell when nothing was compared."""
        rows = [Row("one", "a|b", 1000, 1100), Row("one", "c", 1000, 500), Row("one", "d", None, 5)]
        text = GATE["render"](rows, "abc", 1.0, report_only=False)
        self.assertIn("1 of 3 cases exceed", text)
        self.assertIn("perf-regression-accepted", text)
        self.assertIn(r"| one | a\|b | 1,000 | 1,100 | +10.00% | ❌ |", text)
        self.assertIn("| one | d |  | 5 | new |  |", text)
        self.assertIn("Reported only", GATE["render"](rows, "abc", 1.0, report_only=True))
        self.assertNotIn("✅", GATE["render"](rows[2:], "abc", 1.0, report_only=False))


if __name__ == "__main__":
    unittest.main()
