//! Replaces files in a temporary directory.

use std::{fs, path::Path, process};

use workspace_catalog::replace_file;

#[test]
fn replaces_only_the_expected_content() {
    // Concurrent runs share the temporary directory.
    let directory =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("replace-file-{}", process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("README.md");

    fs::write(&path, "old").unwrap();
    replace_file(&path, "old", "new").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "new");

    fs::write(&path, "edited").unwrap();
    let error = replace_file(&path, "new", "newer").unwrap_err();
    assert!(error.to_string().contains("changed during the update"));
    assert_eq!(fs::read_to_string(&path).unwrap(), "edited");

    // No staged copy is left behind.
    assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);

    fs::write(directory.join("README.md.tmp"), "left by a killed run").unwrap();
    let error = replace_file(&path, "edited", "newer").unwrap_err();
    assert!(error.to_string().contains("README.md.tmp"), "{error}");
    fs::remove_dir_all(&directory).unwrap();
}
