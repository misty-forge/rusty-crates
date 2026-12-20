use std::{error::Error, fs, io::Write, path::Path, process::Command};

use crate::{cargo::validate_crate_name, process::run as run_command};

pub(crate) fn run(name: &str) -> Result<(), Box<dyn Error>> {
    validate_crate_name(name)?;

    let directory = Path::new("crates").join(name);
    run_command(
        Command::new("cargo")
            .args(["new", "--lib", "--vcs", "none"])
            .arg(&directory),
    )?;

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

    run_command(Command::new("cargo").args(["check", "-p", name]))?;
    run_command(
        Command::new("tombi")
            .args(["format", "Cargo.toml"])
            .arg(manifest),
    )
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
