#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///

"""Finalize parallel Coveralls uploads only when every crate reports the same build."""

import json
import os
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor


def build_url(output: str) -> str:
    """Read the single successful parallel upload response from the reporter log."""
    prefix = "✅ API Response: "
    responses = [line.removeprefix(prefix) for line in output.splitlines() if line.startswith(prefix)]
    if len(responses) != 1:
        msg = f"expected one Coveralls response, got {len(responses)}"
        raise ValueError(msg)
    response = json.loads(responses[0])
    if isinstance(response, dict) and response.get("message") == "Coverage for parallel build uploaded":
        url = response.get("url")
        if isinstance(url, str) and re.fullmatch(r"https://coveralls\.io/builds/[1-9][0-9]*", url):
            return url
    msg = f"invalid parallel upload response: {response!r}"
    raise ValueError(msg)


def upload(crate: str) -> str | None:
    """Upload one flag and log its result alongside its crate."""
    result = subprocess.run(
        ["coveralls", "report", "--format", "lcov", f"coverage/{crate}.lcov"],
        env={**os.environ, "COVERALLS_PARALLEL": "true", "COVERALLS_FLAG_NAME": crate},
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        check=False,
    )
    print(f"{crate} (exit {result.returncode}):\n{result.stdout}", flush=True)
    if result.returncode:
        return None
    try:
        return build_url(result.stdout)
    except ValueError as error:
        print(f"{crate}: {error}", file=sys.stderr)
        return None


def publish(crates: object) -> None:
    """Let one upload establish the build before starting the remaining uploads."""
    if not isinstance(crates, list) or not crates or not all(isinstance(name, str) and name for name in crates):
        sys.exit("Expected a nonempty list of crate names")
    if len(set(crates)) != len(crates):
        sys.exit("Duplicate crate names")
    first, *remaining = crates
    build = upload(first)
    if not build:
        sys.exit(f"Cannot establish Coveralls build for {first}")
    with ThreadPoolExecutor() as pool:
        results = dict(zip(remaining, pool.map(upload, remaining), strict=True))
    if any(url != build for url in results.values()):
        summary = "\n".join(f"{crate}: {url or 'upload failed or invalid response'}" for crate, url in results.items())
        sys.exit(f"Incomplete or split Coveralls build:\n{first}: {build}\n{summary}")
    subprocess.run(["coveralls", "done"], check=True)


if __name__ == "__main__":
    publish(json.loads(os.environ["CRATES"]))
