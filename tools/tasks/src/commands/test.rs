use std::process::Command;

use crate::cargo::tools::CargoTool;

pub(crate) fn new(package: &str) -> [Command; 2] {
    let selection = if package.is_empty() {
        &["--workspace"][..]
    } else {
        &["-p", package][..]
    };
    let mut nextest = CargoTool::NEXTEST.command();
    nextest
        .args(["run", "--no-tests", "warn", "--locked"])
        .args(selection);
    let mut doctests = Command::new("cargo");
    doctests.args(["test", "--locked", "--doc"]).args(selection);
    [nextest, doctests]
}
