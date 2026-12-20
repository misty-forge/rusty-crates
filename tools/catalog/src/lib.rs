//! Workspace README generation.
use serde_json::Value;

/// Whether Cargo metadata allows the package to be published to a registry.
pub fn is_publishable(package: &Value) -> bool {
    package["publish"] != serde_json::json!([])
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
            let badge_name = name.replace('-', "--").replace('_', "__");
            let description = description.trim();
            let mut row = format!(
                "| [![{name}](https://img.shields.io/badge/{badge_name}-blue)](crates/{name})"
            );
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
                " | [![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2F{name}.json)](https://coveralls.io/github/misty-forge/rusty-crates) \
                 [![crates.io](https://img.shields.io/crates/v/{name}.svg)](https://crates.io/crates/{name}) \
                 [![docs.rs](https://img.shields.io/badge/docs.rs-documentation-5865a8)](https://docs.rs/{name}) |\n"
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
    fn escapes_package_names_in_static_badge_text() {
        let list = catalog(&[json!({"name":"some-crate_name", "publish":null})]);
        assert!(list.contains(
            "| [![some-crate_name](https://img.shields.io/badge/some--crate__name-blue)](crates/some-crate_name)"
        ));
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
                "| [![a](https://img.shields.io/badge/a-blue)](crates/a)<br>One line with wraps | ",
                "[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2Fa.json)](https://coveralls.io/github/misty-forge/rusty-crates) ",
                "[![crates.io](https://img.shields.io/crates/v/a.svg)](https://crates.io/crates/a) ",
                "[![docs.rs](https://img.shields.io/badge/docs.rs-documentation-5865a8)](https://docs.rs/a) |"
            )
        );
        assert!(rows[1].contains(r"(crates/b)<br># Fast \| parsing \| and \\\| | "));
        assert!(rows[2].contains("(crates/c) | "));
        assert!(rows[3].contains("(crates/z) | "));
    }
}
