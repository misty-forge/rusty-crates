use std::{error::Error, process::Command};

use crate::process::run as run_command;

pub(crate) fn run(options: &[&str]) -> Result<(), Box<dyn Error>> {
    run_command(Command::new("cargo").args(["fmt", "--all"]).args(options))?;
    run_command(Command::new("tombi").arg("format").args(options))
}
