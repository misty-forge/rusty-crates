use std::{error::Error, path::Path, process::Command};

use crate::cargo::validate_crate_name;

pub(crate) fn commands(name: &str, directory: &Path) -> Result<[Command; 3], Box<dyn Error>> {
    validate_crate_name(name)?;

    let mut create = Command::new("cargo");
    create
        .args(["new", "--lib", "--vcs", "none"])
        .arg(directory);
    let mut check = Command::new("cargo");
    check.args(["check", "-p", name]);
    let mut format = Command::new("tombi");
    format
        .args(["format", "Cargo.toml"])
        .arg(directory.join("Cargo.toml"));
    Ok([create, check, format])
}
