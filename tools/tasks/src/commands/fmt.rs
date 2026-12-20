use std::process::Command;

pub(crate) fn new(options: &[&str]) -> [Command; 2] {
    let mut rust = Command::new("cargo");
    rust.args(["fmt", "--all"]).args(options);
    let mut toml = Command::new("tombi");
    toml.arg("format").args(options);
    [rust, toml]
}
