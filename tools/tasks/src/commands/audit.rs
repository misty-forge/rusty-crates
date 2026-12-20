use std::error::Error;

use crate::cargo::tools::CargoTool;

pub(crate) fn run() -> Result<(), Box<dyn Error>> {
    CargoTool::DENY.run(&["check"])
}
