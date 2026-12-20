use std::process::Command;

pub(crate) fn new() -> [Command; 2] {
    let mut rust = Command::new("cargo");
    rust.args([
        "clippy",
        "--locked",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ]);
    let mut toml = Command::new("tombi");
    toml.args(["lint", "--error-on-warnings"]);
    [rust, toml]
}
