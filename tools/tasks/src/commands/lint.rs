use std::{error::Error, process::Command};

use crate::process::run as run_command;

pub(crate) fn run() -> Result<(), Box<dyn Error>> {
    run_command(Command::new("cargo").args([
        "clippy",
        "--locked",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ]))?;
    run_command(Command::new("tombi").args(["lint", "--error-on-warnings"]))
}
