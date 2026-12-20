use std::{error::Error, process::Command};

use crate::{cargo::tools::CargoTool, process::run as run_command};

pub(crate) fn run(package: &str) -> Result<(), Box<dyn Error>> {
    let selection = if package.is_empty() {
        &["--workspace"][..]
    } else {
        &["-p", package][..]
    };
    let mut nextest_args = vec!["run", "--no-tests", "warn", "--locked"];
    nextest_args.extend_from_slice(selection);
    CargoTool::NEXTEST.run(&nextest_args)?;
    run_command(
        Command::new("cargo")
            .args(["test", "--locked", "--doc"])
            .args(selection),
    )
}
