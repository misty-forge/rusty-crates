use std::process::Command;

use crate::cargo::tools::CargoTool;

pub(crate) fn new() -> Command {
    let mut command = CargoTool::HACK.command();
    command.args(["check", "--locked", "--workspace", "--each-feature"]);
    command
}
