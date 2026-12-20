use std::process::Command;

use crate::cargo::tools::CargoTool;

pub(crate) fn new(package: &str) -> Command {
    let mut command = CargoTool::SEMVER_CHECKS.command();
    command.args(["-p", package]);
    command
}
