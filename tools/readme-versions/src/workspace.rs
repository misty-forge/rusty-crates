//! Reads the packages of the workspace and their state at a base revision.

use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use semver::Version;
use serde_json::Value;
use workspace_catalog::is_publishable;
use workspace_readme_versions::{Package, Status};

pub(crate) struct Workspace {
    root: PathBuf,
    metadata: Value,
}

impl Workspace {
    pub(crate) fn load() -> Result<Self, Box<dyn Error>> {
        let metadata =
            output(Command::new("cargo").args(["metadata", "--format-version=1", "--no-deps"]))?;
        let metadata: Value = serde_json::from_str(&metadata)?;
        let root = string(&metadata, "workspace_root")?.into();
        Ok(Self { root, metadata })
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// Returns the package with the name, or `None` if it has no README.
    pub(crate) fn package(&self, name: &str) -> Result<Option<Package>, Box<dyn Error>> {
        let metadata = self
            .packages()?
            .iter()
            .find(|package| package["name"] == name)
            .ok_or_else(|| format!("package {name:?} not found"))?;
        self.read(metadata)
    }

    /// Returns the packages with a README and their status since the merge base with a revision.
    pub(crate) fn compare(&self, base: &str) -> Result<Vec<Package>, Box<dyn Error>> {
        let base = self.git(&["merge-base", "--end-of-options", base, "HEAD"])?;
        let base = base.trim();
        let mut packages = Vec::new();
        for metadata in self.packages()? {
            let Some(mut package) = self.read(metadata)? else {
                continue;
            };
            if is_publishable(metadata) {
                let manifest = self.relative(string(metadata, "manifest_path")?)?;
                package.status = self.status(&package, &manifest, base)?;
            }
            packages.push(package);
        }
        Ok(packages)
    }

    fn status(
        &self,
        package: &Package,
        manifest: &str,
        base: &str,
    ) -> Result<Status, Box<dyn Error>> {
        let tag = format!("{}-v{}", package.name, package.version);
        if !self.git(&["tag", "--list", &tag])?.is_empty() {
            return Ok(Status::Released);
        }
        if let Some(manifest) = self.file_at(base, manifest)? {
            if manifest_version(&manifest)? != package.version {
                let source = self
                    .file_at(base, &package.path)?
                    .ok_or_else(|| format!("{}: missing at the base revision", package.path))?;
                return Ok(Status::Releasing { source });
            }
        }
        Ok(Status::Pending)
    }

    fn packages(&self) -> Result<&Vec<Value>, Box<dyn Error>> {
        Ok(self.metadata["packages"]
            .as_array()
            .ok_or("missing Cargo packages")?)
    }

    fn read(&self, metadata: &Value) -> Result<Option<Package>, Box<dyn Error>> {
        let Some(readme) = metadata["readme"].as_str() else {
            return Ok(None);
        };
        let path = Path::new(string(metadata, "manifest_path")?).with_file_name(readme);
        let readme = fs::read_to_string(&path)
            .map_err(|error| format!("could not read {}: {error}", path.display()))?;
        Ok(Some(Package {
            name: string(metadata, "name")?.into(),
            version: Version::parse(string(metadata, "version")?)?,
            path: self.relative(&path)?,
            readme,
            status: Status::Released,
        }))
    }

    /// Returns a path relative to the workspace root with the separators that Git uses.
    fn relative(&self, path: impl AsRef<Path>) -> Result<String, Box<dyn Error>> {
        let path = path.as_ref().strip_prefix(&self.root)?;
        Ok(path.to_string_lossy().replace('\\', "/"))
    }

    /// Returns the content of a file at a commit, or `None` if the commit doesn't have it.
    fn file_at(&self, commit: &str, path: &str) -> Result<Option<String>, Box<dyn Error>> {
        if self
            .git(&["ls-tree", "--name-only", commit, "--", path])?
            .is_empty()
        {
            return Ok(None);
        }
        self.git(&["show", &format!("{commit}:{path}")]).map(Some)
    }

    fn git(&self, args: &[&str]) -> Result<String, Box<dyn Error>> {
        output(Command::new("git").current_dir(&self.root).args(args))
    }
}

fn manifest_version(manifest: &str) -> Result<Version, Box<dyn Error>> {
    let manifest: toml::Table = manifest.parse()?;
    let version = manifest["package"]["version"]
        .as_str()
        .ok_or("expected a literal package version at the base revision")?;
    Ok(Version::parse(version)?)
}

fn string<'a>(metadata: &'a Value, key: &str) -> Result<&'a str, Box<dyn Error>> {
    Ok(metadata[key]
        .as_str()
        .ok_or_else(|| format!("missing {key} in Cargo metadata"))?)
}

fn output(command: &mut Command) -> Result<String, Box<dyn Error>> {
    let output = command
        .output()
        .map_err(|error| format!("could not run {command:?}: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{command:?} failed with {}: {stderr}", output.status).into());
    }
    Ok(String::from_utf8(output.stdout)?)
}
