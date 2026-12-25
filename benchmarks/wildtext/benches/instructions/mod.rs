//! Counts the instructions that this process executes, where the platform allows it.

use std::io;

/// Returns the median of nine samples, taken after one that only warms up.
fn median_sample(mut sample: impl FnMut() -> io::Result<f64>) -> io::Result<f64> {
    sample()?;
    let mut samples = [0.0; 9];
    for slot in &mut samples {
        *slot = sample()?;
    }
    samples.sort_by(f64::total_cmp);
    Ok(samples[samples.len() / 2])
}

/// Returns the median number of instructions of one call.
///
/// The call should take about a millisecond, so that the cost of reading the counter
/// disappears. Fails if the platform has no instruction counter or doesn't give access
/// to it, which is common in virtual machines.
pub(crate) fn median_call_instructions(mut f: impl FnMut()) -> io::Result<f64> {
    median_sample(|| match platform::count(&mut f)? {
        0 => Err(io::Error::other("the instruction counter doesn't advance")),
        #[expect(
            clippy::cast_precision_loss,
            reason = "instruction counts of a call are far below 2^52"
        )]
        count => Ok(count as f64),
    })
}

#[cfg(target_os = "linux")]
mod platform {
    use std::io;

    use perf_event::{Builder, events::Hardware};

    /// Counts the user-space instructions of the current thread.
    ///
    /// Fails if the counter didn't run all the time, because it shared the hardware with
    /// other counters or the thread moved to another type of core. Scaling a partial count
    /// is too inexact to show differences of a few percent.
    pub(super) fn count(f: impl FnOnce()) -> io::Result<u64> {
        let mut counter = Builder::new(Hardware::INSTRUCTIONS).build()?;
        counter.enable()?;
        f();
        counter.disable()?;
        let data = counter.read_count_and_time()?;
        if data.time_running < data.time_enabled {
            return Err(io::Error::other(
                "the instruction counter ran for only part of the call",
            ));
        }
        Ok(data.count)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::{io, mem::MaybeUninit};

    /// Counts the instructions of the process, including those in the kernel.
    pub(super) fn count(f: impl FnOnce()) -> io::Result<u64> {
        let start = executed()?;
        f();
        Ok(executed()? - start)
    }

    /// Returns the number of instructions that the process has executed so far.
    fn executed() -> io::Result<u64> {
        let pid = libc::pid_t::try_from(std::process::id()).map_err(io::Error::other)?;
        let mut usage = MaybeUninit::<libc::rusage_info_v4>::uninit();
        // SAFETY: the buffer has the layout that `RUSAGE_INFO_V4` selects.
        let status =
            unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, usage.as_mut_ptr().cast()) };
        if status != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the call succeeded, so it has filled the whole buffer.
        Ok(unsafe { usage.assume_init() }.ri_instructions)
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod platform {
    use std::io;

    pub(super) fn count(_: impl FnOnce()) -> io::Result<u64> {
        Err(io::ErrorKind::Unsupported.into())
    }
}
