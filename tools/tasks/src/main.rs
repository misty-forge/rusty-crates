//! Runs contributor commands from the justfile without a shell.

mod cargo;
mod command;
mod commands;
mod scaffold;

use std::{env, error::Error, path::Path};

use cargo::tools::{CargoTool, ensure_llvm_tools};
use command::{CommandExt, run_all};
use commands::{
    audit, bench, catalog, coverage, doc, features, fmt, lint, new, perf_gate, publish,
    readme_versions, semver, test, uncovered,
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let task = args.next().ok_or("expected a recipe command")?;
    // Just passes the recipe name before its positional arguments.
    let argument = args.nth(1);
    match task.as_str() {
        "setup" => {
            CargoTool::install_all()?;
            ensure_llvm_tools()
        }
        "fmt" => run_all(fmt::new(&[])),
        "lint" => run_all(lint::new()),
        "test" => {
            CargoTool::NEXTEST.ensure_installed()?;
            run_all(test::new(&argument.unwrap_or_default()))
        }
        "doc" => doc::new().run(),
        "catalog" => catalog::new(&[]).run(),
        "list" => catalog::new(&["--list"]).run_quietly(),
        "fmt-check" => run_all(fmt::new(&["--check"])),
        "catalog-check" => catalog::new(&["--check"]).run(),
        "features" => {
            CargoTool::HACK.ensure_installed()?;
            features::new().run()
        }
        "audit" => {
            CargoTool::DENY.ensure_installed()?;
            audit::new().run()
        }
        "coverage" => {
            ensure_llvm_tools()?;
            CargoTool::LLVM_COV.ensure_installed()?;
            coverage::new(Path::new(coverage::REPORT)).run()
        }
        "uncovered" => {
            let base = argument.ok_or("expected a base commit or branch")?;
            ensure_llvm_tools()?;
            CargoTool::LLVM_COV.ensure_installed()?;
            uncovered::run(&base)
        }
        "bench" => {
            let package = argument.ok_or("expected a package name")?;
            bench::new(&package, &args.next().unwrap_or_default()).run()
        }
        "perf-gate" => perf_gate::new(argument.into_iter().chain(args)).run(),
        "semver" => {
            let package = argument.ok_or("expected a package name")?;
            CargoTool::SEMVER_CHECKS.ensure_installed()?;
            semver::new(&package).run()
        }
        "readme-versions" | "readme-versions-check" => {
            let base = argument.ok_or("expected a base commit or branch")?;
            let action = if task == "readme-versions" {
                "update"
            } else {
                "check"
            };
            readme_versions::new(action, &base).run()
        }
        "publish" | "publish-check" => {
            let package = argument.ok_or("expected a package name")?;
            let publish = publish::new(&package, task == "publish-check")?;
            run_all([readme_versions::new("check-package", &package), publish])
        }
        "new" => {
            let name = argument.ok_or("expected a package name")?;
            let directory = Path::new("crates").join(&name);
            let [mut create, check, format] = new::commands(&name, &directory)?;
            create.run()?;
            scaffold::write_files(&name, &directory)?;
            run_all([check, format])
        }
        _ => Err(format!("unknown task {task:?}").into()),
    }
}
