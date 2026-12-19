# clap-settings-derive

`SettingsBindings` derives two methods on a clap argument struct.
`apply_defaults(command, &settings)` sets argument defaults before parsing.
`patch_bound_settings(&self, &mut settings)` copies parsed values back to
settings for fields marked `#[settings(bind = field)]`.

Enable clap's `derive` and `string` features. Each annotated field needs an
explicit `#[arg(id = ...)]`. Use `#[settings(default = expression)]` or
`#[settings(optional = expression)]` for defaults that only read from
settings. Both expressions have `settings` in scope.

See the crate documentation for a runnable example.

Originally developed in [Termframe](https://github.com/pamburus/termframe/tree/0fa8d467e72edc00ede91806994c90581c985725/tools/settings-bindings).
