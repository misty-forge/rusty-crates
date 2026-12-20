use std::process::Command;

pub(crate) fn new() -> Command {
    let mut command = Command::new("cargo");
    command
        .args(["doc", "--locked", "--workspace", "--no-deps"])
        .env("RUSTDOCFLAGS", "-D warnings");
    command
}
