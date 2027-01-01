//! Resolve or verify the version markers in the READMEs of workspace packages.
//!
//! - `update <base>` resolves the markers of the packages that are being released.
//! - `check <base>` verifies the READMEs of all packages.
//! - `check-package <name>` verifies that the README of a package is ready to publish.

mod workspace;

use std::{env, error::Error};

use workspace::Workspace;
use workspace_catalog::replace_file;
use workspace_readme_versions::{Package, Status, check, update};

const USAGE: &str = "expected `update <base>`, `check <base>` or `check-package <name>`";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let workspace = Workspace::load()?;
    match args[..] {
        ["update", base] => {
            let packages = workspace.compare(base)?;
            // Resolve everything before writing, so that an error leaves all files as they were.
            let updates: Vec<_> = collect(&packages, |package| {
                Ok(update(package)?.map(|readme| (package, readme)))
            })?;
            for (package, readme) in updates.into_iter().flatten() {
                replace_file(
                    &workspace.root().join(&package.path),
                    &package.readme,
                    &readme,
                )?;
                println!("{}", package.path);
            }
        }
        ["check", base] => {
            collect(&workspace.compare(base)?, check)?;
        }
        ["check-package", name] => {
            if let Some(mut package) = workspace.package(name)? {
                package.status = Status::Pending;
                check(&package)?;
            }
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

/// Processes all packages and reports the errors of all of them together.
fn collect<'a, T>(
    packages: &'a [Package],
    process: impl Fn(&'a Package) -> Result<T, String>,
) -> Result<Vec<T>, Box<dyn Error>> {
    let mut results = Vec::new();
    let mut failed = false;
    for package in packages {
        match process(package) {
            Ok(result) => results.push(result),
            Err(error) => {
                eprintln!("{error}");
                failed = true;
            }
        }
    }
    if failed {
        return Err("README versions are inconsistent".into());
    }
    Ok(results)
}
