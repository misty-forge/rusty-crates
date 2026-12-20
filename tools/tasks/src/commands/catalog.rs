use std::{error::Error, process::Command};

use crate::process::{run as run_command, run_quietly};

pub(crate) fn run(options: &[&str]) -> Result<(), Box<dyn Error>> {
    run_command(&mut catalog_command(options))
}

pub(crate) fn list() -> Result<(), Box<dyn Error>> {
    run_quietly(&mut catalog_command(&["--list"]))
}

fn catalog_command(options: &[&str]) -> Command {
    let mut command = Command::new("cargo");
    command
        .args(["run", "--locked", "-q", "-p", "workspace-catalog", "--"])
        .args(options);
    command
}
