use std::{error::Error, process::Command};

use crate::process;

pub(crate) fn run(options: &[&str]) -> Result<(), Box<dyn Error>> {
    process::run(Command::new("cargo").args(["fmt", "--all"]).args(options))?;
    process::run(Command::new("tombi").arg("format").args(options))
}
