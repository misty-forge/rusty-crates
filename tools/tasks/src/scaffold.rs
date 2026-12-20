use std::{error::Error, fs, io::Write, path::Path};

pub(crate) fn write_files(name: &str, directory: &Path) -> Result<(), Box<dyn Error>> {
    let manifest = directory.join("Cargo.toml");
    let contents = fs::read_to_string(&manifest)?;
    let contents = contents.replacen(
        "[package]",
        "[package]\ndescription = \"\"\nrust-version = \"1.85\"",
        1,
    );
    write_scaffold_file(&manifest, contents.as_bytes())?;
    let readme = include_str!("../templates/crate-readme.md").replace("{{crate}}", name);
    write_scaffold_file(&directory.join("README.md"), readme.as_bytes())?;
    write_scaffold_file(
        &directory.join("src/lib.rs"),
        format!("//! {name}\n").as_bytes(),
    )?;
    write_scaffold_file(&directory.join("LICENSE"), &fs::read("LICENSE")?)?;

    Ok(())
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
