#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Check how the performance gate selects crates, prepares the base and judges the counts."""

import json
import os
import re
import runpy
import subprocess
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path
from typing import Any, override

SCRIPT = Path(__file__).with_name("perf-gate.py")
GATE = runpy.run_path(str(SCRIPT))
Row = GATE["Row"]
CRATE = GATE["Crate"]("one", "one-bench", "benchmarks/one", ("perf_gate",), 1.0)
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
        self.assertEqual(dependencies, {"glob": {"version": "0.3"}, "one": {"path": "../one"}})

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

    @staticmethod
    def report(rows: list[object], *, report_only: bool) -> object:
        """Return results with a threshold of 1%."""
        return GATE["Report"]("x86_64", "abc", report_only, {"one": 1.0}, rows)

    def test_threshold(self) -> None:
        """Fail only above the threshold, and never for a new case."""
        self.assertFalse(Row("one", "a", 1000, 1010).exceeds(1.0))
        self.assertTrue(Row("one", "a", 1000, 1011).exceeds(1.0))
        self.assertFalse(Row("one", "a", None, 1011).exceeds(1.0))

    def test_report(self) -> None:
        """Name the label for a failure, and tell when nothing was compared."""
        rows = [Row("one", "a|b", 1000, 1100), Row("one", "c", 1000, 500), Row("one", "d", None, 5)]
        text = GATE["render"](self.report(rows, report_only=False))
        self.assertRegex(text, r"^## Performance gate on \w+\n")
        self.assertIn("1 of 3 cases exceed", text)
        self.assertIn("perf-regression-accepted", text)
        self.assertIn(r"| one | a\|b | 1,000 | 1,100 | +10.00% | 1% | ❌ |", text)
        self.assertIn("| one | d |  | 5 | new | 1% |  |", text)
        self.assertIn("Reported only", GATE["render"](self.report(rows, report_only=True)))
        self.assertNotIn("✅", GATE["render"](self.report(rows[2:], report_only=False)))


class SummaryTest(unittest.TestCase):
    """Join the results of the architectures."""

    @staticmethod
    def report(arch: str, *rows: tuple[str, int | None, int | None], **options: object) -> object:
        """Return the results of one crate on an architecture."""
        fields = {"base": "abc", "thresholds": {"one": 10.0}, "rows": [Row("one", *row) for row in rows], **options}
        return GATE["Report"](arch, **fields)

    def summarize(self, *reports: object) -> str:
        """Return the report on all architectures."""
        return str(GATE["summarize"](list(reports)))

    def test_failure_on_one_architecture(self) -> None:
        """Show both architectures in a row, and the cases in the order of the workload."""
        x86 = self.report("x86_64", ("a|b", 1000, 900), ("c", 1000, 1302), ("d", 1000, 990))
        arm = self.report("aarch64", ("a|b", 1000, 800), ("c", 1000, 1076), ("d", 1000, 1000))
        text = self.summarize(x86, arm)
        self.assertTrue(text.startswith("## ❌ Performance gate\n"), text)
        self.assertIn("`perf-regression-accepted` label if this is intended", text)
        self.assertIn(
            "| one | ❌ **-1.0%**<br><sub>-10% .. **+30%**</sub> | ✅ **0%**<br><sub>-20% .. +7.6%</sub> |", text
        )
        self.assertIn("❌ <b>one</b>: 1 of 3 cases is more than 10% slower on x86_64</summary>", text)
        self.assertIn("| a\\|b | -10.0% | -20.0% |\n| c | ❌ **+30.2%** | +7.6% |\n| d | -1.0% | 0% |", text)
        self.assertIn("| c | 1,000 | 1,302 | 1,000 | 1,076 |", text)

    def test_failures_on_both_architectures(self) -> None:
        """Count the failures of each architecture, a case that takes too long included."""
        x86 = self.report("x86_64", ("a", 1000, 1200), ("b", 1000, None), ("c", 1000, 1000))
        text = self.summarize(x86, self.report("aarch64", ("a", 1000, 1200), ("b", 1000, 1000), ("c", 1000, 1000)))
        self.assertIn("2 of 3 cases are more than 10% slower on x86_64, 1 on aarch64", text)
        self.assertIn("❌ **+20%**<br><sub>0% .. **too slow**</sub>", text)
        self.assertIn("| b | ❌ **too slow** | 0% |", text)

    def test_accepted_slowdown(self) -> None:
        """Warn about a slowdown that the label accepts."""
        text = self.summarize(self.report("x86_64", ("a", 1000, 1200), report_only=True))
        self.assertTrue(text.startswith("## ⚠️ Performance gate\n"), text)
        self.assertNotIn("❌", text)

    def test_no_change(self) -> None:
        """Leave out a range that has nothing to tell."""
        text = self.summarize(self.report("x86_64", ("a", 1000, 1000), ("b", 1000, 1000)))
        self.assertIn("| one | ✅ **0%** |", text)
        self.assertIn("none of 2 cases is more than 10% slower", text)

    def test_new_cases(self) -> None:
        """Compare only the cases that the base has."""
        text = self.summarize(self.report("x86_64", ("a", None, 5), ("b", 1000, 900)))
        self.assertIn("| one | ✅ **-10%** |", text)
        self.assertIn("(1 new)", text)
        self.assertIn("⚠️ 1 of 2 cases couldn't be measured on the base", text)
        self.assertIn("| a | new |", text)
        only_new = self.summarize(self.report("x86_64", ("a", None, 5)))
        self.assertIn("| one | new |", only_new)
        self.assertTrue(only_new.startswith("## ⚠️ Performance gate\n"), only_new)
        self.assertIn("⚠️ <b>one</b>: nothing was compared (1 new)", only_new)
        self.assertNotIn("✅", only_new)

    def test_new_case_that_is_too_slow(self) -> None:
        """Tell that a case takes too long also when the base has nothing to compare."""
        report = self.report("x86_64", ("a", None, None))
        self.assertIn("| a | too slow |", self.summarize(report))
        self.assertIn("| one | a |  |  | too slow | 10% |  |", GATE["render"](report))

    def test_counts_of_an_earlier_attempt(self) -> None:
        """Don't pass when a measuring job failed but the counts show no reason."""
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "x86_64.json"
            rows = [{"crate": "one", "case": "a", "base": 1000, "head": 1000}]
            fields = {"arch": "x86_64", "base": "abc", "report_only": False, "thresholds": {"one": 1.0}, "rows": rows}
            path.write_text(json.dumps(fields), encoding="utf-8")
            text = subprocess.check_output(
                [sys.executable, str(SCRIPT), "--gate-failed", f"--summarize={path}"], encoding="utf-8"
            )
        self.assertTrue(text.startswith("## ❌ Performance gate\n"), text)
        self.assertIn("failed in this run", text)
        slower = self.report("x86_64", ("a", 1000, 1200))
        self.assertEqual(self.summarize(slower), GATE["summarize"]([slower], gate_failed=True))

    def test_missing_results(self) -> None:
        """Fail visibly when a measurement left an empty file or none."""
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "aarch64.json"
            self.assertFalse(GATE["read_report"](path).base)
            path.touch()
            text = self.summarize(self.report("x86_64", ("a", 1000, 1000)), GATE["read_report"](path))
        self.assertTrue(text.startswith("## ❌ Performance gate\n"), text)
        self.assertIn("No report from aarch64", text)
        self.assertIn("| one | ✅ **0%** | ❌ no report |", text)

    def test_unaffected(self) -> None:
        """Replace the report of an earlier commit when no crate is affected any more."""
        text = self.summarize(self.report("x86_64", thresholds={}), self.report("aarch64", thresholds={}))
        self.assertIn("## ✅ Performance gate\n\nNo measured crate is affected.", text)

    def test_long_report(self) -> None:
        """Leave out the counts first, then the cases, to stay within the limit of a comment."""
        for cases, kept, dropped in ((600, "| case 1 ", "Instruction counts"), (6000, "| one |", "| case 1 ")):
            with self.subTest(cases):
                rows = [(f"case {i} {'x' * 40}", 10**9, 10**9) for i in range(cases)]
                text = self.summarize(self.report("x86_64", *rows), self.report("aarch64", *rows))
                self.assertLessEqual(len(text), GATE["MAX_COMMENT"])
                self.assertIn(kept, text)
                self.assertNotIn(dropped, text)
                self.assertIn("job summaries of the run", text)


# Stand-ins for the tools, where a crate and its workload are shell code that prints an instruction count.
TOOLS = {
    "cargo": """
case $1 in
metadata) if grep -q UNRESOLVED crates/one/src/lib.rs; then exit 101; fi ;;
fetch) if [ -n "$EDIT" ]; then echo 'COUNT=5000' >> "$EDIT"; fi ;;
bench)
    if grep -q KILLED crates/one/src/lib.rs; then exit 101; fi
    if grep -q 'FULL DISK' crates/one/src/lib.rs; then
        echo '{"reason": "compiler-message", "message": {"level": "error", "spans": [], "rendered": "full"}}'
        exit 101
    fi
    if grep -q BROKEN crates/one/src/lib.rs; then
        echo '{"reason": "compiler-message", "message": {"level": "error", "spans": [{}], "rendered": "broken"}}'
        exit 101
    fi
    for arg; do case $arg in --bench=*) name=${arg#*=} ;; esac; done
    exe="$CARGO_TARGET_DIR/$name"
    mkdir -p "$CARGO_TARGET_DIR"
    cat crates/one/src/lib.rs "benchmarks/one/benches/$name.rs" > "$exe"
    chmod +x "$exe"
    echo '{"executable": "'"$exe"'", "target": {"name": "'"$name"'"}}' ;;
esac
""",
    "rustup": "echo test-toolchain",
    "valgrind": """
for arg; do case $arg in --log-file=*) log=${arg#*=} ;; esac; done
while [ "${1#--}" != "$1" ]; do shift; done
echo "I refs: $("$@")" > "$log"
""",
}
FILES = {
    "Cargo.toml": '[workspace]\nmembers = ["benchmarks/one", "crates/one"]\n',
    "Cargo.lock": """
[[package]]
name = "one"
version = "0.1.0"

[[package]]
name = "one-bench"
version = "0.1.0"
dependencies = ["one"]
""",
    "crates/one/Cargo.toml": '[package]\nname = "one"\n',
    "crates/one/src/lib.rs": "#!/bin/sh\nCOUNT=1000\n",
    "benchmarks/one/Cargo.toml": '[package]\nname = "one-bench"\n[[bench]]\nname = "perf_gate"\n',
    "benchmarks/one/perf-gate.toml": "",
    "benchmarks/one/benches/perf_gate.rs": 'if [ "$1" = --list ]; then echo case; else eval "$RUN"; echo $COUNT; fi\n',
}


class GateTest(unittest.TestCase):
    """Run the whole gate in a small repository, with stand-ins for Cargo and Valgrind."""

    @override
    def setUp(self) -> None:
        """Commit the base."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.repo = Path(tmp.name) / "repo"
        self.tools = Path(tmp.name) / "bin"
        self.tools.mkdir()
        for name, code in TOOLS.items():
            (self.tools / name).write_text(f"#!/bin/sh\nset -e\n{code}", encoding="utf-8")
            (self.tools / name).chmod(0o755)
        script = re.sub(r"TIMEOUT = \d+", "TIMEOUT = 1", SCRIPT.read_text(encoding="utf-8"))
        for name, text in {**FILES, ".github/scripts/perf-gate.py": script}.items():
            self.write(name, text)
        self.git("init", "-q")

    def write(self, name: str, text: str) -> None:
        """Write a file of the repository."""
        path = self.repo / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def git(self, *args: str) -> None:
        """Run git in the repository, whatever the configuration of the user."""
        config = ["-c", "user.name=test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"]
        subprocess.run(["git", *config, *args], cwd=self.repo, check=True)

    def compare(
        self, base: str, head: str, *options: str, edit: str = "", workload: str = ""
    ) -> subprocess.CompletedProcess[str]:
        """Compare two versions of the crate, given as shell code that follows its default count."""
        source = "crates/one/src/lib.rs"
        self.write(source, FILES[source] + base)
        self.git("add", ".")
        self.git("commit", "-qm", "base")
        self.write(source, FILES[source] + head)
        if workload:
            path = "benchmarks/one/benches/perf_gate.rs"
            self.write(path, FILES[path] + workload)
        search = f"{self.tools}{os.pathsep}{os.environ['PATH']}"
        env = {**os.environ, "PATH": search, "EDIT": str(self.repo / edit) if edit else ""}
        script = self.repo / ".github/scripts/perf-gate.py"
        return subprocess.run(
            [sys.executable, str(script), "--base=HEAD", *options],
            env=env,
            capture_output=True,
            encoding="utf-8",
            check=False,
        )

    def test_exit_status(self) -> None:
        """Fail for a slowdown unless it is only reported."""
        slower = self.compare("", "COUNT=1100\n")
        self.assertEqual(slower.returncode, 1, slower.stderr)
        self.assertIn("| one | case | 1,000 | 1,100 | +10.00% | 1% | ❌ |", slower.stdout)

    def test_results_for_the_summary(self) -> None:
        """Write results that the summary can read, also when the check fails."""
        path = self.repo.parent / "aarch64.json"
        self.assertEqual(self.compare("", "COUNT=1100\n", f"--json={path}").returncode, 1)
        script = self.repo / ".github/scripts/perf-gate.py"
        summary = subprocess.check_output([sys.executable, str(script), f"--summarize={path}"], encoding="utf-8")
        self.assertIn("| one | ❌ **+10%** |", summary)

    def test_exit_status_of_a_report(self) -> None:
        """Pass with the same slowdown when it is only reported."""
        reported = self.compare("", "COUNT=1100\n", "--report-only")
        self.assertEqual(reported.returncode, 0, reported.stderr)
        self.assertIn("+10.00%", reported.stdout)

    def test_exit_status_without_a_slowdown(self) -> None:
        """Pass within the threshold."""
        self.assertEqual(self.compare("", "COUNT=1010\n").returncode, 0)

    def compare_configured(self, count: int, *options: str) -> subprocess.CompletedProcess[str]:
        """Compare a count with the default one under a configured threshold."""
        self.write("benchmarks/one/perf-gate.toml", "threshold = 5\n")
        return self.compare("", f"COUNT={count}\n", *options)

    def test_within_the_configured_threshold(self) -> None:
        """Pass up to the threshold of the benchmark package."""
        result = self.compare_configured(1050)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("| +5.00% | 5% |  |", result.stdout)

    def test_above_the_configured_threshold(self) -> None:
        """Fail above the threshold of the benchmark package."""
        result = self.compare_configured(1051)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("| +5.10% | 5% | ❌ |", result.stdout)

    def test_threshold_option_overrides_the_configuration(self) -> None:
        """Let a local run try another threshold."""
        result = self.compare_configured(1050, "--threshold=2")
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("| +5.00% | 2% | ❌ |", result.stdout)

    def test_invalid_configuration_is_an_error(self) -> None:
        """Don't fall back to the default for a misspelled or invalid setting."""
        for config in ("treshold = 5", 'threshold = "5"', "threshold = -1", "threshold = nan", "threshold = true"):
            with self.subTest(config), tempfile.TemporaryDirectory() as tmp:
                path = Path(tmp) / "perf-gate.toml"
                path.write_text(config, encoding="utf-8")
                with self.assertRaises(ValueError):
                    GATE["read_threshold"](path)

    def test_crate_that_is_not_enabled(self) -> None:
        """Measure nothing for a crate without a configuration, even when it changes."""
        (self.repo / "benchmarks/one/perf-gate.toml").unlink()
        result = self.compare("", "COUNT=2000\n")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("No measured crate is affected", result.stdout)

    def test_configuration_outside_benchmarks_is_an_error(self) -> None:
        """Don't compare a crate with itself."""
        (self.repo / "benchmarks/one/perf-gate.toml").unlink()
        self.write("crates/one/perf-gate.toml", "")
        self.write("crates/one/Cargo.toml", '[package]\nname = "one"\n[[bench]]\nname = "perf_gate"\n')
        result = self.compare("", "COUNT=2000\n")
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertNotIn("## Performance gate", result.stdout)

    def test_enabled_crate_without_a_workload_is_an_error(self) -> None:
        """Don't pass a crate that is enabled but has nothing to measure."""
        self.write("benchmarks/one/Cargo.toml", '[package]\nname = "one-bench"\n')
        self.assertNotEqual(self.compare("", "COUNT=2000\n").returncode, 0)

    def test_repeated_case_is_an_error(self) -> None:
        """Don't let a case hide one with the same name in another workload of the crate."""
        manifest, workload = "benchmarks/one/Cargo.toml", "benchmarks/one/benches/perf_gate.rs"
        self.write(manifest, FILES[manifest] + '[[bench]]\nname = "perf_gate_more"\n')
        self.write("benchmarks/one/benches/perf_gate_more.rs", FILES[workload])
        result = self.compare("", "COUNT=1001\n")
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn("several cases named case", result.stderr)

    def test_unaffected(self) -> None:
        """Measure nothing without a change."""
        result = self.compare("", "")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("No measured crate is affected", result.stdout)

    def test_too_slow_head_fails_with_a_report(self) -> None:
        """Report a case that takes too long instead of waiting for it."""
        result = self.compare("", "RUN='sleep 3'\n")
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("| one | case | 1,000 |  | too slow | 1% | ❌ |", result.stdout)

    def assert_new(self, base: str) -> None:
        """Check that the case is reported as new against a version of the crate."""
        result = self.compare(base, "")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("| one | case |  | 1,000 | new | 1% |  |", result.stdout)

    def assert_stops(self, base: str) -> None:
        """Check that the gate gives no verdict against a version of the crate, even with a changed workload."""
        result = self.compare(base, "", workload="# changed\n")
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn("## Performance gate", result.stdout)

    def test_wrong_result_on_the_base_is_new(self) -> None:
        """Compare nothing for a case that the base fails."""
        self.assert_new("RUN='exit 101'\n")

    def test_crash_on_the_base_is_new(self) -> None:
        """Let a fix of a crash, such as a stack overflow, add a case for it."""
        self.assert_new("RUN='kill -ABRT $$'\n")

    def test_base_that_does_not_compile_is_new(self) -> None:
        """Let a change repair the base, even with the same workload."""
        self.assert_new("# BROKEN\n")

    def test_base_that_does_not_resolve_is_new(self) -> None:
        """Let a change add a crate or a feature together with its workload."""
        self.assert_new("# UNRESOLVED\n")

    def test_killed_base_is_an_error(self) -> None:
        """Don't pass a case as new when the system stops it on the base."""
        self.assert_stops("RUN='kill -9 $$'\n")

    def test_killed_compiler_is_an_error(self) -> None:
        """Don't pass cases as new when the compiler doesn't get to judge the base."""
        self.assert_stops("# KILLED\n")

    def test_full_disk_is_an_error(self) -> None:
        """Don't pass cases as new when an error of the compiler isn't about the code."""
        self.assert_stops("# FULL DISK\n")

    def test_edits_during_the_run_are_ignored(self) -> None:
        """Measure the sources as they were at the start."""
        result = self.compare("", "COUNT=1001\n", edit="crates/one/src/lib.rs")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("| 1,000 | 1,001 |", result.stdout)


if __name__ == "__main__":
    unittest.main()
