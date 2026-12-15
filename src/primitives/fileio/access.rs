// audited: 2026-12-15
//! Whether this process may read, write or execute a path, and the user and group IDs it runs as.
//!
//! docs/io/permissions.md

use crate::io::request::PathTest;
use crate::primitives::ctx::NativeCtx;
use crate::primitives::def::{RegionEffect, RetType};
use crate::primitives::path::probe;
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_OK};
use crate::value::types::Arity;
use crate::value::Value;

fn prim_path_is_readable(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    probe(ctx, args, "path/readable?", PathTest::Readable)
}

fn prim_path_is_writable(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    probe(ctx, args, "path/writable?", PathTest::Writable)
}

fn prim_path_is_executable(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    probe(ctx, args, "path/executable?", PathTest::Executable)
}

fn prim_sys_uid(_ctx: &mut NativeCtx<'_>, _args: &[Value]) -> (SignalBits, Value) {
    (SIG_OK, Value::int(i64::from(unsafe { libc::getuid() })))
}

fn prim_sys_gid(_ctx: &mut NativeCtx<'_>, _args: &[Value]) -> (SignalBits, Value) {
    (SIG_OK, Value::int(i64::from(unsafe { libc::getgid() })))
}

fn prim_sys_euid(_ctx: &mut NativeCtx<'_>, _args: &[Value]) -> (SignalBits, Value) {
    (SIG_OK, Value::int(i64::from(unsafe { libc::geteuid() })))
}

primitive! {
    "path/readable?" => prim_path_is_readable {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::Exact(1),
        doc: "True when this process may read what path names, by its effective IDs, as \
              faccessat(2) answers. False for a path it cannot reach; never fails.",
        params: &["path"],
        category: "path",
        example: "(path/readable? \"data.txt\")",
        effect: RegionEffect::Immediate,
    }
    "path/writable?" => prim_path_is_writable {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::Exact(1),
        doc: "True when this process may write what path names, by its effective IDs, as \
              faccessat(2) answers. False for a path it cannot reach; never fails.",
        params: &["path"],
        category: "path",
        example: "(path/writable? \"data.txt\")",
        effect: RegionEffect::Immediate,
    }
    "path/executable?" => prim_path_is_executable {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::Exact(1),
        doc: "True when this process may execute, or search, what path names, by its \
              effective IDs, as faccessat(2) answers. False for a path it cannot reach; \
              never fails.",
        params: &["path"],
        category: "path",
        example: "(path/executable? \"run.sh\")",
        effect: RegionEffect::Immediate,
    }
    "sys/uid" => prim_sys_uid {
        signal: Signal::ambient(),
        arity: Arity::Exact(0),
        doc: "Return the process's real user ID.",
        params: &[],
        category: "sys",
        example: "(sys/uid)",
        ret: RetType::Int,
        effect: RegionEffect::Immediate,
    }
    "sys/gid" => prim_sys_gid {
        signal: Signal::ambient(),
        arity: Arity::Exact(0),
        doc: "Return the process's real group ID.",
        params: &[],
        category: "sys",
        example: "(sys/gid)",
        ret: RetType::Int,
        effect: RegionEffect::Immediate,
    }
    "sys/euid" => prim_sys_euid {
        signal: Signal::ambient(),
        arity: Arity::Exact(0),
        doc: "Return the process's effective user ID, which owns each file it makes.",
        params: &[],
        category: "sys",
        example: "(sys/euid)",
        ret: RetType::Int,
        effect: RegionEffect::Immediate,
    }
}
