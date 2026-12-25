use std::process::Command;

pub(crate) fn new(options: impl IntoIterator<Item = String>) -> Command {
    let mut command = Command::new("uv");
    command
        .args(["run", "--script", ".github/scripts/perf-gate.py"])
        .args(options);
    command
}
