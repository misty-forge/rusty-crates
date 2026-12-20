use std::{error::Error, process::Command};

use crate::{cargo::validate_crate_name, process::run as run_command};

pub(crate) fn run(package: &str, dry_run: bool) -> Result<(), Box<dyn Error>> {
    run_command(&mut publish_command(package, dry_run)?)
}

fn publish_command(package: &str, dry_run: bool) -> Result<Command, Box<dyn Error>> {
    validate_crate_name(package)?;
    let mut command = Command::new("cargo");
    command.args(["publish", "--locked", "--registry", "crates-io"]);
    if dry_run {
        command.arg("--dry-run");
    }
    command.args(["--package", package]);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::publish_command;

    #[test]
    fn publish_commands_target_one_crate_on_crates_io() {
        for dry_run in [false, true] {
            let command = publish_command("example-crate", dry_run).unwrap();
            let mut expected = vec!["publish", "--locked", "--registry", "crates-io"];
            if dry_run {
                expected.push("--dry-run");
            }
            expected.extend(["--package", "example-crate"]);
            assert_eq!(command.get_program(), "cargo");
            assert!(command.get_args().eq(expected));
        }
    }

    #[test]
    fn publish_rejects_package_patterns() {
        for package in ["", "*", "example-?", "example-[ab]"] {
            assert!(publish_command(package, false).is_err(), "{package:?}");
            assert!(publish_command(package, true).is_err(), "{package:?}");
        }
    }
}
