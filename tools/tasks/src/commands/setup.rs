use std::error::Error;

use crate::cargo::tools::{CargoTool, ensure_llvm_tools};

pub(crate) fn run() -> Result<(), Box<dyn Error>> {
    CargoTool::install_all()?;
    ensure_llvm_tools()
}
