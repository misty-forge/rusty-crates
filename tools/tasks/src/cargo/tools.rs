use std::{
    error::Error,
    process::{Command, Stdio},
};

use crate::process::run;

#[derive(Clone, Copy)]
pub(crate) struct CargoTool(&'static str);

impl CargoTool {
    const BINSTALL: Self = Self("binstall");
    pub(crate) const NEXTEST: Self = Self("nextest");
    pub(crate) const HACK: Self = Self("hack");
    pub(crate) const LLVM_COV: Self = Self("llvm-cov");
    pub(crate) const DENY: Self = Self("deny");
    pub(crate) const SEMVER_CHECKS: Self = Self("semver-checks");

    pub(crate) fn install_all() -> Result<(), Box<dyn Error>> {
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

    pub(crate) fn run(self, args: &[&str]) -> Result<(), Box<dyn Error>> {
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
        if !Self::BINSTALL.available()? {
            run(Command::new("cargo").args(["install", "--locked", "cargo-binstall"]))?;
            Self::BINSTALL.verify_installed("cargo-binstall")?;
        }
        // Binstall can skip a package recorded in Cargo's metadata even when its binary is missing.
        run(Self::BINSTALL.command().args([
            "--no-confirm",
            "--force",
            "--disable-strategies",
            "compile",
            &package,
        ]))?;
        self.verify_installed(&package)
    }

    fn verify_installed(self, package: &str) -> Result<(), Box<dyn Error>> {
        if !self.available()? {
            return Err(format!(
                "installed {package}, but cargo {} {} still fails. Check that the Cargo install root's bin directory is on PATH and the tool can run.",
                self.0,
                self.version_flag()
            )
            .into());
        }
        Ok(())
    }

    fn available(self) -> std::io::Result<bool> {
        Ok(self
            .command()
            .arg(self.version_flag())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?
            .success())
    }

    fn version_flag(self) -> &'static str {
        match self.0 {
            // Binstall uses --version to select the package version to install.
            "binstall" => "-V",
            _ => "--version",
        }
    }
}

pub(crate) fn ensure_llvm_tools() -> Result<(), Box<dyn Error>> {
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
