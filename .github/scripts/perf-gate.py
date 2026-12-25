#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Compare the number of instructions that the crates execute with those of a base revision.

The gate covers each package in `benchmarks/<name>` with benchmark targets named `perf_gate` or `perf_gate_<suffix>`,
its workloads. A workload prints the names of its cases with `--list`, one per line, and runs a case a fixed number of
times when given its name. It fails if the crate gives a wrong result.

The working tree is compared with the commit where HEAD forked from the base revision. Both sides run the workloads of
the working tree and are built with its toolchain. Each case runs once on each side under cachegrind, whose counts
repeat closely. A case that can't be built or doesn't succeed on the base in time is reported as new. The check fails
when any other case exceeds its base by more than the threshold.

Only crates affected by the changes are measured. Valgrind runs on Linux, elsewhere the measurement runs in Docker.
"""

import argparse
import json
import math
import os
import re
import shutil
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
# Seconds for a case to finish on the base without valgrind. Cases take a fraction of a second, and one that exceeds
# this, as before a fix of a quadratic algorithm, would take too long under valgrind.
BASE_TIMEOUT = 10
# Where the container leaves the results, next to the base sources.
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


@dataclass(frozen=True)
class Row:
    """The instruction counts of a case, without one for the base if the case is new."""

    crate: str
    case: str
    base: int | None
    head: int

    def change(self) -> str:
        """Return the change from the base in percent."""
        return "new" if self.base is None else f"{self.head / self.base - 1:+.2%}"

    def exceeds(self, threshold: float) -> bool:
        """Check whether the count grew by more than the threshold in percent."""
        return self.base is not None and self.head > self.base * (1 + threshold / 100)


# --- selection


def git(*args: str) -> str:
    """Return the output of a git command in the repository."""
    return subprocess.check_output(["git", *args], cwd=ROOT, encoding="utf-8")


def read_workspace(root: Path) -> tuple[list[Crate], dict[str, str]]:
    """Return the crates under the gate and the directory of each workspace package.

    Reads the manifests instead of asking Cargo, as CI has no toolchain unless there is something to measure.
    """
    crates, directories = [], {}
    for member in tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["members"]:
        manifest = tomllib.loads((root / member / "Cargo.toml").read_text(encoding="utf-8"))
        package = manifest["package"]["name"]
        directories[package] = member
        workloads = tuple(b["name"] for b in manifest.get("bench", []) if WORKLOAD.fullmatch(b["name"]))
        if member.startswith("benchmarks/") and workloads:
            crates.append(Crate(Path(member).name, package, member, workloads))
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


def affected_crates(base: str) -> list[Crate]:
    """Return the crates to measure for the difference between a commit and the working tree."""
    crates, directories = read_workspace(ROOT)
    changed = git("diff", "--name-only", "--no-renames", "-z", base).split("\0")
    changed += git("ls-files", "--others", "--exclude-standard", "-z").split("\0")
    manifests, locks = (
        (tomllib.loads(git("show", f"{base}:{name}")), tomllib.loads((ROOT / name).read_text(encoding="utf-8")))
        for name in ("Cargo.toml", "Cargo.lock")
    )
    if any(path.startswith(SHARED_INPUTS) for path in changed) or (
        without_members(manifests[0]) != without_members(manifests[1])
    ):
        return crates
    return [crate for crate in crates if is_affected(crate, changed, directories, locks)]


# --- builds


def relax_path_requirements(manifest: str) -> str:
    """Let the path dependencies of a manifest have any version, as the base has older ones after a release."""
    relaxed = re.sub(
        r"^.*\bpath\s*=.*$",
        lambda line: re.sub(r'\bversion\s*=\s*"[^"]*"', 'version = "*"', line[0]),
        manifest,
        flags=re.MULTILINE,
    )
    dependencies = tomllib.loads(relaxed).get("dev-dependencies", {})
    for name, dependency in dependencies.items():
        # Otherwise, the base build would fail after a release and all cases would pass as new.
        if "path" in dependency and dependency.get("version", "*") != "*":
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


def build(source: Path, target: Path, crate: Crate, workload: str, *options: str) -> Path:
    """Build a workload and return its executable."""
    cmd = ["cargo", "bench", "--no-run", "--message-format=json-render-diagnostics", *options]
    cmd += [f"--package={crate.package}", f"--bench={workload}"]
    env = {**os.environ, "CARGO_TARGET_DIR": str(target)}
    output = subprocess.run(cmd, cwd=source, env=env, stdout=subprocess.PIPE, encoding="utf-8", check=True).stdout
    for message in map(json.loads, output.splitlines()):
        if message.get("executable") and message["target"]["name"] == workload:
            return Path(message["executable"])
    msg = f"cargo built no executable for {workload} of {crate.package}"
    raise RuntimeError(msg)


def build_base(source: Path, target: Path, crate: Crate, workload: str) -> Path | None:
    """Build a workload against the base, or return nothing if that doesn't work."""
    try:
        # Everything is downloaded already, so a failure comes from the code and not from the network.
        return build(source, target, crate, workload, "--offline")
    except subprocess.CalledProcessError:
        print(f"{crate.name}: {workload} can't be built against the base, so its cases are new", flush=True)
        return None


# --- measurement


def instructions(executable: Path, case: str) -> int:
    """Return the number of instructions that a case executes."""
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
    """Return the number of instructions of a case on the base, or nothing if it doesn't succeed there in time."""
    if executable is None:
        return None
    try:
        # Without valgrind first, which would hide whether the case or valgrind itself fails, and takes much longer.
        subprocess.run([str(executable), case], check=True, timeout=BASE_TIMEOUT)
    except (subprocess.CalledProcessError, subprocess.TimeoutExpired) as error:
        print(f"skipped on the base: {error}", flush=True)
        return None
    return instructions(executable, case)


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


def extract(commit: str, target: Path) -> None:
    """Write the files of a commit to a directory."""
    with tempfile.TemporaryDirectory() as tmp:
        archive = Path(tmp) / "base.tar"
        git("archive", "--format=tar", f"--output={archive}", commit)
        with tarfile.open(archive) as tar:
            tar.extractall(target, filter="data")


def measure_in_docker(bases: Path) -> list[Row]:
    """Run the measurement on prepared sources in a container."""
    cmd = ["docker", "run", "--rm", "--init", "-v", f"{ROOT}:/src:ro", "-v", f"{bases}:/bases", "-w", "/src"]
    cmd += ["-v", "rusty-crates-perf-gate-registry:/usr/local/cargo/registry"]
    cmd += ["-v", "rusty-crates-perf-gate-rustup:/usr/local/rustup"]
    script = "apt-get update -qq >/dev/null && apt-get install -y -qq valgrind >/dev/null"
    script += " && exec python3 .github/scripts/perf-gate.py --prepared=/bases"
    subprocess.run([*cmd, IMAGE, "bash", "-c", script], check=True)
    return [Row(**row) for row in json.loads((bases / ROWS).read_text(encoding="utf-8"))]


# --- report


def render(rows: list[Row], base: str, threshold: float, *, report_only: bool) -> str:
    """Return the verdict and the counts as markdown."""
    lines = ["## Performance gate", ""]
    if not rows:
        return "\n".join([*lines, "✅ No measured crate is affected.", ""])
    failed = sum(row.exceeds(threshold) for row in rows)
    new = sum(row.base is None for row in rows)
    if failed:
        verdict = f"{failed} of {len(rows)} cases exceed the base by more than {threshold:g}%"
        icon = "⚠️" if report_only else "❌"
        hint = "Reported only." if report_only else "Add the `perf-regression-accepted` label if this is intended."
        lines += [f"{icon} **{verdict}.** {hint}", ""]
    elif new < len(rows):
        lines += [f"✅ **No case exceeds the base by more than {threshold:g}%.**", ""]
    if new:
        lines += [f"⚠️ {new} of {len(rows)} cases couldn't be measured on the base and weren't compared.", ""]
    lines += [f"Instructions compared with {base}:", ""]
    lines += ["| Crate | Case | Base | Head | Change | |", "| --- | --- | ---: | ---: | ---: | --- |"]
    for row in rows:
        count = "" if row.base is None else f"{row.base:,}"
        mark = "❌" if row.exceeds(threshold) else ""
        case = row.case.replace("|", r"\|")
        lines.append(f"| {row.crate} | {case} | {count} | {row.head:,} | {row.change()} | {mark} |")
    return "\n".join([*lines, ""])


def finish(rows: list[Row], base: str, opts: argparse.Namespace) -> int:
    """Report the results and return the exit status."""
    text = render(rows, base, opts.threshold, report_only=opts.report_only)
    print(text)
    if opts.markdown:
        opts.markdown.write_text(text, encoding="utf-8")
    return int(not opts.report_only and any(row.exceeds(opts.threshold) for row in rows))


def parse_args() -> argparse.Namespace:
    """Return the options."""
    parser = argparse.ArgumentParser(description=(__doc__ or "").partition("\n")[0])
    parser.add_argument("--base", default="origin/main", help="compare with where HEAD forked from this revision")
    parser.add_argument("--threshold", type=float, default=1.0, help="largest allowed increase in percent")
    parser.add_argument("--report-only", action="store_true", help="report cases over the threshold without failing")
    parser.add_argument("--markdown", type=Path, help="write the report to this file too")
    parser.add_argument("--list-affected", action="store_true", help="only print the names of the affected crates")
    # The base sources for each affected crate, when running in the container.
    parser.add_argument("--prepared", type=Path, help=argparse.SUPPRESS)
    opts = parser.parse_args()
    if not math.isfinite(opts.threshold) or opts.threshold < 0:
        parser.error("--threshold must be a finite number that isn't negative")
    return opts


def main() -> int:
    """Run the gate and return the exit status."""
    opts = parse_args()
    if opts.prepared:
        crates = [crate for crate in read_workspace(ROOT)[0] if (opts.prepared / crate.name).is_dir()]
        results = [asdict(row) for row in measure(crates, ROOT, opts.prepared)]
        (opts.prepared / ROWS).write_text(json.dumps(results), encoding="utf-8")
        return 0

    base = git("merge-base", "HEAD", opts.base).strip()
    crates = affected_crates(base)
    if opts.list_affected:
        print(*(crate.name for crate in crates), sep="\n")
        return 0
    if not crates:
        return finish([], base, opts)
    has_valgrind = shutil.which("valgrind") is not None
    if not has_valgrind and (sys.platform == "linux" or not shutil.which("docker")):
        sys.exit("Install valgrind on Linux, or Docker elsewhere.")
    with tempfile.TemporaryDirectory(prefix="perf-gate-") as tmp:
        bases = Path(tmp).resolve()
        for crate in crates:
            extract(base, bases / crate.name)
        rows = measure(crates, ROOT, bases) if has_valgrind else measure_in_docker(bases)
    return finish(rows, base, opts)


if __name__ == "__main__":
    sys.exit(main())
