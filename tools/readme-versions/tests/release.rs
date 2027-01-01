//! Runs the tool in a Git repository with several crates.

#![expect(
    clippy::unwrap_used,
    reason = "failures in the test helpers should fail the test"
)]

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{self, Command, Output},
};

const PENDING: &str = "Since <!-- version:current -->0.1.3<!-- /version -->\n\
                       <ins><!-- version:next -->0.1.4<!-- /version --></ins>\n";

/// A temporary repository with a workspace, removed on drop.
struct Repository(PathBuf);

impl Repository {
    /// Creates a workspace with the crates `a` and `b` at 0.1.3 and pending results in both.
    fn new(name: &str) -> Self {
        // Concurrent runs share the temporary directory.
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let repository = Self(root);
        repository.write(
            "Cargo.toml",
            "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n",
        );
        for name in ["a", "b"] {
            repository.write(&format!("crates/{name}/src/lib.rs"), "");
            repository.write(&format!("crates/{name}/README.md"), PENDING);
            repository.set_version(name, "0.1.3");
        }
        repository.git(&["init", "--quiet", "--initial-branch=main"]);
        repository.commit();
        repository.git(&["tag", "a-v0.1.3"]);
        repository.git(&["tag", "b-v0.1.3"]);
        repository
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn readme(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(format!("crates/{name}/README.md"))).unwrap()
    }

    fn set_version(&self, name: &str, version: &str) {
        self.write(
            &format!("crates/{name}/Cargo.toml"),
            &format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\nedition = \"2024\"\n"),
        );
    }

    /// Starts a command in the repository, independent of the caller's Git environment and configuration.
    ///
    /// Git exports variables such as `GIT_DIR` to hooks and to `git rebase --exec`, and they would redirect the
    /// command to the caller's repository.
    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        for (name, _) in env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                command.env_remove(name);
            }
        }
        command
            .current_dir(&self.0)
            // Without a repository here, Git must not find the one that contains the test directory.
            .env("GIT_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
            // Git takes a missing file as an empty configuration.
            .env("GIT_CONFIG_GLOBAL", self.0.join("no-config"))
            .env("GIT_CONFIG_NOSYSTEM", "1");
        command
    }

    fn git(&self, args: &[&str]) {
        let status = self
            .command("git")
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    fn commit(&self) {
        self.git(&["add", "."]);
        self.git(&["commit", "--quiet", "--message=change"]);
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(env!("CARGO_BIN_EXE_workspace-readme-versions"))
            .args(args)
            .output()
            .unwrap()
    }

    fn succeed(&self, args: &[&str]) -> String {
        let output = self.run(args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{args:?}: {stderr}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn fail(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(!output.status.success(), "{args:?}");
        String::from_utf8(output.stderr).unwrap()
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn resolves_only_the_released_crate() {
    let repository = Repository::new("released-crate");
    repository.succeed(&["check", "main"]);

    repository.git(&["switch", "--quiet", "--create=release"]);
    repository.set_version("a", "0.2.0");
    let error = repository.fail(&["check", "main"]);
    assert!(error.contains("crates/a/README.md"), "{error}");
    assert!(!error.contains("crates/b/README.md"), "{error}");

    assert_eq!(
        repository.succeed(&["update", "main"]),
        "crates/a/README.md\n"
    );
    assert_eq!(
        repository.readme("a"),
        "Since <!-- version:current -->0.2.0<!-- /version -->\n<ins>0.2.0</ins>\n"
    );
    assert_eq!(repository.readme("b"), PENDING);
    assert_eq!(repository.succeed(&["update", "main"]), "");
    repository.commit();
    repository.succeed(&["check", "main"]);

    let stale = repository.readme("a").replace("<ins>0.2.0", "<ins>0.1.4");
    repository.write("crates/a/README.md", &stale);
    let error = repository.fail(&["check", "main"]);
    assert!(error.contains("differs from"), "{error}");
}

#[test]
fn compares_with_the_merge_base() {
    let repository = Repository::new("merge-base");
    repository.git(&["switch", "--quiet", "--create=release"]);
    repository.set_version("a", "0.1.4");
    repository.succeed(&["update", "main"]);
    repository.commit();
    repository.git(&["switch", "--quiet", "main"]);
    repository.write("crates/a/README.md", "Rewritten\n");
    repository.commit();
    repository.git(&["switch", "--quiet", "release"]);
    repository.succeed(&["check", "main"]);
}

#[test]
fn rejects_next_versions_while_a_release_is_pending() {
    let repository = Repository::new("pending");
    repository.set_version("a", "0.2.0");
    repository.write("crates/a/README.md", &PENDING.replace("0.1.3", "0.2.0"));
    repository.commit();
    let error = repository.fail(&["check", "HEAD"]);
    assert!(error.contains("wait for the tag"), "{error}");
    repository.git(&["tag", "a-v0.2.0"]);
    repository.succeed(&["check", "HEAD"]);
}

#[test]
fn rejects_next_versions_of_a_crate_without_tags() {
    let repository = Repository::new("untagged");
    repository.git(&["tag", "--delete", "b-v0.1.3"]);
    let error = repository.fail(&["check", "HEAD"]);
    assert!(error.contains("crates/b/README.md"), "{error}");
    assert!(!error.contains("crates/a/README.md"), "{error}");
}

#[test]
fn replaces_the_readme_without_writing_into_it() {
    let repository = Repository::new("replace");
    let original = repository.0.join("original");
    fs::hard_link(repository.0.join("crates/a/README.md"), &original).unwrap();
    repository.set_version("a", "0.1.4");
    repository.succeed(&["update", "HEAD"]);
    assert_ne!(repository.readme("a"), PENDING);
    // An interrupted write into the file itself would leave it truncated.
    assert_eq!(fs::read_to_string(original).unwrap(), PENDING);
}

#[test]
fn accepts_a_reverted_release() {
    let repository = Repository::new("revert");
    repository.set_version("a", "0.1.4");
    repository.succeed(&["update", "HEAD"]);
    repository.commit();
    repository.git(&["revert", "--no-edit", "HEAD"]);
    assert_eq!(repository.readme("a"), PENDING);
    repository.succeed(&["check", "HEAD^"]);
}

#[test]
fn checks_a_package_before_manual_publication() {
    let repository = Repository::new("manual");
    let error = repository.fail(&["check-package", "b"]);
    assert!(error.contains("unresolved next version"), "{error}");
    // The tag exists, so the message must not say otherwise.
    assert!(!error.contains("has no release tag"), "{error}");
    repository.write(
        "crates/b/README.md",
        "<!-- version:current -->0.1.3<!-- /version -->",
    );
    repository.succeed(&["check-package", "b"]);
    repository.fail(&["check-package", "missing"]);
}

#[test]
fn accepts_a_package_without_a_readme() {
    let repository = Repository::new("no-readme");
    fs::remove_file(repository.0.join("crates/b/README.md")).unwrap();
    repository.succeed(&["check-package", "b"]);
}

#[test]
fn leaves_the_repository_of_the_caller_alone() {
    let caller = Repository::new("caller");
    let state = || {
        ["HEAD", "config", "index", "logs/HEAD", "refs/heads/main"]
            .map(|file| fs::read(caller.0.join(".git").join(file)).unwrap())
    };
    let before = state();
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", "accepts_a_reverted_release"])
        .env("GIT_DIR", caller.0.join(".git"))
        .env("GIT_INDEX_FILE", caller.0.join(".git/index"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    assert!(state() == before, "the caller's repository changed");
}
