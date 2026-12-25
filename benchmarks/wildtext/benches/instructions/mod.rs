//! Counts the instructions that this process executes, where the platform allows it.

use std::io;

/// Returns the median number of instructions of one call, over nine batches of
/// `calls_per_batch` calls, after one warm-up batch.
///
/// Fails if the platform has no instruction counter or doesn't give access to it,
/// which is common in virtual machines.
pub(crate) fn median_call_instructions(
    mut f: impl FnMut(),
    calls_per_batch: u32,
) -> io::Result<f64> {
    let mut batch = || {
        for _ in 0..calls_per_batch {
            f();
        }
    };
    let mut counter = platform::Counter::new()?;
    batch();
    let mut samples = [0; 9];
    for sample in &mut samples {
        *sample = counter.count(&mut batch)?;
    }
    samples.sort_unstable();
    let median = samples[samples.len() / 2];
    if median == 0 {
        return Err(io::Error::other("the instruction counter doesn't advance"));
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "instruction counts of a batch are far below 2^52"
    )]
    let median = median as f64;
    Ok(median / f64::from(calls_per_batch))
}

#[cfg(target_os = "linux")]
mod platform {
    use std::io;

    use perf_event::{Builder, events::Hardware};

    /// Counts the user-space instructions of the current thread.
    pub(super) struct Counter(perf_event::Counter);

    impl Counter {
        pub(super) fn new() -> io::Result<Self> {
            Builder::new(Hardware::INSTRUCTIONS).build().map(Self)
        }

        pub(super) fn count(&mut self, f: impl FnOnce()) -> io::Result<u64> {
            self.0.reset()?;
            self.0.enable()?;
            f();
            self.0.disable()?;
            self.0.read()
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::{io, mem::MaybeUninit};

    /// Counts the instructions of the process, including those in the kernel.
    pub(super) struct Counter {
        pid: libc::pid_t,
    }

    impl Counter {
        pub(super) fn new() -> io::Result<Self> {
            let pid = libc::pid_t::try_from(std::process::id()).map_err(io::Error::other)?;
            Ok(Self { pid })
        }

        pub(super) fn count(&mut self, f: impl FnOnce()) -> io::Result<u64> {
            let start = self.read()?;
            f();
            Ok(self.read()? - start)
        }

        fn read(&self) -> io::Result<u64> {
            let mut usage = MaybeUninit::<libc::rusage_info_v4>::uninit();
            // SAFETY: the buffer has the layout that `RUSAGE_INFO_V4` selects.
            let status = unsafe {
                libc::proc_pid_rusage(self.pid, libc::RUSAGE_INFO_V4, usage.as_mut_ptr().cast())
            };
            if status != 0 {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: the call succeeded, so it has filled the whole buffer.
            Ok(unsafe { usage.assume_init() }.ri_instructions)
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod platform {
    use std::io;

    pub(super) struct Counter;

    impl Counter {
        pub(super) fn new() -> io::Result<Self> {
            Err(io::ErrorKind::Unsupported.into())
        }

        pub(super) fn count(&mut self, _: impl FnOnce()) -> io::Result<u64> {
            Err(io::ErrorKind::Unsupported.into())
        }
    }
}
