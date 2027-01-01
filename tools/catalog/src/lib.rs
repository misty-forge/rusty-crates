//! Workspace README generation.
use serde_json::Value;
use std::{
    error::Error,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

/// Whether Cargo metadata allows the package to be published to a registry.
pub fn is_publishable(package: &Value) -> bool {
    package["publish"] != serde_json::json!([])
}

/// Replace a file through a staged copy next to it, so that a failure leaves the original.
/// Fails if the file no longer has the content that the update is based on.
pub fn replace_file(path: &Path, current: &str, updated: &str) -> Result<(), Box<dyn Error>> {
    let mut staged_path = path.as_os_str().to_owned();
    staged_path.push(".tmp");
    let staged_path = PathBuf::from(staged_path);
    let mut staged = fs::File::create_new(&staged_path)
        .map_err(|error| format!("could not create {}: {error}", staged_path.display()))?;
    let result = (|| -> Result<(), Box<dyn Error>> {
        staged.write_all(updated.as_bytes())?;
        staged.sync_all()?;
        drop(staged);
        if fs::read_to_string(path)? != current {
            let path = path.display();
            return Err(format!("{path} changed during the update. Run the command again").into());
        }
        fs::rename(&staged_path, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&staged_path);
    }
    result
}

/// Render the public packages from Cargo metadata.
pub fn catalog(packages: &[Value]) -> String {
    let mut rows: Vec<_> = packages.iter()
        .filter(|p| is_publishable(p))
        .map(|p| {
            let name = p["name"].as_str().expect("Cargo package name");
            let description = p["description"].as_str().unwrap_or_default()
                .replace("\r\n", " ")
                .replace(['\r', '\n'], " ");
            let description = description.trim();
            let link_text = name.replace('_', "\\_");
            let mut row = format!("| [{link_text}](crates/{name})");
            if !description.is_empty() {
                row.push_str("<br>");
                let mut escaped = false;
                for character in description.chars() {
                    if character == '|' && !escaped {
                        row.push('\\');
                    }
                    row.push(character);
                    escaped = character == '\\' && !escaped;
                }
            }
            row.push_str(&format!(
                " | [![crates.io](https://img.shields.io/crates/v/{name}.svg)](https://crates.io/crates/{name}) \
                 [![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2F{name}.json)](https://coveralls.io/github/misty-forge/rusty-crates) \
                 [![docs.rs](https://img.shields.io/badge/docs.rs-5865a8)](https://docs.rs/{name}) |\n"
            ));
            row
        })
        .collect();
    rows.sort();
    if rows.is_empty() {
        return "No public crates yet.\n".into();
    }
    format!(
        "\n<!-- markdownlint-disable MD033 -->\n\n| Crate | Links |\n| :--- | ---: |\n{}\n<!-- markdownlint-enable MD033 -->\n",
        rows.concat()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn omits_private_packages() {
        assert_eq!(
            catalog(&[json!({"name":"tool", "publish":[]})]),
            "No public crates yet.\n"
        );
    }

    #[test]
    fn links_package_names_as_text() {
        let list = catalog(&[json!({"name":"some-_crate_-name", "publish":null})]);
        assert!(list.contains(r"| [some-\_crate\_-name](crates/some-_crate_-name) | "));
    }

    #[test]
    fn lists_public_packages_alphabetically() {
        let list = catalog(&[
            json!({"name":"z", "publish":["crates-io"]}),
            json!({"name":"a", "publish":null,"description":"One\nline\rwith\r\nwraps"}),
            json!({"name":"b", "publish":null,"description":"# Fast | parsing \\| and \\\\|"}),
            json!({"name":"c", "publish":null,"description":" \n "}),
        ]);
        let mut lines = list.lines();
        assert_eq!(lines.next(), Some(""));
        assert_eq!(lines.next(), Some("<!-- markdownlint-disable MD033 -->"));
        assert_eq!(lines.next(), Some(""));
        assert_eq!(lines.next(), Some("| Crate | Links |"));
        assert_eq!(lines.next(), Some("| :--- | ---: |"));
        let rows: Vec<_> = lines.by_ref().take(4).collect();
        assert_eq!(rows.len(), 4);
        assert_eq!(lines.next(), Some(""));
        assert_eq!(lines.next(), Some("<!-- markdownlint-enable MD033 -->"));
        assert_eq!(lines.next(), None);
        assert_eq!(
            rows[0],
            concat!(
                "| [a](crates/a)<br>One line with wraps | ",
                "[![crates.io](https://img.shields.io/crates/v/a.svg)](https://crates.io/crates/a) ",
                "[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2Fa.json)](https://coveralls.io/github/misty-forge/rusty-crates) ",
                "[![docs.rs](https://img.shields.io/badge/docs.rs-5865a8)](https://docs.rs/a) |"
            )
        );
        assert!(rows[1].contains(r"(crates/b)<br># Fast \| parsing \| and \\\| | "));
        assert!(rows[2].contains("(crates/c) | "));
        assert_eq!(
            rows[3],
            concat!(
                "| [z](crates/z) | ",
                "[![crates.io](https://img.shields.io/crates/v/z.svg)](https://crates.io/crates/z) ",
                "[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2Fz.json)](https://coveralls.io/github/misty-forge/rusty-crates) ",
                "[![docs.rs](https://img.shields.io/badge/docs.rs-5865a8)](https://docs.rs/z) |"
            )
        );
    }
}
