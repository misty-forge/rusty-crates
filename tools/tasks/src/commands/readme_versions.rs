use std::process::Command;

pub(crate) fn new(action: &str, argument: &str) -> Command {
    let mut command = Command::new("cargo");
    command
        .args(["run", "--locked", "-q", "-p", "workspace-readme-versions"])
        .args(["--", action, argument]);
    command
}
