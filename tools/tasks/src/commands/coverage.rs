use std::error::Error;

use crate::cargo::tools::{CargoTool, ensure_llvm_tools};

pub(crate) fn run() -> Result<(), Box<dyn Error>> {
    ensure_llvm_tools()?;
    CargoTool::LLVM_COV.run(&[
        "--workspace",
        "--locked",
        "--exclude-from-report",
        "workspace-tasks",
        "--lcov",
        "--output-path",
        "target/lcov.info",
    ])
}
