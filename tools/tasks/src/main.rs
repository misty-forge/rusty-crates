//! Runs contributor commands from the justfile without a shell.

mod cargo_tools;

use std::{env, error::Error, ffi::OsStr, fs, io::Write, path::Path, process::Command};

use cargo_tools::{CargoTool, ensure_llvm_tools};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let task = args.next().ok_or("expected a recipe command")?;
    // Just passes the recipe name before its positional arguments.
    let package = args.nth(1);
    match task.as_str() {
        "setup" => setup(),
        "fmt" => format(&[]),
        "lint" => lint(),
        "test" => test(&package.unwrap_or_default()),
        "doc" => run(Command::new("cargo")
            .args(["doc", "--locked", "--workspace", "--no-deps"])
            .env("RUSTDOCFLAGS", "-D warnings")),
        "catalog" => run(&mut catalog_command(&[])),
        "list" => run_quietly(&mut catalog_command(&["--list"])),
        "fmt-check" => format(&["--check"]),
        "catalog-check" => run(&mut catalog_command(&["--check"])),
        "features" => CargoTool::HACK.run(&["check", "--locked", "--workspace", "--each-feature"]),
        "audit" => CargoTool::DENY.run(&["check"]),
        "coverage" => coverage(),
        "semver" => {
            CargoTool::SEMVER_CHECKS.run(&["-p", &package.ok_or("expected a package name")?])
        }
        "publish" | "publish-check" => run(&mut publish_command(
            &package.ok_or("expected a package name")?,
            task == "publish-check",
        )?),
        "new" => new_crate(&package.ok_or("expected a package name")?),
        _ => Err(format!("unknown task {task:?}").into()),
    }
}

fn setup() -> Result<(), Box<dyn Error>> {
    CargoTool::install_all()?;
    ensure_llvm_tools()
}

fn format(options: &[&str]) -> Result<(), Box<dyn Error>> {
    run(Command::new("cargo").args(["fmt", "--all"]).args(options))?;
    run(Command::new("cargo")
        .args(["fmt", "--manifest-path", "tools/tasks/Cargo.toml"])
        .args(options))?;
    run(Command::new("tombi").arg("format").args(options))
}

fn lint() -> Result<(), Box<dyn Error>> {
    let options = ["--all-targets", "--", "-D", "warnings"];
    run(Command::new("cargo")
        .args(["clippy", "--locked", "--workspace"])
        .args(options))?;
    run(Command::new("cargo")
        .args([
            "clippy",
            "--locked",
            "--manifest-path",
            "tools/tasks/Cargo.toml",
        ])
        .args(options))?;
    run(Command::new("tombi").args(["lint", "--error-on-warnings"]))
}

fn catalog_command(options: &[&str]) -> Command {
    let mut command = Command::new("cargo");
    command
        .args(["run", "--locked", "-q", "-p", "workspace-catalog", "--"])
        .args(options);
    command
}

fn run(command: &mut Command) -> Result<(), Box<dyn Error>> {
    eprintln!("{}", command_line(command));
    run_quietly(command)
}

fn run_quietly(command: &mut Command) -> Result<(), Box<dyn Error>> {
    let status = command
        .status()
        .map_err(|error| format!("could not run {command:?}: {error}"))?;
    if !status.success() {
        return Err(format!("{command:?} failed with {status}").into());
    }
    Ok(())
}

fn command_line(command: &Command) -> String {
    let mut line = String::new();
    for (key, value) in command
        .get_envs()
        .filter_map(|(key, value)| Some((key, value?)))
    {
        let key = key.to_string_lossy();
        if cfg!(windows) {
            let value = value.to_string_lossy().replace('\'', "''");
            line.push_str(&format!("$env:{key} = '{value}'; "));
        } else {
            line.push_str(&format!("{key}={} ", command_word(value)));
        }
    }
    let program = command_word(command.get_program());
    if cfg!(windows) && program.starts_with('\'') {
        line.push_str("& ");
    }
    line.push_str(&program);
    for arg in command.get_args() {
        line.push(' ');
        line.push_str(&command_word(arg));
    }
    line
}

fn command_word(word: &OsStr) -> String {
    let word = word.to_string_lossy();
    if !word.is_empty()
        && word
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_/.:=".contains(&byte))
    {
        return word.into_owned();
    }
    let escape = if cfg!(windows) { "''" } else { "'\\''" };
    format!("'{}'", word.replace('\'', escape))
}

fn coverage() -> Result<(), Box<dyn Error>> {
    ensure_llvm_tools()?;
    CargoTool::LLVM_COV.run(&[
        "--workspace",
        "--locked",
        "--lcov",
        "--output-path",
        "target/lcov.info",
    ])
}

fn test(package: &str) -> Result<(), Box<dyn Error>> {
    let selection = if package.is_empty() {
        &["--workspace"][..]
    } else {
        &["-p", package][..]
    };
    let mut nextest_args = vec!["run", "--no-tests", "warn", "--locked"];
    nextest_args.extend_from_slice(selection);
    CargoTool::NEXTEST.run(&nextest_args)?;
    run(Command::new("cargo")
        .args(["test", "--locked", "--doc"])
        .args(selection))
}

fn validate_crate_name(name: &str) -> Result<(), Box<dyn Error>> {
    let mut bytes = name.bytes();
    if !bytes.next().is_some_and(|byte| byte.is_ascii_lowercase())
        || !bytes.all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
    {
        return Err("Expected a lowercase crate name".into());
    }
    Ok(())
}

fn publish_command(package: &str, dry_run: bool) -> Result<Command, Box<dyn Error>> {
    validate_crate_name(package)?;
    let mut command = Command::new("cargo");
    command.args(["publish", "--locked", "--registry", "crates-io"]);
    if dry_run {
        command.arg("--dry-run");
    }
    command.args(["--package", package]);
    Ok(command)
}

fn new_crate(name: &str) -> Result<(), Box<dyn Error>> {
    validate_crate_name(name)?;

    let directory = Path::new("crates").join(name);
    run(Command::new("cargo")
        .args(["new", "--lib", "--vcs", "none"])
        .arg(&directory))?;

    let manifest = directory.join("Cargo.toml");
    let contents = fs::read_to_string(&manifest)?;
    let contents = contents.replacen("[package]", "[package]\ndescription = \"\"", 1);
    write_scaffold_file(&manifest, contents.as_bytes())?;
    write_scaffold_file(
        &directory.join("README.md"),
        format!("# {name}\n").as_bytes(),
    )?;
    write_scaffold_file(
        &directory.join("src/lib.rs"),
        format!("//! {name}\n").as_bytes(),
    )?;
    write_scaffold_file(&directory.join("LICENSE"), &fs::read("LICENSE")?)?;

    run(Command::new("cargo").args(["check", "-p", name]))?;
    run(Command::new("tombi")
        .args(["format", "Cargo.toml"])
        .arg(manifest))
}

fn write_scaffold_file(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    // Publish the file only after writing it completely beside its destination.
    let mut temporary = path.as_os_str().to_os_string();
    temporary.push(".tmp");
    let mut file = fs::File::create_new(&temporary)?;
    file.write_all(contents)?;
    drop(file);
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::publish_command;

    #[test]
    fn publish_commands_target_one_crate_on_crates_io() {
        for dry_run in [false, true] {
            let command = publish_command("example-crate", dry_run).unwrap();
            let mut expected = vec!["publish", "--locked", "--registry", "crates-io"];
            if dry_run {
                expected.push("--dry-run");
            }
            expected.extend(["--package", "example-crate"]);
            assert_eq!(command.get_program(), "cargo");
            assert!(command.get_args().eq(expected));
        }
    }

    #[test]
    fn publish_rejects_package_patterns() {
        for package in ["", "*", "example-?", "example-[ab]"] {
            assert!(publish_command(package, false).is_err(), "{package:?}");
            assert!(publish_command(package, true).is_err(), "{package:?}");
        }
    }
}
