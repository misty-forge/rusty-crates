//! Measuring helpers shared by the benchmarks.

use std::{
    convert::Infallible,
    time::{Duration, Instant},
};

/// Returns the median of nine samples, taken after one that only warms up.
pub(crate) fn median_sample<E>(mut sample: impl FnMut() -> Result<f64, E>) -> Result<f64, E> {
    sample()?;
    let mut samples = [0.0; 9];
    for slot in &mut samples {
        *slot = sample()?;
    }
    samples.sort_by(f64::total_cmp);
    Ok(samples[samples.len() / 2])
}

/// Returns the median time of one operation in nanoseconds, over nine timed batches
/// that each run `operations_per_batch` operations, after one warm-up batch.
pub(crate) fn median_ns(mut batch: impl FnMut(), operations_per_batch: u32) -> f64 {
    let Ok(median) = median_sample(|| {
        let start = Instant::now();
        batch();
        Ok::<_, Infallible>(start.elapsed().as_secs_f64() * 1e9 / f64::from(operations_per_batch))
    });
    median
}

/// Returns the median time of one call in nanoseconds, in batches of about a millisecond.
pub(crate) fn median_call_ns(mut f: impl FnMut()) -> f64 {
    let start = Instant::now();
    f();
    let once = start.elapsed().max(Duration::from_nanos(1));
    let per_batch = u32::try_from(Duration::from_millis(1).as_nanos() / once.as_nanos())
        .unwrap_or(u32::MAX)
        .max(1);
    median_ns(
        || {
            for _ in 0..per_batch {
                f();
            }
        },
        per_batch,
    )
}
