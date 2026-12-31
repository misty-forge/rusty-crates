#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///

"""Exercise the Coveralls publication gate with a fake reporter."""

import runpy
import subprocess
import unittest
from pathlib import Path
from threading import Barrier
from typing import override
from unittest.mock import patch

SUCCESS = (
    '✅ API Response: {"message":"Coverage for parallel build uploaded","url":"https://coveralls.io/builds/84062528"}'
)


class PublishTest(unittest.TestCase):
    """Observe reporter commands including finalization."""

    @override
    def setUp(self) -> None:
        """Start with two successful uploads."""
        self.responses = dict.fromkeys(["first", "second"], SUCCESS)
        self.calls: list[str] = []
        self.failed = ""
        self.barrier: Barrier | None = None
        self.publish = runpy.run_path(str(Path(__file__).with_name("publish-coverage.py")))["publish"]
        self.enterContext(patch("subprocess.run", side_effect=self.report))

    def report(
        self, args: list[str], *, env: dict[str, str] | None = None, check: bool, **_kwargs: object
    ) -> subprocess.CompletedProcess[str]:
        """Return output for the requested flag."""
        if env is None:
            self.assertEqual(args, ["coveralls", "done"])
            self.calls.append("done")
            result = subprocess.CompletedProcess[str](args, int(self.failed == "done"))
            if check:
                result.check_returncode()
            return result
        crate = env["COVERALLS_FLAG_NAME"]
        self.assertEqual(env["COVERALLS_PARALLEL"], "true")
        self.assertEqual(args, ["coveralls", "report", "--format", "lcov", f"coverage/{crate}.lcov"])
        if self.barrier and crate != "first":
            self.barrier.wait(timeout=5)
        self.calls.append(crate)
        return subprocess.CompletedProcess(args, int(crate == self.failed), self.responses[crate])

    def test_matching(self) -> None:
        """Finalize after all matching reports."""
        self.barrier = Barrier(2)
        self.responses["third"] = SUCCESS
        self.publish(list(self.responses))
        self.assertEqual(self.calls[0], "first")
        self.assertCountEqual(self.calls[1:-1], ["second", "third"])
        self.assertEqual(self.calls[-1], "done")

    def test_single(self) -> None:
        """Finalize even with no remaining reports."""
        self.publish(["first"])
        self.assertEqual(self.calls, ["first", "done"])

    def test_failed_finalization(self) -> None:
        """Keep badge publication blocked when done fails."""
        self.failed = "done"
        with self.assertRaises(subprocess.CalledProcessError):
            self.publish(["first"])

    def test_split(self) -> None:
        """Show both builds and their crates without finalizing."""
        self.responses["third"] = SUCCESS.replace("84062528", "84062529")
        with self.assertRaisesRegex(SystemExit, r"(?s)first: .*84062528.*third: .*84062529"):
            self.publish(list(self.responses))
        self.assertNotIn("done", self.calls)

    def test_invalid(self) -> None:
        """Reject missing, malformed, ambiguous and unsuccessful responses."""
        for output in (
            "",
            "✅ API Response: {",
            SUCCESS.replace("84062528", "bad"),
            SUCCESS + "\n" + SUCCESS,
            SUCCESS.replace("Coverage for parallel build uploaded", "upload failed"),
            SUCCESS,
        ):
            with self.subTest(output=output), self.assertRaisesRegex(SystemExit, "second"):
                self.responses["second"] = output
                self.failed = "second" if output == SUCCESS else ""
                self.publish(list(self.responses))
        self.assertNotIn("done", self.calls)

    def test_missing_first(self) -> None:
        """Stop before fan-out when the first upload has no response."""
        self.responses["first"] = ""
        with self.assertRaisesRegex(SystemExit, "first"):
            self.publish(list(self.responses))
        self.assertEqual(self.calls, ["first"])


if __name__ == "__main__":
    unittest.main()
