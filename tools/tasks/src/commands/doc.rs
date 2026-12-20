use std::{error::Error, process::Command};

use crate::process::run as run_command;

pub(crate) fn run() -> Result<(), Box<dyn Error>> {
    run_command(
        Command::new("cargo")
            .args(["doc", "--locked", "--workspace", "--no-deps"])
            .env("RUSTDOCFLAGS", "-D warnings"),
    )
}
