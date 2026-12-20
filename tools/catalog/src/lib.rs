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
            let description = p["description"].as_str().unwrap_or_default().replace('\n', " ");
            let mut row = format!("- [`{name}`](crates/{name}) · [docs](https://docs.rs/{name}) · [crates.io](https://crates.io/crates/{name})");
            let description = description.trim();
            if !description.is_empty() {
                // Keep leading Markdown block syntax in the description inline.
                row.push_str("\\\n  &#8203;");
                row.push_str(description);
            }
            row.push('\n');
            row
        })
        .collect();
    rows.sort();
    if rows.is_empty() {
        return "No public crates yet.\n".into();
    }
    rows.concat()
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
    fn lists_public_packages_alphabetically() {
        let list = catalog(&[
            json!({"name":"z", "publish":["crates-io"]}),
            json!({"name":"a", "publish":null,"description":"One\nline"}),
            json!({"name":"b", "publish":null,"description":"# Fast parsing"}),
            json!({"name":"c", "publish":null,"description":" \n "}),
        ]);
        assert!(list.starts_with("- [`a`](crates/a)"));
        assert!(
            list.contains("https://crates.io/crates/a)\\\n  &#8203;One line\n- [`b`](crates/b)")
        );
        assert!(
            list.contains(
                "https://crates.io/crates/b)\\\n  &#8203;# Fast parsing\n- [`c`](crates/c)"
            )
        );
        assert!(list.contains("https://crates.io/crates/c)\n- [`z`](crates/z)"));
        assert!(list.ends_with("https://crates.io/crates/z)\n"));
    }
}
