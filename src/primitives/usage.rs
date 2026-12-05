// audited: 2026-12-04
//! What a process has cost: `sys/rusage`, the struct it and `subprocess/rusage` answer, and `sys/conf`'s rates.
//!
//! docs/analysis/debugging.md
//! docs/subprocess.md

use crate::io::request::Usage;
use crate::primitives::ctx::NativeCtx;
use crate::primitives::def::RegionEffect;
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK};
use crate::value::heap::TableKey;
use crate::value::types::Arity;
use crate::value::Value;

/// `usage` as the struct both rusage primitives answer, born in the call's own
/// region. A count the platform could not read has no key
/// (docs/subprocess.md).
pub(crate) fn usage_struct(ctx: &mut NativeCtx<'_>, usage: Usage) -> Value {
    let mut fields = std::collections::BTreeMap::new();
    fields.insert(TableKey::keyword("user-us"), Value::int(usage.user_us));
    fields.insert(TableKey::keyword("sys-us"), Value::int(usage.sys_us));
    fields.insert(
        TableKey::keyword("max-rss-kb"),
        Value::int(usage.max_rss_kb),
    );
    let counts = [
        ("minor-faults", usage.minor_faults),
        ("major-faults", usage.major_faults),
        ("voluntary-switches", usage.voluntary_switches),
        ("involuntary-switches", usage.involuntary_switches),
        ("blocks-in", usage.blocks_in),
        ("blocks-out", usage.blocks_out),
    ];
    for (key, count) in counts {
        if let Some(n) = count {
            fields.insert(TableKey::keyword(key), Value::int(n));
        }
    }
    ctx.struct_from(fields)
}

/// What this process has cost so far: every thread it runs, terminated ones
/// included, and none of its children.
///
/// (sys/rusage) → {:user-us :sys-us :max-rss-kb}
pub(crate) fn prim_sys_rusage(ctx: &mut NativeCtx<'_>, _args: &[Value]) -> (SignalBits, Value) {
    // SAFETY: an all-zero rusage is a valid out-buffer, live for the call.
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    if unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) } != 0 {
        let err = std::io::Error::last_os_error();
        return (
            SIG_ERROR,
            ctx.error("io-error", format!("sys/rusage: {err}")),
        );
    }
    (SIG_OK, usage_struct(ctx, Usage::from_rusage(&ru)))
}

/// A rate the system counts in, from `sysconf(3)`.
///
/// (sys/conf :clock-ticks) → int
/// (sys/conf :page-size) → int
///
/// `c_long` is narrower than `i64` on some targets, so the widening is a
/// no-op only on some.
#[allow(clippy::useless_conversion)]
pub(crate) fn prim_sys_conf(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    let which =
        match ctx.keyword_spelling(args[0]).as_deref() {
            Some("clock-ticks") => libc::_SC_CLK_TCK,
            Some("page-size") => libc::_SC_PAGESIZE,
            Some(other) => return (
                SIG_ERROR,
                ctx.error(
                    "value-error",
                    format!(
                        "sys/conf: unknown key :{other}; the keys are :clock-ticks and :page-size"
                    ),
                ),
            ),
            None => return type_error!(ctx, args[0], "sys/conf", "keyword"),
        };
    // SAFETY: sysconf reads a constant and has no preconditions.
    let n = unsafe { libc::sysconf(which) };
    if n <= 0 {
        let err = std::io::Error::last_os_error();
        return (SIG_ERROR, ctx.error("io-error", format!("sys/conf: {err}")));
    }
    (SIG_OK, Value::int(i64::from(n)))
}

primitive! {
    "sys/rusage" => prim_sys_rusage {
        signal: Signal::ambient_errors(),
        arity: Arity::Exact(0),
        doc: "Return what this process has cost so far: :user-us and :sys-us, CPU time in user mode and in the kernel in microseconds, summed over every thread; :max-rss-kb, the peak resident set in KiB; and the counts :minor-faults :major-faults :voluntary-switches :involuntary-switches :blocks-in :blocks-out. Counts none of the process's children.",
        params: &[],
        category: "sys",
        example: "(sys/rusage)",
        effect: RegionEffect::Fresh,
    }
    "sys/conf" => prim_sys_conf {
        signal: Signal::ambient_errors(),
        arity: Arity::Exact(1),
        doc: "Return a rate the system counts in, as an integer: :clock-ticks, the clock ticks per second that /proc reports CPU time in, or :page-size, the kernel's page size in bytes.",
        params: &["key"],
        category: "sys",
        example: "(sys/conf :clock-ticks)",
        effect: RegionEffect::Immediate,
    }
}
