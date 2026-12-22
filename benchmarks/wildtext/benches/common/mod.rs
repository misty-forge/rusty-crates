//! Timing helpers shared by the benchmarks.

use std::time::Instant;

/// Returns the median time of one operation in nanoseconds, over nine timed batches
/// that each run `operations_per_batch` operations, after one warm-up batch.
pub(crate) fn median_ns(mut batch: impl FnMut(), operations_per_batch: u32) -> f64 {
    batch();
    let mut samples = [0.0; 9];
    for sample in &mut samples {
        let start = Instant::now();
        batch();
        *sample = start.elapsed().as_secs_f64() * 1e9 / f64::from(operations_per_batch);
    }
    samples.sort_by(f64::total_cmp);
    samples[samples.len() / 2]
}
