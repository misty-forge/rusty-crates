//! A directory that only one run uses.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process,
    time::{SystemTime, UNIX_EPOCH},
};

/// A new directory for temporary files, removed on drop.
///
/// It is in the `target` directory of the workspace, so `cargo clean` removes what a killed run leaves.
pub(super) struct ScratchDir(PathBuf);

impl ScratchDir {
    pub(super) fn new() -> io::Result<Self> {
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?;
        let target = env::current_dir()?.join("target");
        fs::create_dir_all(&target)?;
        let name = format!("just-uncovered-{}-{}", process::id(), time.as_nanos());
        let path = target.join(name);
        // Fails if the directory exists, so it is never shared.
        fs::create_dir(&path)?;
        Ok(Self(path))
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("could not remove {}: {error}", self.0.display());
        }
    }
}
