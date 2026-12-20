//! Runs contributor commands from the justfile without a shell.

mod cargo;
mod commands;
mod process;

use std::{env, error::Error};

use commands::{
    audit, catalog, coverage, doc, features, fmt, lint, new, publish, semver, setup, test,
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let task = args.next().ok_or("expected a recipe command")?;
    // Just passes the recipe name before its positional arguments.
    let package = args.nth(1);
    match task.as_str() {
        "setup" => setup::run(),
        "fmt" => fmt::run(&[]),
        "lint" => lint::run(),
        "test" => test::run(&package.unwrap_or_default()),
        "doc" => doc::run(),
        "catalog" => catalog::run(&[]),
        "list" => catalog::list(),
        "fmt-check" => fmt::run(&["--check"]),
        "catalog-check" => catalog::run(&["--check"]),
        "features" => features::run(),
        "audit" => audit::run(),
        "coverage" => coverage::run(),
        "semver" => semver::run(&package.ok_or("expected a package name")?),
        "publish" | "publish-check" => publish::run(
            &package.ok_or("expected a package name")?,
            task == "publish-check",
        ),
        "new" => new::run(&package.ok_or("expected a package name")?),
        _ => Err(format!("unknown task {task:?}").into()),
    }
}
