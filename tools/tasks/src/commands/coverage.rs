use std::process::Command;

use crate::cargo::tools::CargoTool;

pub(crate) fn new() -> Command {
    let mut command = CargoTool::LLVM_COV.command();
    command.args([
        "--workspace",
        "--locked",
        "--exclude-from-report",
        "workspace-tasks",
        "--lcov",
        "--output-path",
        "target/lcov.info",
    ]);
    command
}
