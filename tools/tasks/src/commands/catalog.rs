use std::process::Command;

pub(crate) fn new(options: &[&str]) -> Command {
    let mut command = Command::new("cargo");
    command
        .args(["run", "--locked", "-q", "-p", "workspace-catalog", "--"])
        .args(options);
    command
}
