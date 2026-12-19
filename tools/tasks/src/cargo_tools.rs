use std::{
    error::Error,
    process::{Command, Stdio},
};

use super::run;

#[derive(Clone, Copy)]
pub(super) struct CargoTool(&'static str);

impl CargoTool {
    pub(super) const NEXTEST: Self = Self("nextest");
    pub(super) const HACK: Self = Self("hack");
    pub(super) const LLVM_COV: Self = Self("llvm-cov");
    pub(super) const DENY: Self = Self("deny");
    pub(super) const SEMVER_CHECKS: Self = Self("semver-checks");

    pub(super) fn install_all() -> Result<(), Box<dyn Error>> {
        for tool in [
            Self::NEXTEST,
            Self::HACK,
            Self::LLVM_COV,
            Self::DENY,
            Self::SEMVER_CHECKS,
        ] {
            tool.ensure_installed()?;
        }
        Ok(())
    }

    pub(super) fn run(self, args: &[&str]) -> Result<(), Box<dyn Error>> {
        self.ensure_installed()?;
        run(self.command().args(args))
    }

    fn command(self) -> Command {
        let mut command = Command::new("cargo");
        command.arg(self.0);
        command
    }

    fn ensure_installed(self) -> Result<(), Box<dyn Error>> {
        if self.available()? {
            return Ok(());
        }
        let package = format!("cargo-{}", self.0);
        run(Command::new("cargo").args(["install", &package]))?;
        if !self.available()? {
            return Err(format!(
                "installed {package}, but cargo {} --version still fails. Check that the Cargo install root's bin directory is on PATH and the tool can run.",
                self.0
            )
            .into());
        }
        Ok(())
    }

    fn available(self) -> std::io::Result<bool> {
        Ok(self
            .command()
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?
            .success())
    }
}

pub(super) fn ensure_llvm_tools() -> Result<(), Box<dyn Error>> {
    let components = Command::new("rustup")
        .args(["component", "list", "--installed"])
        .output()?;
    if !components.status.success() {
        return Err(format!(
            "could not list installed Rust components: {}",
            String::from_utf8_lossy(&components.stderr).trim()
        )
        .into());
    }
    if !String::from_utf8_lossy(&components.stdout)
        .lines()
        .any(|component| component.starts_with("llvm-tools-"))
    {
        run(Command::new("rustup").args(["component", "add", "llvm-tools-preview"]))?;
    }
    Ok(())
}
