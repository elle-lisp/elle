// audited: 2026-12-15
//! The file/ primitives that make an empty file, a fifo or a temporary file, set a file's length, and read a filesystem's use.
//!
//! docs/io/files.md

use super::manage::temp_request;
use super::perms::path_mode_request;
use super::{file_request, path_request, string_arg};
use crate::io::request::{FileOp, Mode};
use crate::primitives::ctx::NativeCtx;
use crate::primitives::def::RegionEffect;
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_ERROR};
use crate::value::types::Arity;
use crate::value::Value;

fn prim_file_create_new(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    path_mode_request(ctx, args, "file/create-new", Mode::FILE, |path, mode| {
        FileOp::CreateNew { path, mode }
    })
}

fn prim_file_mkfifo(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    path_mode_request(ctx, args, "file/mkfifo", Mode::FILE, |path, mode| {
        FileOp::Mkfifo { path, mode }
    })
}

fn prim_file_truncate(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    let name = "file/truncate";
    let path = match string_arg(ctx, args, 0, name) {
        Ok(path) => path,
        Err(e) => return e,
    };
    match args[1].as_int() {
        Some(n) => match u64::try_from(n) {
            Ok(len) => file_request(ctx, FileOp::Truncate { path, len }),
            Err(_) => (
                SIG_ERROR,
                ctx.error(
                    "argument-error",
                    format!("{name}: a length is never negative, got {n}"),
                ),
            ),
        },
        None => type_error!(ctx, args[1], "file/truncate", "integer"),
    }
}

fn prim_file_mktemp(ctx: &mut NativeCtx<'_>, _args: &[Value]) -> (SignalBits, Value) {
    temp_request(ctx, "file/mktemp", |root| FileOp::MakeTemp { root })
}

fn prim_file_statvfs(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    path_request(ctx, args, "file/statvfs", |path| FileOp::Statvfs { path })
}

// An answer of true is Immediate. A path or a struct is Opaque: it stores
// nothing, and the completion builds it at its own `Birthplace`.
primitive! {
    "file/create-new" => prim_file_create_new {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::AtLeast(1),
        doc: "Make an empty file at path, with :mode (default 0o666) less the umask, and \
              answer true. Signals :io-error when anything is there, a dangling symlink \
              included: the check and the create are one step.",
        params: &["path"],
        category: "file",
        example: "(file/create-new \"app.lock\" :mode 0o600)",
        effect: RegionEffect::Immediate,
    }
    "file/mkfifo" => prim_file_mkfifo {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::AtLeast(1),
        doc: "Make a fifo at path, with :mode (default 0o666) less the umask, and answer true.",
        params: &["path"],
        category: "file",
        example: "(file/mkfifo \"events\" :mode 0o600)",
        effect: RegionEffect::Immediate,
    }
    "file/truncate" => prim_file_truncate {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::Exact(2),
        doc: "Set the length of the file at path to len bytes, and answer true. What lies \
              past len goes, and an extension reads as zero bytes.",
        params: &["path", "len"],
        category: "file",
        example: "(file/truncate \"log.txt\" 0)",
        effect: RegionEffect::Immediate,
    }
    "file/mktemp" => prim_file_mktemp {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::Exact(0),
        doc: "Make an empty file with a unique name under the platform temp root (TMPDIR on \
              Unix), with mode 0o600, and return its path. Delete it when you are done.",
        params: &[],
        category: "file",
        example: "(file/mktemp)",
        effect: RegionEffect::Opaque,
    }
    "file/statvfs" => prim_file_statvfs {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::Exact(1),
        doc: "Answer the size and use of the filesystem that holds path, as statvfs(3) \
              reports them: :block-size, :blocks, :blocks-free, :blocks-available, :files, \
              :files-free, :files-available, :name-max and :readonly.",
        params: &["path"],
        category: "file",
        example: "(file/statvfs \".\")",
        effect: RegionEffect::Opaque,
    }
}
