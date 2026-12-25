//! Measuring and reporting helpers shared by the benchmarks.

use std::time::{Duration, Instant};

/// The number of timed batches of each benchmark, which puts the quartiles
/// and the median exactly on samples.
const SAMPLES: usize = 51;

/// The least time that a batch should take when its size is chosen.
const MIN_BATCH_TIME: Duration = Duration::from_millis(1);

/// A function to measure together with others, see [`measure_interleaved`].
pub(crate) struct Benchmark<'a> {
    /// Calls the function the given number of times.
    batch: Box<dyn FnMut(u32) + 'a>,
    operations_per_call: f64,
}

impl<'a> Benchmark<'a> {
    pub(crate) fn new(operations_per_call: f64, mut f: impl FnMut() + 'a) -> Self {
        Self {
            batch: Box::new(move |calls| {
                for _ in 0..calls {
                    f();
                }
            }),
            operations_per_call,
        }
    }

    fn time_batch(&mut self, calls: u32) -> Duration {
        let start = Instant::now();
        (self.batch)(calls);
        start.elapsed()
    }

    /// Returns how many calls make a batch long enough. Finding it also warms up.
    fn calls_per_batch(&mut self) -> u32 {
        let mut calls = 1;
        while !self.is_long_enough(calls) && calls <= u32::MAX / 2 {
            calls *= 2;
        }
        calls
    }

    /// Checks the time of a batch more than once, as a stall can make a short one look long.
    fn is_long_enough(&mut self, calls: u32) -> bool {
        (0..3).all(|_| self.time_batch(calls) >= MIN_BATCH_TIME)
    }

    /// Returns the time of one operation in nanoseconds.
    fn sample_ns(&mut self, calls: u32) -> f64 {
        self.time_batch(calls).as_secs_f64() * 1e9 / (f64::from(calls) * self.operations_per_call)
    }
}

/// The time of one operation in nanoseconds: the median and the quartiles of the samples.
#[derive(Clone, Copy)]
pub(crate) struct Timing {
    pub(crate) lower: f64,
    pub(crate) median: f64,
    pub(crate) upper: f64,
}

impl Timing {
    fn from_samples(mut samples: Vec<f64>) -> Self {
        samples.sort_by(f64::total_cmp);
        let last = samples.len() - 1;
        Self {
            lower: samples[last / 4],
            median: samples[last / 2],
            upper: samples[last - last / 4],
        }
    }

    /// Formats half of the distance between the quartiles, relative to the median.
    /// It is in a small font, for which GitHub's Markdown has only `<sub>`.
    pub(crate) fn spread(&self) -> String {
        let relative = (self.upper - self.lower) / 2.0 / self.median;
        format!("<sub>±{:.1}%</sub>", relative * 100.0)
    }
}

/// Measures the benchmarks in rounds that take one sample of each, and returns their
/// timings in the same order.
///
/// The samples of a benchmark are thus spread over the whole run, so a slow moment of the
/// machine affects a few samples of many benchmarks instead of all samples of one.
pub(crate) fn measure_interleaved(mut benchmarks: Vec<Benchmark<'_>>) -> Vec<Timing> {
    let calls: Vec<_> = benchmarks
        .iter_mut()
        .map(Benchmark::calls_per_batch)
        .collect();
    let mut samples = vec![Vec::with_capacity(SAMPLES); benchmarks.len()];
    for _ in 0..SAMPLES {
        for ((benchmark, &calls), samples) in benchmarks.iter_mut().zip(&calls).zip(&mut samples) {
            samples.push(benchmark.sample_ns(calls));
        }
    }
    samples.into_iter().map(Timing::from_samples).collect()
}

/// Ends the Markdown report of a benchmark with a blank line, so that its last table
/// doesn't merge with the first one of the next benchmark in the same `cargo bench` run.
pub(crate) fn end_report() {
    println!();
}
