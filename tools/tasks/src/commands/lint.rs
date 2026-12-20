use std::{error::Error, process::Command};

use crate::process;

pub(crate) fn run() -> Result<(), Box<dyn Error>> {
    process::run(Command::new("cargo").args([
        "clippy",
        "--locked",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ]))?;
    process::run(Command::new("tombi").args(["lint", "--error-on-warnings"]))
}
