# wildtext benchmarks

Benchmarks for the [`wildtext`](../../crates/wildtext) crate. Each one prints
Markdown tables and checks the result of every match before measuring it.

## comparison

Compares `wildtext` with `glob`, `globset` and `wildmatch` on building a pattern
and on matching with it, separately for texts that match and texts that don't. The
best result in each scenario is in bold. The tables in the
[crate's README](../../crates/wildtext/README.md#benchmarks) come from this
benchmark, with crate versions and thousands separators added.

```sh
cargo bench --locked -p wildtext-bench --bench comparison
```

## edge_cases

Measures `wildtext` alone on the edge cases of matching the text after the last
star. It reports the time per byte of text as well as per match, so rows with the
same pattern and growing text show whether the time is linear.

```sh
cargo bench --locked -p wildtext-bench --bench edge_cases
```

## short_texts

Measures `wildtext` alone on simple patterns such as `_*` and `*id` against texts
of 4 to 16 bytes, such as field names. It reports instructions as well as time on
Apple silicon, and on Linux where the performance counters are available.

```sh
cargo bench --locked -p wildtext-bench --bench short_texts
```
