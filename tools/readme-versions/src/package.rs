//! The rules for the README of a workspace package.

use semver::Version;

use crate::marker::{self, Kind};

/// The release state of a package compared with the base revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// The version changed since the base revision, which had the given README.
    Releasing {
        /// The README at the base revision.
        source: String,
    },
    /// The version is the same as at the base revision but has no release tag, so a release may publish the README
    /// as it is.
    Pending,
    /// The version is already released, or the package is private.
    Released,
}

/// A workspace package with a README.
#[derive(Clone, Debug)]
pub struct Package {
    /// The Cargo package name.
    pub name: String,
    /// The version in the manifest.
    pub version: Version,
    /// The path of the README, used in messages.
    pub path: String,
    /// The content of the README.
    pub readme: String,
    /// The release state.
    pub status: Status,
}

/// Returns the README to write, or `None` if it is up to date.
pub fn update(package: &Package) -> Result<Option<String>, String> {
    let Status::Releasing { source } = &package.status else {
        return Ok(None);
    };
    let resolved = resolve(package, source)?;
    if package.readme == resolved {
        return Ok(None);
    }
    if package.readme != *source {
        return Err(format!(
            "{}: has changes other than resolved versions, which an update would discard. \
             Restore the README of the base revision first",
            package.path
        ));
    }
    Ok(Some(resolved))
}

/// Verifies the README against the version of the package.
pub fn check(package: &Package) -> Result<(), String> {
    let Package {
        name,
        version,
        path,
        readme,
        status,
    } = package;
    for span in marker::parse(readme).map_err(|error| format!("{path}: {error}"))? {
        let line = span.line;
        match span.kind {
            Kind::Current if span.version != *version => {
                return Err(format!(
                    "{path}: line {line}: the current version of {name} is {version}, not {}",
                    span.version
                ));
            }
            Kind::Next if *status == Status::Pending => {
                return Err(format!(
                    "{path}: line {line}: unresolved next version. If this text belongs to {name} {version}, \
                     replace the version and its markers with {version}. If it belongs to a later release, \
                     {version} has to be released first: wait for the tag {name}-v{version} or restore it, then \
                     fetch tags and check again"
                ));
            }
            _ => {}
        }
    }
    if let Status::Releasing { source } = status {
        if *readme != resolve(package, source)? {
            return Err(format!(
                "{path}: differs from the README of the base revision with its versions resolved to {version}. \
                 Restore that README and run `just readme-versions`. Make other changes in a separate pull request"
            ));
        }
    }
    Ok(())
}

fn resolve(package: &Package, source: &str) -> Result<String, String> {
    marker::resolve(source, &package.version).map_err(|error| format!("{}: {error}", package.path))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "Use <!-- version:current -->0.1.3<!-- /version -->.\n\
                          <ins>a <!-- version:next -->0.1.4<!-- /version --></ins>, before 0.1.2\n";

    fn package(version: &str, readme: &str, status: Status) -> Package {
        Package {
            name: "a".into(),
            version: Version::parse(version).unwrap(),
            path: "crates/a/README.md".into(),
            readme: readme.into(),
            status,
        }
    }

    fn releasing(version: &str, readme: &str, source: &str) -> Package {
        let source = source.into();
        package(version, readme, Status::Releasing { source })
    }

    /// Updates the source README for a release and checks the result.
    fn release(version: &str, source: &str) -> String {
        let resolved = update(&releasing(version, source, source))
            .unwrap()
            .unwrap();
        let released = releasing(version, &resolved, source);
        check(&released).unwrap();
        assert_eq!(update(&released), Ok(None));
        resolved
    }

    #[test]
    fn follows_the_version_proposed_for_the_release() {
        for version in ["0.1.4", "0.2.0"] {
            assert_eq!(
                release(version, SOURCE),
                format!(
                    "Use <!-- version:current -->{version}<!-- /version -->.\n\
                     <ins>a {version}</ins>, before 0.1.2\n"
                )
            );
        }
    }

    #[test]
    fn keeps_released_results_in_later_releases() {
        assert_eq!(
            release("0.2.1", &release("0.2.0", SOURCE)),
            "Use <!-- version:current -->0.2.1<!-- /version -->.\n\
             <ins>a 0.2.0</ins>, before 0.1.2\n"
        );
    }

    #[test]
    fn leaves_packages_without_a_release_untouched() {
        let package = package("0.1.3", SOURCE, Status::Released);
        assert_eq!(update(&package), Ok(None));
        assert_eq!(check(&package), Ok(()));
    }

    #[test]
    fn requires_resolved_versions_while_a_release_is_pending() {
        let next = "<!-- version:next -->0.1.5<!-- /version -->";
        let pending = package("0.1.4", next, Status::Pending);
        let error = check(&pending).unwrap_err();
        assert!(error.contains("wait for the tag a-v0.1.4"), "{error}");
        // The text may belong to a later version, so the contributor has to decide.
        assert_eq!(update(&pending), Ok(None));
        assert_eq!(check(&package("0.1.4", "0.1.4", Status::Pending)), Ok(()));
    }

    #[test]
    fn rejects_stale_and_missing_substitutions() {
        let resolved = release("0.2.0", SOURCE);
        for (readme, expected) in [
            (SOURCE.to_owned(), "the current version of a is 0.2.0"),
            (SOURCE.replace("-->0.1.3<", "-->0.2.0<"), "differs from"),
            // The marker is gone, so only the source shows that the value is stale.
            (
                resolved.replace("<ins>a 0.2.0", "<ins>a 0.1.4"),
                "differs from",
            ),
            (format!("{resolved}More text\n"), "differs from"),
        ] {
            let error = check(&releasing("0.2.0", &readme, SOURCE)).unwrap_err();
            assert!(error.contains(expected), "{error}");
        }
    }

    #[test]
    fn rejects_a_stale_current_version_without_a_release() {
        let error = check(&package("0.1.4", SOURCE, Status::Released)).unwrap_err();
        assert!(
            error.contains("line 1: the current version of a is 0.1.4, not 0.1.3"),
            "{error}"
        );
    }

    #[test]
    fn does_not_discard_other_changes() {
        let edited = format!("{SOURCE}More text\n");
        let error = update(&releasing("0.1.4", &edited, SOURCE)).unwrap_err();
        assert!(error.contains("would discard"), "{error}");
    }

    #[test]
    fn rejects_malformed_markers() {
        let broken = "<!-- version:next -->0.1.4";
        assert!(check(&package("0.1.3", broken, Status::Released)).is_err());
        assert!(update(&releasing("0.1.4", broken, broken)).is_err());
    }
}
