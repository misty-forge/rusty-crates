# Contributing to Rusty Crates

Use rustup, [just](https://just.systems/) and [Tombi](https://tombi-toml.github.io/tombi/).
Run `just setup` to install the additional Cargo tools. Run `just` to list recipes.
The virtual workspace tracks stable Rust and supports Rust 1.85 or newer.

## Develop a library

1. Run `just new my-crate` from the repository root. Cargo registers the new member automatically. It inherits `publish = false` through `publish.workspace = true`.
2. Fill in the description, README, crate docs, examples and tests. Keep the directory and package names identical. Share dependencies through `[workspace.dependencies]`. For dependencies on sibling libraries, specify both a local path and a compatible registry version.
3. Run `just fmt`, `just test my-crate` and `just ci`. Use `just coverage` for an LCOV report. Commit the workspace lockfile and any catalog updates.
4. Open a PR with a Conventional Commit title such as `fix(my-crate): handle empty input`. Use `feat` for new functionality and `!` for breaking changes. Squash merge using the PR title.

CI checks formatting, the README catalog, Clippy, tests, doctests, individual features, documentation, coverage generation, dependency policy and the minimum Rust version. Weekly runs also check beta, nightly and minimum direct dependency versions.

## Enable releases

Maintainers should enable GitHub Actions PR creation, enable squash merging with PR titles, require passing checks on main and install Renovate for this repository. If GitHub requires approval to run CI for a bot PR, approve the run before merging.

### First publication of each library

1. Choose an available crates.io name and review the package contents with `cargo package -p my-crate --list`. Remove `publish.workspace = true` when ready, run `just catalog`, and run `cargo publish -p my-crate --dry-run`. Release sibling dependencies first.
2. Merge the reviewed changes. From a clean checkout of that main revision, run `cargo publish -p my-crate` with your crates.io credentials. Ensure the intended maintainers have ownership.
3. In the crate's settings, add a [trusted publisher](https://release-plz.dev/docs/github/quickstart) for `misty-forge/rusty-crates` and workflow `release.yml`. Repeat for each new library. Avoid merging a release PR until all public members are registered.

### Subsequent releases

On pushes to main, release-plz checks for a merged release PR and prepares version and changelog updates for changed public crates. Review the suggested independent versions, API compatibility checks, dependency changes and changelogs. Merge the release PR when ready to publish. The publishing job uses GitHub OIDC and creates tags such as `my-crate-v1.2.3` and GitHub releases. docs.rs builds documentation from crates.io.

Keep private packages marked `publish = false`. The release workflow skips both release jobs while all members are private. Only the publishing job receives OIDC permissions.

If scaffolding is interrupted after registration, inspect the private manifest, add the description and missing README and license, then run `cargo check -p my-crate` and `just fmt`. Cargo refuses to overwrite an existing directory.

### Recover a partial release

If crates.io already shows the expected version, check the packaged `.cargo_vcs_info.json` against the release commit. For each affected package, set `sha` to that verified full commit ID and `tag` to the expected package tag. From a clean, up-to-date main checkout with tags fetched, run only the missing steps.

1. Check `git ls-remote --tags origin "refs/tags/$tag"`. If absent, run `git tag "$tag" "$sha"` and `git push origin "refs/tags/$tag"`. Stop on any error or if an existing tag resolves to a different commit.
2. Verify `git rev-parse "$tag^{commit}"` matches the verified SHA. Check `gh release view "$tag"`. Only if GitHub confirms the release is missing, run `gh release create "$tag" --verify-tag --generate-notes`.
3. Confirm the tag and release on GitHub. Avoid republishing an existing registry version.

If catalog generation is interrupted, verify no refresh is running, remove the leftover `README.md.tmp` and rerun `just catalog`.

Save README edits before running `just catalog` and avoid editing the file until the command finishes. The tool checks for changes before replacing the file, but a simultaneous save after that check can be lost.
