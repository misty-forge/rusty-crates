//! Resolves and verifies the version markers in crate READMEs.
//!
//! - `<!-- version:current -->0.1.3<!-- /version -->` follows every release of the crate.
//! - `<!-- version:next -->0.1.4<!-- /version -->` is fixed at the version of the next release, which drops the
//!   markers.

mod marker;
mod package;

pub use package::{Package, Status, check, update};
