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
import subprocess
import sys
import tarfile
import tempfile
import tomllib
from collections.abc import Iterable
from concurrent.futures import ThreadPoolExecutor
from dataclasses import asdict, dataclass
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
# Where the container leaves the results, next to the sources.
ROWS = "rows.json"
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
        return "new" if self.base is None else f"{self.head / self.base - 1:+.2%}"

    def exceeds(self, threshold: float) -> bool:
        """Check whether the count grew by more than the threshold in percent, or beyond what can be measured."""
        if self.base is None:
            return False
        return self.head is None or self.head > self.base * (1 + threshold / 100)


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


def render(rows: list[Row], base: str, thresholds: dict[str, float], *, report_only: bool) -> str:
    """Return the verdict by the threshold of each crate and the counts as markdown."""
    lines = [f"## Performance gate on {platform.machine()}", ""]
    if not rows:
        return "\n".join([*lines, "✅ No measured crate is affected.", ""])
    failed = sum(row.exceeds(thresholds[row.crate]) for row in rows)
    new = sum(row.base is None for row in rows)
    if failed:
        verdict = f"{failed} of {len(rows)} cases exceed the base by more than the threshold"
        icon = "⚠️" if report_only else "❌"
        hint = "Reported only." if report_only else "Add the `perf-regression-accepted` label if this is intended."
        lines += [f"{icon} **{verdict}.** {hint}", ""]
    elif new < len(rows):
        lines += ["✅ **No case exceeds the base by more than the threshold.**", ""]
    if new:
        lines += [f"⚠️ {new} of {len(rows)} cases couldn't be measured on the base and weren't compared.", ""]
    lines += [f"Instructions compared with {base}:", ""]
    lines += [
        "| Crate | Case | Base | Head | Change | Threshold | |",
        "| --- | --- | ---: | ---: | ---: | ---: | --- |",
    ]
    for row in rows:
        base_count, head_count = ("" if count is None else f"{count:,}" for count in (row.base, row.head))
        threshold = thresholds[row.crate]
        mark = "❌" if row.exceeds(threshold) else ""
        case = row.case.replace("|", r"\|")
        lines.append(
            f"| {row.crate} | {case} | {base_count} | {head_count} | {row.change()} | {threshold:g}% | {mark} |"
        )
    return "\n".join([*lines, ""])


def finish(rows: list[Row], base: str, thresholds: dict[str, float], opts: argparse.Namespace) -> int:
    """Report the results and return the exit status."""
    text = render(rows, base, thresholds, report_only=opts.report_only)
    print(text)
    if opts.markdown:
        opts.markdown.write_text(text, encoding="utf-8")
    return int(not opts.report_only and any(row.exceeds(thresholds[row.crate]) for row in rows))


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
    parser.add_argument("--list-affected", action="store_true", help="only print the names of the affected crates")
    # The directory with the sources of both sides, when running in the container.
    parser.add_argument("--prepared", type=Path, help=argparse.SUPPRESS)
    return parser.parse_args()


def main() -> int:
    """Run the gate and return the exit status."""
    opts = parse_args()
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
            return finish([], commit, {}, opts)
        for crate in crates:
            shutil.copytree(base, workdir / "bases" / crate.name)
        if shutil.which("valgrind"):
            rows = measure_prepared(workdir)
        elif sys.platform != "linux" and shutil.which("docker"):
            rows = measure_in_docker(workdir)
        else:
            sys.exit("Install valgrind on Linux, or Docker elsewhere.")
    thresholds = {crate.name: crate.threshold if opts.threshold is None else opts.threshold for crate in crates}
    return finish(rows, commit, thresholds, opts)


if __name__ == "__main__":
    sys.exit(main())
