use std::{error::Error, process::Command};

use crate::process;

pub(crate) fn run() -> Result<(), Box<dyn Error>> {
    process::run(
        Command::new("cargo")
            .args(["doc", "--locked", "--workspace", "--no-deps"])
            .env("RUSTDOCFLAGS", "-D warnings"),
    )
}
