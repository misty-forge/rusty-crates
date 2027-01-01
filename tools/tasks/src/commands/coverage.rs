use std::{path::Path, process::Command};

use crate::cargo::tools::CargoTool;

/// The path of the LCOV report that `just coverage` leaves, from the workspace root.
pub(crate) const REPORT: &str = "target/lcov.info";

/// Git pathspecs of the Rust sources that belong in the report.
/// The packages in the excluded directories are left out of it, see [`new`].
pub(crate) const SOURCES: [&str; 3] = ["*.rs", ":(exclude)benchmarks/", ":(exclude)tools/"];

/// Measures the workspace and writes the LCOV report to `report`.
pub(crate) fn new(report: &Path) -> Command {
    let mut command = CargoTool::LLVM_COV.command();
    command.args([
        "--workspace",
        "--locked",
        "--exclude-from-report",
        "workspace-tasks",
        "--exclude-from-report",
        "workspace-catalog",
        "--exclude-from-report",
        "workspace-readme-versions",
        "--lcov",
        "--output-path",
    ]);
    command.arg(report);
    command
}
