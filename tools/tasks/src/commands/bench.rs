use std::process::Command;

/// Runs one benchmark of a crate, or all of them if `name` is empty.
pub(crate) fn new(package: &str, name: &str) -> Command {
    let mut command = Command::new("cargo");
    command.args(["bench", "--locked", "-p", &format!("{package}-bench")]);
    if !name.is_empty() {
        command.args(["--bench", name]);
    }
    command
}
