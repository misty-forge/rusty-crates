use std::{error::Error, process::Command};

use crate::process;

pub(crate) fn run(options: &[&str]) -> Result<(), Box<dyn Error>> {
    process::run(&mut catalog_command(options))
}

pub(crate) fn list() -> Result<(), Box<dyn Error>> {
    process::run_quietly(&mut catalog_command(&["--list"]))
}

fn catalog_command(options: &[&str]) -> Command {
    let mut command = Command::new("cargo");
    command
        .args(["run", "--locked", "-q", "-p", "workspace-catalog", "--"])
        .args(options);
    command
}
