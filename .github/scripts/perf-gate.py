#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Compare the number of instructions that the crates execute with those of a base revision.

The gate covers each package in `benchmarks/<name>` that has a `perf-gate.toml`, which can set the threshold in percent
with `threshold`. Its workloads are the benchmark targets named `perf_gate` or `perf_gate_<suffix>`. A workload prints
the names of its cases with `--list`, one per line, and runs a case a fixed number of times when given its name. It
fails if the crate gives a wrong result.

The working tree is compared with the commit where HEAD forked from the base revision. Both sides run the workloads of
the working tree and are built with its toolchain. Each case runs once on each side under cachegrind, whose counts
repeat closely. A case that can't be built or doesn't succeed on the base in time is reported as new. The check fails
when any other case exceeds its base by more than the threshold, or takes too long to be measured.

Only crates affected by the changes are measured. Valgrind runs on Linux, elsewhere the measurement runs in Docker.
"""

import argparse
import json
import math
import os
import platform
import re
import shutil
import signal
import statistics
import subprocess
import sys
import tarfile
import tempfile
import tomllib
from collections.abc import Iterable
from concurrent.futures import ThreadPoolExecutor
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
WORKLOAD = re.compile(r"perf_gate(_\w+)?")
# Has a Python version that runs this script without uv.
IMAGE = "rust:1-trixie"
# Seconds for a case to finish without valgrind. Cases take a fraction of a second, and one that exceeds this, as with a
# quadratic algorithm, would take too long under valgrind.
TIMEOUT = 10
# The file that puts a benchmark package under the gate, and the threshold in percent when it sets none.
CONFIG = "perf-gate.toml"
DEFAULT_THRESHOLD = 1.0
# What to do about a slowdown.
HINT = "Add the `perf-regression-accepted` label if this is intended."
# Where the container leaves the results, next to the sources.
ROWS = "rows.json"
# The names of a processor that differ between systems. The container on a Mac runs Linux, which says aarch64.
ARCHITECTURES = {"arm64": "aarch64"}
# GitHub rejects a comment of more than 65,536 characters. The rest is for what the workflow adds.
MAX_COMMENT = 65_000
# Changes to these affect every measurement. The root manifest is compared separately.
SHARED_INPUTS = (
    "rust-toolchain.toml",
    ".cargo/",
    ".github/scripts/perf-gate.py",
    ".github/workflows/perf-gate.yml",
)

type Toml = dict[str, Any]


@dataclass(frozen=True)
class Crate:
    """A benchmark package with workloads for the gate."""

    name: str
    package: str
    directory: str
    workloads: tuple[str, ...]
    threshold: float


@dataclass(frozen=True)
class Row:
    """The instruction counts of a case, without one for a side where it couldn't be measured."""

    crate: str
    case: str
    base: int | None
    head: int | None

    def change(self) -> str:
        """Return the change from the base in percent."""
        if self.head is None:
            return "too slow"
        growth = self.growth()
        return "new" if growth is None else f"{growth:+.2f}%"

    def growth(self) -> float | None:
        """Return the change in percent, infinite beyond what can be measured, or nothing without a base."""
        if self.base is None:
            return None
        return math.inf if self.head is None else (self.head / self.base - 1) * 100

    def exceeds(self, threshold: float) -> bool:
        """Check whether the count grew by more than the threshold in percent, or beyond what can be measured."""
        if self.base is None:
            return False
        return self.head is None or self.head > self.base * (1 + threshold / 100)


@dataclass(frozen=True)
class Report:
    """The results on one architecture, without a base if its measurement gave none."""

    arch: str
    base: str = ""
    report_only: bool = False
    thresholds: dict[str, float] = field(default_factory=dict)
    rows: list[Row] = field(default_factory=list)

    def of(self, crate: str) -> list[Row]:
        """Return the results of a crate."""
        return [row for row in self.rows if row.crate == crate]

    def failed(self, crate: str) -> list[Row]:
        """Return the results of a crate that exceed its threshold."""
        return [row for row in self.of(crate) if row.exceeds(self.thresholds[crate])]

    @property
    def failure_mark(self) -> str:
        """Return the mark of a result that exceeds its threshold."""
        return "⚠️" if self.report_only else "❌"


# --- selection


def git(*args: str) -> str:
    """Return the output of a git command in the repository."""
    return subprocess.check_output(["git", *args], cwd=ROOT, encoding="utf-8")


def extract(commit: str, target: Path) -> None:
    """Write the files of a commit to a directory."""
    with tempfile.TemporaryDirectory() as tmp:
        archive = Path(tmp) / "base.tar"
        git("archive", "--format=tar", f"--output={archive}", commit)
        with tarfile.open(archive) as tar:
            tar.extractall(target, filter="data")


def snapshot(target: Path) -> None:
    """Copy the working tree without ignored files, so that edits during the measurement don't affect it."""
    for name in set(git("ls-files", "--cached", "--others", "--exclude-standard", "-z").split("\0")):
        if name and (ROOT / name).is_file():
            (target / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / name, target / name)


def changed_files(base: Path, head: Path) -> list[str]:
    """Return the paths of the files that differ between two directories."""
    trees = [
        {path.relative_to(root).as_posix(): path.read_bytes() for path in root.rglob("*") if path.is_file()}
        for root in (base, head)
    ]
    return sorted(name for name in trees[0].keys() | trees[1].keys() if trees[0].get(name) != trees[1].get(name))


def valid_threshold(value: object) -> float:
    """Return a threshold in percent, or fail if it isn't one."""
    if isinstance(value, bool) or not isinstance(value, int | float) or not math.isfinite(value) or value < 0:
        msg = f"the threshold must be a finite number that isn't negative, not {value!r}"
        raise ValueError(msg)
    return float(value)


def read_threshold(path: Path) -> float:
    """Return the threshold in a configuration file, or the default if it sets none."""
    config = tomllib.loads(path.read_text(encoding="utf-8"))
    if unknown := config.keys() - {"threshold"}:
        msg = f"unknown settings in {path}: {', '.join(sorted(unknown))}"
        raise ValueError(msg)
    return valid_threshold(config.get("threshold", DEFAULT_THRESHOLD))


def read_workspace(root: Path) -> tuple[list[Crate], dict[str, str]]:
    """Return the crates under the gate and the directory of each workspace package.

    Reads the manifests instead of asking Cargo, as CI has no toolchain unless there is something to measure.
    """
    crates, directories = [], {}
    for member in tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["members"]:
        manifest = tomllib.loads((root / member / "Cargo.toml").read_text(encoding="utf-8"))
        package = manifest["package"]["name"]
        directories[package] = member
        config = root / member / CONFIG
        if not config.is_file():
            continue
        if not member.startswith("benchmarks/"):
            # The base gets this package from the head, so the crate itself would be compared with itself.
            msg = f"{CONFIG} belongs to a package in benchmarks, not to {member}"
            raise ValueError(msg)
        workloads = tuple(b["name"] for b in manifest.get("bench", []) if WORKLOAD.fullmatch(b["name"]))
        if not workloads:
            msg = f"{member} has a {CONFIG} but no benchmark target named perf_gate"
            raise ValueError(msg)
        crates.append(Crate(Path(member).name, package, member, workloads, read_threshold(config)))
    return crates, directories


def locked_dependencies(lock: Toml, package: str) -> set[tuple[str, str, str]]:
    """Return the name, version and source of a package and all its dependencies in a lockfile."""
    packages: dict[str, list[Toml]] = {}
    for entry in lock.get("package", []):
        packages.setdefault(entry["name"], []).append(entry)
    found = set()
    pending = [package]
    while pending:
        # A dependency has a version only when there are several, and a source only when that isn't enough.
        name, _, version = pending.pop().partition(" ")
        version = version.partition(" ")[0]
        for entry in packages.get(name, []):
            key = (name, entry["version"], entry.get("source", ""))
            if version in ("", entry["version"]) and key not in found:
                found.add(key)
                pending += entry.get("dependencies", [])
    return found


def without_members(manifest: Toml) -> Toml:
    """Return a root manifest without the list of members, which doesn't affect how a crate is built."""
    workspace = {key: value for key, value in manifest["workspace"].items() if key != "members"}
    return {**manifest, "workspace": workspace}


def is_affected(crate: Crate, changed: Iterable[str], directories: dict[str, str], locks: tuple[Toml, Toml]) -> bool:
    """Check whether changed files or locked dependencies can affect the measurement of a crate."""
    base, head = (locked_dependencies(lock, crate.package) for lock in locks)
    if base != head:
        return True
    inputs = [f"{directories[name]}/" for name, _, source in head if not source and name in directories]
    return any(path.startswith((f"{crate.directory}/", *inputs)) for path in changed)


def affected_crates(base: Path, head: Path) -> list[Crate]:
    """Return the crates to measure for the difference between two source trees."""
    crates, directories = read_workspace(head)
    changed = changed_files(base, head)
    manifests, locks = (
        [tomllib.loads((root / name).read_text(encoding="utf-8")) for root in (base, head)]
        for name in ("Cargo.toml", "Cargo.lock")
    )
    if any(path.startswith(SHARED_INPUTS) for path in changed) or (
        without_members(manifests[0]) != without_members(manifests[1])
    ):
        return crates
    return [crate for crate in crates if is_affected(crate, changed, directories, (locks[0], locks[1]))]


# --- builds


def relax_path_requirements(manifest: str) -> str:
    """Let the path dependencies of a manifest have any version, as the base has older ones after a release."""
    # Without a requirement, as "*" excludes pre-release versions.
    relaxed = re.sub(
        r"^.*\bpath\s*=.*$",
        lambda line: re.sub(r',\s*version\s*=\s*"[^"]*"|\bversion\s*=\s*"[^"]*"\s*,\s*', "", line[0]),
        manifest,
        flags=re.MULTILINE,
    )
    for name, dependency in tomllib.loads(relaxed).get("dev-dependencies", {}).items():
        # Otherwise, the base build would fail after a release and all cases would pass as new.
        if "path" in dependency and "version" in dependency:
            msg = f"write the dependency on {name} as an inline table on one line"
            raise ValueError(msg)
    return relaxed


def add_member(manifest: str, member: str) -> str:
    """Add a member to a root manifest that doesn't have it."""
    if member in tomllib.loads(manifest)["workspace"]["members"]:
        return manifest
    return re.sub(r"^members\s*=\s*\[", lambda m: f'{m[0]}\n  "{member}",', manifest, count=1, flags=re.MULTILINE)


def install_workloads(crate: Crate, head: Path, base: Path) -> None:
    """Replace the benchmark package of the base with that of the head."""
    target = base / crate.directory
    shutil.rmtree(target, ignore_errors=True)
    shutil.copytree(head / crate.directory, target)
    manifest = target / "Cargo.toml"
    manifest.write_text(relax_path_requirements(manifest.read_text(encoding="utf-8")), encoding="utf-8")
    root = base / "Cargo.toml"
    root.write_text(add_member(root.read_text(encoding="utf-8"), crate.directory), encoding="utf-8")


class CodeError(Exception):
    """The compiler rejects the code."""


def build(source: Path, target: Path, crate: Crate, workload: str, *options: str) -> Path:
    """Build a workload and return its executable."""
    cmd = ["cargo", "bench", "--no-run", "--message-format=json", *options]
    cmd += [f"--package={crate.package}", f"--bench={workload}"]
    env = {**os.environ, "CARGO_TARGET_DIR": str(target)}
    result = subprocess.run(cmd, cwd=source, env=env, stdout=subprocess.PIPE, encoding="utf-8", check=False)
    messages = [json.loads(line) for line in result.stdout.splitlines()]
    diagnostics = [message["message"] for message in messages if message.get("reason") == "compiler-message"]
    for diagnostic in diagnostics:
        print(diagnostic["rendered"], file=sys.stderr)
    # An error in the code points to it, unlike one of the linker or the file system. A killed compiler reports none.
    if any(diagnostic["level"] == "error" and diagnostic["spans"] for diagnostic in diagnostics):
        raise CodeError
    result.check_returncode()
    for message in messages:
        if message.get("executable") and message["target"]["name"] == workload:
            return Path(message["executable"])
    msg = f"cargo built no executable for {workload} of {crate.package}"
    raise RuntimeError(msg)


def resolves(source: Path) -> bool:
    """Check whether the dependencies of a workspace can be resolved from what is downloaded already."""
    cmd = ["cargo", "metadata", "--offline", "--format-version=1"]
    return subprocess.run(cmd, cwd=source, stdout=subprocess.DEVNULL, check=False).returncode == 0


def build_base(source: Path, target: Path, crate: Crate, workload: str) -> Path | None:
    """Build a workload against the base, or return nothing if their code doesn't fit together."""
    try:
        if resolves(source):
            return build(source, target, crate, workload, "--offline")
    except CodeError:
        pass
    print(f"{crate.name}: {workload} can't be built against the base, so its cases are new", flush=True)
    return None


# --- measurement


def instructions(executable: Path, case: str) -> int | None:
    """Return the number of instructions that a case executes, or nothing if it takes too long."""
    try:
        # Without valgrind first, which takes much longer.
        subprocess.run([str(executable), case], check=True, timeout=TIMEOUT)
    except subprocess.TimeoutExpired as error:
        print(error, flush=True)
        return None
    with tempfile.TemporaryDirectory() as tmp:
        log = Path(tmp) / "log"
        cmd = ["valgrind", "--tool=cachegrind", "--cache-sim=no", "--cachegrind-out-file=/dev/null"]
        subprocess.run([*cmd, f"--log-file={log}", str(executable), case], check=True)
        text = log.read_text(encoding="utf-8")
    match = re.search(r"I\s+refs:\s+([\d,]+)", text)
    if not match:
        msg = f"no instruction count in {text!r}"
        raise RuntimeError(msg)
    return int(match[1].replace(",", ""))


def base_instructions(executable: Path | None, case: str) -> int | None:
    """Return the number of instructions of a case on the base, or nothing if it can't be measured there."""
    if executable is None:
        return None
    try:
        return instructions(executable, case)
    except subprocess.CalledProcessError as error:
        # A wrong result or a crash comes from the crate, but the system kills a process when it is out of memory.
        if error.cmd[0] != str(executable) or error.returncode == -signal.SIGKILL:
            raise
        print(error, flush=True)
        return None


def measure(crates: list[Crate], head: Path, bases: Path) -> list[Row]:
    """Build the workloads against both sides and count the instructions of each case."""
    rows: list[Row] = []
    # Fresh target directories, as Cargo could take an artifact of another base for a current one.
    with tempfile.TemporaryDirectory(prefix="perf-gate-target-") as tmp, ThreadPoolExecutor(os.cpu_count()) as pool:
        subprocess.run(["cargo", "fetch", "--locked"], cwd=head, check=True)
        # The toolchain file of the base must not select another toolchain.
        active = subprocess.check_output(["rustup", "show", "active-toolchain"], cwd=head, encoding="utf-8")
        os.environ["RUSTUP_TOOLCHAIN"] = active.split()[0]
        for crate in crates:
            base = bases / crate.name
            subprocess.run(["cargo", "fetch", "--locked"], cwd=base, check=True)
            install_workloads(crate, head, base)
            for workload in crate.workloads:
                head_exe = build(head, Path(tmp) / "head", crate, workload, "--locked")
                base_exe = build_base(base, Path(tmp) / "base", crate, workload)
                cases = subprocess.check_output([str(head_exe), "--list"], encoding="utf-8").splitlines()
                if not cases:
                    msg = f"{workload} of {crate.package} has no cases"
                    raise RuntimeError(msg)
                known = [row.case for row in rows if row.crate == crate.name] + cases
                if repeated := {case for case in cases if known.count(case) > 1}:
                    msg = f"{crate.package} has several cases named {', '.join(sorted(repeated))}"
                    raise RuntimeError(msg)
                base_counts = [pool.submit(base_instructions, base_exe, case) for case in cases]
                head_counts = [pool.submit(instructions, head_exe, case) for case in cases]
                rows += [
                    Row(crate.name, case, base_count.result(), head_count.result())
                    for case, base_count, head_count in zip(cases, base_counts, head_counts, strict=True)
                ]
    return rows


def measure_prepared(workdir: Path) -> list[Row]:
    """Measure the crates that have a copy of the base in a prepared directory."""
    head, bases = workdir / "head", workdir / "bases"
    crates = [crate for crate in read_workspace(head)[0] if (bases / crate.name).is_dir()]
    return measure(crates, head, bases)


def measure_in_docker(workdir: Path) -> list[Row]:
    """Run the measurement on prepared sources in a container."""
    # Only the downloaded crates are kept. An interrupted toolchain installation would break all later runs.
    cmd = ["docker", "run", "--rm", "--init", "-v", f"{workdir}:/work", "-w", "/work/head"]
    cmd += ["-v", "rusty-crates-perf-gate-registry:/usr/local/cargo/registry"]
    script = "apt-get update -qq >/dev/null && apt-get install -y -qq valgrind >/dev/null"
    script += " && exec python3 .github/scripts/perf-gate.py --prepared=/work"
    subprocess.run([*cmd, IMAGE, "bash", "-c", script], check=True)
    return [Row(**row) for row in json.loads((workdir / ROWS).read_text(encoding="utf-8"))]


# --- report


def architecture() -> str:
    """Return the name of the processor that the counts are for."""
    machine = platform.machine()
    return ARCHITECTURES.get(machine, machine)


def cell(text: str) -> str:
    """Escape text for a cell of a table."""
    return text.replace("|", r"\|")


def count_cells(row: Row | None) -> list[str]:
    """Return the instruction counts of a case on both sides."""
    return ["" if row is None or count is None else f"{count:,}" for count in (row and row.base, row and row.head)]


def render(report: Report) -> str:
    """Return the verdict by the threshold of each crate and the counts as markdown."""
    rows = report.rows
    lines = [f"## Performance gate on {report.arch}", ""]
    if not rows:
        return "\n".join([*lines, "✅ No measured crate is affected.", ""])
    failed = sum(row.exceeds(report.thresholds[row.crate]) for row in rows)
    new = sum(row.base is None for row in rows)
    if failed:
        verdict = f"{failed} of {len(rows)} cases exceed the base by more than the threshold"
        hint = "Reported only." if report.report_only else HINT
        lines += [f"{report.failure_mark} **{verdict}.** {hint}", ""]
    elif new < len(rows):
        lines += ["✅ **No case exceeds the base by more than the threshold.**", ""]
    if new:
        lines += [f"⚠️ {new} of {len(rows)} cases couldn't be measured on the base and weren't compared.", ""]
    lines += [f"Instructions compared with {report.base}:", ""]
    lines += [
        "| Crate | Case | Base | Head | Change | Threshold | |",
        "| --- | --- | ---: | ---: | ---: | ---: | --- |",
    ]
    for row in rows:
        base_count, head_count = count_cells(row)
        threshold = report.thresholds[row.crate]
        mark = "❌" if row.exceeds(threshold) else ""
        lines.append(
            f"| {row.crate} | {cell(row.case)} | {base_count} | {head_count}"
            f" | {row.change()} | {threshold:g}% | {mark} |"
        )
    return "\n".join([*lines, ""])


def percent(value: float, *, short: bool = False) -> str:
    """Format a change with one decimal, or as a whole number from 10% when it should be short."""
    if math.isinf(value):
        return "too slow"
    text = f"{value:+.1f}%"
    if short and len(text) > len("+9.9%"):
        text = f"{value:+.0f}%"
    return "0%" if text in ("+0.0%", "-0.0%") else text


def table(header: list[str], alignment: str, rows: Iterable[Iterable[str]]) -> list[str]:
    """Return the lines of a table whose first column is on the left."""
    lines = [header, ["---", *[alignment] * (len(header) - 1)], *rows]
    return [*(f"| {' | '.join(line)} |" for line in lines), ""]


def collapsed(summary: str, lines: Iterable[str]) -> list[str]:
    """Return the lines of a section that is collapsed at first."""
    return ["<details>", f"<summary>{summary}</summary>", "", *lines, "</details>", ""]


def overview_cell(report: Report, crate: str) -> str:
    """Return the median change of a crate and its range below."""
    if not report.base:
        return "❌ no report"
    changes = [change for row in report.of(crate) if (change := row.growth()) is not None]
    if not changes:
        return "new" if report.of(crate) else ""
    failed = report.failed(crate)
    low, high = percent(min(changes), short=True), percent(max(changes), short=True)
    text = f"{report.failure_mark if failed else '✅'} **{percent(statistics.median(changes), short=True)}**"
    if low == high:
        return text
    return f"{text}<br><sub>{low} .. {f'**{high}**' if failed else high}</sub>"


def case_cell(report: Report, row: Row | None) -> str:
    """Return the change of a case, which stands out if it is too large."""
    if row is None:
        return ""
    change = row.growth()
    if change is None:
        return row.change()
    if row.exceeds(report.thresholds[row.crate]):
        return f"{report.failure_mark} **{percent(change)}**"
    return percent(change)


def worst_mark(reports: list[Report], failed: list[Report], rows: list[Row]) -> str:
    """Return the mark of some rows, given the reports where they fail. A missing report is a failure too."""
    if not all(report.base for report in reports) or any(not report.report_only for report in failed):
        return "❌"
    # Nothing passed if nothing was compared.
    return "⚠️" if failed or (rows and all(row.base is None for row in rows)) else "✅"


def headline(reports: list[Report], crate: str) -> str:
    """Return the verdict on a crate in one line."""
    rows = [row for report in reports for row in report.of(crate)]
    cases = {row.case for row in rows}
    new = {row.case for row in rows if row.base is None}
    failed = [(report, len(found)) for report in reports if (found := report.failed(crate))]
    mark = worst_mark(reports, [report for report, _ in failed], rows)
    limit = next(report.thresholds[crate] for report in reports if crate in report.thresholds)
    text = f"none of {len(cases)} cases is more than {limit:g}% slower"
    if failed:
        (first, count), *others = failed
        verb = "is" if count == 1 else "are"
        text = f"{count} of {len(cases)} cases {verb} more than {limit:g}% slower on {first.arch}"
        text += "".join(f", {count} on {report.arch}" for report, count in others)
    elif all(row.base is None for row in rows):
        text = "nothing was compared"
    if new:
        text += f" ({len(new)} new)"
    return f"{mark} <b>{crate}</b>: {text}"


def crate_details(reports: list[Report], crate: str, *, counts: bool) -> list[str]:
    """Return the changes of all cases of a crate, the slowest first, and their counts if wanted."""
    measured = [report for report in reports if report.of(crate)]
    rows = [{row.case: row for row in report.of(crate)} for report in measured]

    def slowest(case: str) -> float:
        changes = [found[case].growth() for found in rows if case in found]
        return max((change for change in changes if change is not None), default=-math.inf)

    cases = sorted(dict.fromkeys(case for found in rows for case in found), key=slowest, reverse=True)
    names = [report.arch for report in measured]
    changes = [
        [cell(case), *(case_cell(report, found.get(case)) for report, found in zip(measured, rows, strict=True))]
        for case in cases
    ]
    lines = table(["Case", *names], "---:", changes)
    if counts:
        found_counts = [
            [cell(case), *(text for found in rows for text in count_cells(found.get(case)))] for case in cases
        ]
        header = ["Case", *(f"{name} {side}" for name in names for side in ("base", "head"))]
        lines += collapsed("Instruction counts", table(header, "---:", found_counts))
    return collapsed(headline(reports, crate), lines)


def overall_verdict(reports: list[Report], *, gate_failed: bool) -> list[str]:
    """Return the heading and the verdict on all architectures."""
    missing = [report.arch for report in reports if not report.base]
    failed = [report for report in reports if any(report.failed(crate) for crate in report.thresholds)]
    rows = [row for report in reports for row in report.rows]
    mark = worst_mark(reports, failed, rows)
    lines = []
    if gate_failed and mark != "❌":
        # A job that broke off can leave the counts of an earlier attempt.
        mark = "❌"
        lines += ["**The performance gate failed in this run**, so these counts can be from an earlier attempt.", ""]
    if missing:
        lines += [f"**No report from {' and '.join(missing)}.** The measurement failed or didn't finish.", ""]
    if any(not report.report_only for report in failed):
        lines += [f"**Some cases are slower than allowed.** {HINT}", ""]
    elif failed:
        lines += ["**Some cases are slower than allowed, which the `perf-regression-accepted` label accepts.**", ""]
    elif any(row.base is not None for row in rows):
        lines += ["**No case is slower than allowed.**", ""]
    elif not rows and not missing:
        lines += ["No measured crate is affected.", ""]
    if new := {(row.crate, row.case) for row in rows if row.base is None}:
        total = len({(row.crate, row.case) for row in rows})
        lines += [f"⚠️ {len(new)} of {total} cases couldn't be measured on the base and weren't compared.", ""]
    return [f"## {mark} Performance gate", "", *lines]


def summarize(reports: list[Report], *, gate_failed: bool = False) -> str:
    """Return one report on all architectures as markdown, with the details as far as they fit into a comment."""
    crates = list(dict.fromkeys(crate for report in reports for crate in report.thresholds))
    head = overall_verdict(reports, gate_failed=gate_failed)
    if crates:
        overview = [[crate, *(overview_cell(report, crate) for report in reports)] for crate in crates]
        head += table(["Crate", *(report.arch for report in reports)], ":---:", overview)
        head += ["Median change in executed instructions, with the range of all cases below it. Less is better.", ""]
    base = next((report.base for report in reports if report.base), "")
    foot = [f"Compared with {base}.", ""] if crates else []
    full, short = (
        [line for crate in crates for line in crate_details(reports, crate, counts=counts)] for counts in (True, False)
    )
    note = "is too long for a comment. It is in the job summaries of the run.\n"
    texts = [
        "\n".join([*head, *details, *foot])
        for details in (full, [*short, f"The table of instruction counts {note}"], [f"The table of cases {note}"])
    ]
    return next((text for text in texts if len(text) <= MAX_COMMENT), texts[-1])


def read_report(path: Path) -> Report:
    """Return the results in a file named after the architecture, which is empty or missing if there are none."""
    if not path.is_file() or not path.stat().st_size:
        return Report(path.stem)
    results = json.loads(path.read_text(encoding="utf-8"))
    return Report(**{**results, "rows": [Row(**row) for row in results["rows"]]})


def finish(report: Report, opts: argparse.Namespace) -> int:
    """Report the results and return the exit status."""
    text = render(report)
    print(text)
    if opts.markdown:
        opts.markdown.write_text(text, encoding="utf-8")
    if opts.json:
        opts.json.write_text(json.dumps(asdict(report)), encoding="utf-8")
    return int(not report.report_only and any(report.failed(crate) for crate in report.thresholds))


def threshold_option(text: str) -> float:
    """Return the threshold given on the command line."""
    try:
        return valid_threshold(float(text))
    except ValueError as error:
        raise argparse.ArgumentTypeError(str(error)) from error


def parse_args() -> argparse.Namespace:
    """Return the options."""
    parser = argparse.ArgumentParser(description=(__doc__ or "").partition("\n")[0])
    parser.add_argument("--base", default="origin/main", help="compare with where HEAD forked from this revision")
    parser.add_argument(
        "--threshold",
        type=threshold_option,
        help=f"largest allowed increase in percent, instead of that of each crate (default: {DEFAULT_THRESHOLD:g})",
    )
    parser.add_argument("--report-only", action="store_true", help="report cases over the threshold without failing")
    parser.add_argument("--markdown", type=Path, help="write the report to this file too")
    parser.add_argument("--json", type=Path, help="write the results to this file for --summarize")
    parser.add_argument(
        "--summarize",
        type=Path,
        nargs="+",
        metavar="FILE",
        help="only print one report on the results in these files, named <architecture>.json",
    )
    parser.add_argument("--gate-failed", action="store_true", help="with --summarize, tell that a measuring job failed")
    parser.add_argument("--list-affected", action="store_true", help="only print the names of the affected crates")
    # The directory with the sources of both sides, when running in the container.
    parser.add_argument("--prepared", type=Path, help=argparse.SUPPRESS)
    return parser.parse_args()


def main() -> int:
    """Run the gate and return the exit status."""
    opts = parse_args()
    if opts.summarize:
        print(summarize([read_report(path) for path in opts.summarize], gate_failed=opts.gate_failed))
        return 0
    if opts.prepared:
        results = [asdict(row) for row in measure_prepared(opts.prepared)]
        (opts.prepared / ROWS).write_text(json.dumps(results), encoding="utf-8")
        return 0

    commit = git("merge-base", "HEAD", opts.base).strip()
    with tempfile.TemporaryDirectory(prefix="perf-gate-") as tmp:
        workdir = Path(tmp).resolve()
        base, head = workdir / "base", workdir / "head"
        extract(commit, base)
        snapshot(head)
        crates = affected_crates(base, head)
        if opts.list_affected:
            print(*(crate.name for crate in crates), sep="\n")
            return 0
        if not crates:
            return finish(Report(architecture(), commit, opts.report_only), opts)
        for crate in crates:
            shutil.copytree(base, workdir / "bases" / crate.name)
        if shutil.which("valgrind"):
            rows = measure_prepared(workdir)
        elif sys.platform != "linux" and shutil.which("docker"):
            rows = measure_in_docker(workdir)
        else:
            sys.exit("Install valgrind on Linux, or Docker elsewhere.")
    thresholds = {crate.name: crate.threshold if opts.threshold is None else opts.threshold for crate in crates}
    return finish(Report(architecture(), commit, opts.report_only, thresholds, rows), opts)


if __name__ == "__main__":
    sys.exit(main())
