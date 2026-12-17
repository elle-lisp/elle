// audited: 2026-12-15
//! The file/ primitives that set permission bits, an owner or times, and the mode argument every call that makes an entry takes.
//!
//! docs/io/permissions.md

use super::{file_request, string_arg};
use crate::io::request::{FileOp, Mode, Owner, Stamp};
use crate::primitives::ctx::NativeCtx;
use crate::primitives::def::RegionEffect;
use crate::primitives::kwarg::each_keyword;
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_ERROR};
use crate::value::types::Arity;
use crate::value::Value;

/// What a primitive answers when it refuses an argument.
type Refusal = (SignalBits, Value);

/// The refusal of kind `kind` with `msg`.
fn refuse(ctx: &mut NativeCtx<'_>, kind: &str, msg: String) -> Refusal {
    (SIG_ERROR, ctx.error(kind, msg))
}

/// `val` as a mode, or the refusal that names `name`: `:type-error` for a
/// value that is not an integer, `:argument-error` for one past 0o7777.
pub(crate) fn mode_arg(ctx: &mut NativeCtx<'_>, val: Value, name: &str) -> Result<Mode, Refusal> {
    let Some(n) = val.as_int() else {
        let msg = format!("{name}: expected an integer mode, got {}", val.type_name());
        return Err(refuse(ctx, "type-error", msg));
    };
    Mode::new(n).ok_or_else(|| {
        let msg = format!("{name}: a mode is an integer from 0 to 0o7777, got {n}");
        refuse(ctx, "argument-error", msg)
    })
}

/// Yield the operation `op` makes of the path in argument 0 and the `:mode`
/// from argument 1 on, which is `default` when the call names none.
pub(crate) fn path_mode_request(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    name: &str,
    default: Mode,
    op: impl FnOnce(String, Mode) -> FileOp,
) -> (SignalBits, Value) {
    let path = match string_arg(ctx, args, 0, name) {
        Ok(path) => path,
        Err(e) => return e,
    };
    let mut mode = default;
    let named = each_keyword(args, 1, name, ctx, |key, val, ctx| {
        if key != "mode" {
            return Ok(false);
        }
        mode = mode_arg(ctx, val, name)?;
        Ok(true)
    });
    match named {
        Ok(()) => file_request(ctx, op(path, mode)),
        Err(e) => e,
    }
}

/// `val` as a user or group ID: nil for "leave it", or an integer from 0 to
/// 4294967294.
fn id_arg(ctx: &mut NativeCtx<'_>, val: Value, name: &str) -> Result<Option<u32>, Refusal> {
    if val.is_nil() {
        return Ok(None);
    }
    let Some(n) = val.as_int() else {
        let msg = format!(
            "{name}: expected an integer ID or nil, got {}",
            val.type_name()
        );
        return Err(refuse(ctx, "type-error", msg));
    };
    Owner::id(n).map(Some).ok_or_else(|| {
        let msg = format!("{name}: an ID is an integer from 0 to 4294967294, got {n}");
        refuse(ctx, "argument-error", msg)
    })
}

/// `val` as a time in seconds since the epoch.
fn stamp_arg(ctx: &mut NativeCtx<'_>, val: Value, name: &str) -> Result<Stamp, Refusal> {
    let seconds = match (val.as_int(), val.as_float()) {
        (Some(n), _) => n as f64,
        (None, Some(f)) => f,
        (None, None) => {
            let msg = format!(
                "{name}: expected a number of seconds, got {}",
                val.type_name()
            );
            return Err(refuse(ctx, "type-error", msg));
        }
    };
    Stamp::from_seconds(seconds).ok_or_else(|| {
        let msg = format!("{name}: a time must be a finite number of seconds");
        refuse(ctx, "argument-error", msg)
    })
}

fn prim_file_chmod(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    let name = "file/chmod";
    let op = string_arg(ctx, args, 0, name).and_then(|path| {
        let mode = mode_arg(ctx, args[1], name)?;
        Ok(FileOp::Chmod { path, mode })
    });
    match op {
        Ok(op) => file_request(ctx, op),
        Err(e) => e,
    }
}

/// Yield a chown of the path in argument 0 to the IDs in arguments 1 and 2,
/// through a final symlink when `follow` holds.
fn chown(ctx: &mut NativeCtx<'_>, args: &[Value], name: &str, follow: bool) -> (SignalBits, Value) {
    let op = string_arg(ctx, args, 0, name).and_then(|path| {
        let uid = id_arg(ctx, args[1], name)?;
        let gid = id_arg(ctx, args[2], name)?;
        let owner = Owner { uid, gid };
        Ok(FileOp::Chown {
            path,
            owner,
            follow,
        })
    });
    match op {
        Ok(op) => file_request(ctx, op),
        Err(e) => e,
    }
}

fn prim_file_chown(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    chown(ctx, args, "file/chown", true)
}

fn prim_file_lchown(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    chown(ctx, args, "file/lchown", false)
}

fn prim_file_set_times(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    let name = "file/set-times";
    let path = match string_arg(ctx, args, 0, name) {
        Ok(path) => path,
        Err(e) => return e,
    };
    let (mut accessed, mut modified) = (None, None);
    let named = each_keyword(args, 1, name, ctx, |key, val, ctx| {
        match key {
            "accessed" => accessed = Some(stamp_arg(ctx, val, name)?),
            "modified" => modified = Some(stamp_arg(ctx, val, name)?),
            _ => return Ok(false),
        }
        Ok(true)
    });
    match named {
        Ok(()) => file_request(
            ctx,
            FileOp::SetTimes {
                path,
                accessed,
                modified,
            },
        ),
        Err(e) => e,
    }
}

// Each answers true from its completion, built at the completion's own
// `Birthplace`, so each is Immediate.
primitive! {
    "file/chmod" => prim_file_chmod {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::Exact(2),
        doc: "Set the permission bits of what path names to mode, an integer from 0 to 0o7777, \
              and answer true. Follows a symlink. A mode out of range signals :argument-error.",
        params: &["path", "mode"],
        category: "file",
        example: "(file/chmod \"run.sh\" 0o755)",
        effect: RegionEffect::Immediate,
    }
    "file/chown" => prim_file_chown {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::Exact(3),
        doc: "Set the owner and group of what path names, and answer true. Each ID is an \
              integer from 0 to 4294967294, or nil to leave it as it is. Follows a symlink.",
        params: &["path", "uid", "gid"],
        category: "file",
        example: "(file/chown \"data.txt\" nil (sys/gid))",
        effect: RegionEffect::Immediate,
    }
    "file/lchown" => prim_file_lchown {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::Exact(3),
        doc: "Set the owner and group of a symlink itself, as file/chown does for what it names.",
        params: &["path", "uid", "gid"],
        category: "file",
        example: "(file/lchown \"link\" (sys/euid) nil)",
        effect: RegionEffect::Immediate,
    }
    "file/set-times" => prim_file_set_times {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::AtLeast(1),
        doc: "Set the access and modification times of what path names from :accessed and \
              :modified, each seconds since the epoch, and answer true. A key left out leaves \
              its time as it is. Follows a symlink.",
        params: &["path"],
        category: "file",
        example: "(file/set-times \"data.txt\" :modified (clock/realtime))",
        effect: RegionEffect::Immediate,
    }
}
