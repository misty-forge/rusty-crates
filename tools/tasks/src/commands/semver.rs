use std::error::Error;

use crate::cargo::tools::CargoTool;

pub(crate) fn run(package: &str) -> Result<(), Box<dyn Error>> {
    CargoTool::SEMVER_CHECKS.run(&["-p", package])
}
