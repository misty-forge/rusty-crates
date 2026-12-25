use std::process::Command;

use crate::cargo::tools::CargoTool;

/// The path of the LCOV report from the workspace root.
pub(crate) const REPORT: &str = "target/lcov.info";

pub(crate) fn new() -> Command {
    let mut command = CargoTool::LLVM_COV.command();
    command.args([
        "--workspace",
        "--locked",
        "--exclude-from-report",
        "workspace-tasks",
        "--exclude-from-report",
        "workspace-catalog",
        "--lcov",
        "--output-path",
        REPORT,
    ]);
    command
}
