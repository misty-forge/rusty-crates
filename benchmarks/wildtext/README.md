# wildtext benchmarks

Benchmarks for the [`wildtext`](../../crates/wildtext) crate. Each one prints
Markdown tables and checks the result of every match before measuring it.

Each time is the median of 51 batches of at least about a millisecond. The batches
of all cases take turns, so that a slow moment of the machine doesn't affect all
samples of one case. The number after `±` is half of the distance between the
quartiles, relative to the median. It doesn't cover differences between separate
runs, which can be larger.

## comparison

Compares `wildtext` with `glob`, `globset` and `wildmatch` on building a pattern
and on matching with it, separately for texts that match and texts that don't. The
best result in each scenario is in bold and underlined, together with those that
are within the noise of it. The table in the
[crate's README](../../crates/wildtext/README.md#benchmarks) comes from this
benchmark, with thousands separators added and the spread removed. Copy the header
as printed. It labels the results with the next version of `wildtext`, which the
[release PR resolves](../../CONTRIBUTING.md#versions-in-crate-readmes).

```sh
just bench wildtext comparison
```

## edge_cases

Measures `wildtext` alone on the edge cases of matching the text after the last
star. It reports the time per byte of text as well as per match, so rows with the
same pattern and growing text show whether the time is linear.

```sh
just bench wildtext edge_cases
```

## short_texts

Measures `wildtext` alone on simple patterns such as `_*` and `*id` against texts
of 4 to 16 bytes, such as field names. It reports instructions as well as time on
Apple silicon, and on Linux where the performance counters are available.

```sh
just bench wildtext short_texts
```
