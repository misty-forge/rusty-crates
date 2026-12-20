use std::process::Command;

use crate::cargo::tools::CargoTool;

pub(crate) fn new() -> Command {
    let mut command = CargoTool::DENY.command();
    command.args(["check"]);
    command
}
