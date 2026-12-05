//! audited: 2026-12-04
//! What a process cost: the `Usage` a reap or `getrusage` reports, and a live sample of a running child.
//!
//! docs/subprocess.md

/// What a child cost: CPU time in user mode and in the kernel, in
/// microseconds, the peak resident set in KiB, and the counts `getrusage(2)`
/// keeps. A count is `None` where the platform cannot read it for another
/// process, and its key is then absent (docs/subprocess.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Usage {
    pub user_us: i64,
    pub sys_us: i64,
    pub max_rss_kb: i64,
    pub minor_faults: Option<i64>,
    pub major_faults: Option<i64>,
    pub voluntary_switches: Option<i64>,
    pub involuntary_switches: Option<i64>,
    pub blocks_in: Option<i64>,
    pub blocks_out: Option<i64>,
}

impl Usage {
    /// What a `rusage` reports, for a reaped child or for this process. Linux
    /// counts `ru_maxrss` in KiB and macOS in bytes.
    ///
    /// `time_t`, `suseconds_t` and `c_long` differ in width across targets, so
    /// a widening that is a no-op on one target is not on another.
    #[allow(clippy::useless_conversion)]
    pub(crate) fn from_rusage(ru: &libc::rusage) -> Usage {
        let us = |tv: libc::timeval| i64::from(tv.tv_sec) * 1_000_000 + i64::from(tv.tv_usec);
        let rss = i64::from(ru.ru_maxrss);
        Usage {
            user_us: us(ru.ru_utime),
            sys_us: us(ru.ru_stime),
            max_rss_kb: if cfg!(target_os = "macos") {
                rss / 1024
            } else {
                rss
            },
            minor_faults: Some(i64::from(ru.ru_minflt)),
            major_faults: Some(i64::from(ru.ru_majflt)),
            voluntary_switches: Some(i64::from(ru.ru_nvcsw)),
            involuntary_switches: Some(i64::from(ru.ru_nivcsw)),
            blocks_in: Some(i64::from(ru.ru_inblock)),
            blocks_out: Some(i64::from(ru.ru_oublock)),
        }
    }

    /// A Linux process's usage from the text of its `/proc/PID/stat`,
    /// `/proc/PID/status` and, where readable, `/proc/PID/io`, with `hz`
    /// clock ticks to the second.
    ///
    /// `stat` and `io` sum over the whole thread group, exited threads
    /// included, as a reap does. The switch counts in `status` are the main
    /// thread's alone, so the sample leaves them out.
    #[cfg(any(target_os = "linux", target_os = "android", test))]
    pub(super) fn from_proc(stat: &str, status: &str, io: Option<&str>, hz: i64) -> Option<Usage> {
        if hz <= 0 {
            return None;
        }
        // The command name is field 2, in parentheses, and may itself hold
        // spaces and parentheses. The fields after the last `)` start at
        // field 3.
        let fields: Vec<&str> = stat[stat.rfind(')')? + 1..].split_whitespace().collect();
        let field = |n: usize| -> Option<i64> { fields.get(n - 3)?.parse().ok() };
        // `getrusage(2)` counts a block as 512 bytes of storage I/O.
        let blocks = io.and_then(|io| {
            Some((
                labelled(io, "read_bytes:")? / 512,
                labelled(io, "write_bytes:")? / 512,
            ))
        });
        Some(Usage {
            user_us: field(14)? * 1_000_000 / hz,
            sys_us: field(15)? * 1_000_000 / hz,
            max_rss_kb: labelled(status, "VmHWM:")?,
            minor_faults: Some(field(10)?),
            major_faults: Some(field(12)?),
            voluntary_switches: None,
            involuntary_switches: None,
            blocks_in: blocks.map(|(read, _)| read),
            blocks_out: blocks.map(|(_, written)| written),
        })
    }

    /// A running child's usage so far, from `/proc`. `None` once the child has
    /// exited: its memory is gone, and `status` no longer carries `VmHWM`.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    pub(super) fn sample(pid: u32) -> Option<Usage> {
        let read = |file: &str| std::fs::read_to_string(format!("/proc/{pid}/{file}")).ok();
        // SAFETY: sysconf reads a constant and has no preconditions.
        let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as i64;
        Usage::from_proc(&read("stat")?, &read("status")?, read("io").as_deref(), hz)
    }

    /// A running child's usage so far, from `proc_pid_rusage`. macOS keeps no
    /// peak for another process, so the resident set is the one at the call.
    #[cfg(target_os = "macos")]
    pub(super) fn sample(pid: u32) -> Option<Usage> {
        // SAFETY: an all-zero rusage_info_v2 is a valid out-buffer.
        let mut info: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
        // SAFETY: `info` is the buffer RUSAGE_INFO_V2 names, live for the call.
        let ret = unsafe {
            libc::proc_pid_rusage(
                pid as libc::c_int,
                libc::RUSAGE_INFO_V2,
                &mut info as *mut libc::rusage_info_v2 as *mut libc::rusage_info_t,
            )
        };
        if ret != 0 {
            return None;
        }
        Some(Usage {
            user_us: (mach_ns(info.ri_user_time) / 1000) as i64,
            sys_us: (mach_ns(info.ri_system_time) / 1000) as i64,
            max_rss_kb: (info.ri_resident_size / 1024) as i64,
            ..Usage::default()
        })
    }

    /// No way to read another process's usage here.
    #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "macos")))]
    pub(super) fn sample(_pid: u32) -> Option<Usage> {
        None
    }
}

/// The number after `label` on the line of a `/proc` file that starts with
/// it, as in `VmHWM:     2048 kB` or `read_bytes: 5120`.
#[cfg(any(target_os = "linux", target_os = "android", test))]
fn labelled(text: &str, label: &str) -> Option<i64> {
    text.lines()
        .find_map(|l| l.strip_prefix(label))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests;

/// Mach absolute time in nanoseconds. `proc_pid_rusage` reports CPU time in
/// Mach ticks, which are nanoseconds on Intel and are not on Apple silicon.
#[cfg(target_os = "macos")]
#[allow(deprecated)]
fn mach_ns(ticks: u64) -> u64 {
    let mut tb = libc::mach_timebase_info { numer: 0, denom: 0 };
    // SAFETY: `tb` is a live, writable timebase struct.
    if unsafe { libc::mach_timebase_info(&mut tb) } != 0 || tb.denom == 0 {
        return ticks;
    }
    (ticks as u128 * tb.numer as u128 / tb.denom as u128) as u64
}
