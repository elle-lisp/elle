// audited: 2026-12-15
//! The file/ primitives that make a symlink or a hard link, and read a symlink's target.
//!
//! docs/io/files.md

use super::{file_request, path_request, string_pair};
use crate::io::request::FileOp;
use crate::primitives::ctx::NativeCtx;
use crate::primitives::def::RegionEffect;
use crate::signals::Signal;
use crate::value::fiber::SignalBits;
use crate::value::types::Arity;
use crate::value::Value;

fn prim_file_symlink(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    match string_pair(ctx, args, "file/symlink") {
        Ok((target, link)) => file_request(ctx, FileOp::Symlink { target, link }),
        Err(e) => e,
    }
}

fn prim_file_readlink(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    path_request(ctx, args, "file/readlink", |path| FileOp::ReadLink { path })
}

fn prim_file_link(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    match string_pair(ctx, args, "file/link") {
        Ok((from, to)) => file_request(ctx, FileOp::Link { from, to }),
        Err(e) => e,
    }
}

primitive! {
    // Immediate: the completion answers true.
    "file/symlink" => prim_file_symlink {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::Exact(2),
        doc: "Make link a symbolic link that holds target, as `ln -s target link` does, and \
              answer true. The target is text and need not exist. An error's :path names \
              the link.",
        params: &["target", "link"],
        category: "file",
        example: "(file/symlink \"data-v2.txt\" \"data.txt\")",
        effect: RegionEffect::Immediate,
    }
    // Opaque: the completion builds the target at its own `Birthplace`.
    "file/readlink" => prim_file_readlink {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::Exact(1),
        doc: "Answer the target a symbolic link holds, as it was written. A path that is not \
              a symlink signals :io-error.",
        params: &["link"],
        category: "file",
        example: "(file/readlink \"data.txt\")",
        effect: RegionEffect::Opaque,
    }
    // Immediate: the completion answers true.
    "file/link" => prim_file_link {
        signal: Signal::fs_io_yields_errors(),
        arity: Arity::Exact(2),
        doc: "Make new a second name for the file old names, as `ln old new` does, and answer \
              true. An error's :path names old.",
        params: &["old", "new"],
        category: "file",
        example: "(file/link \"data.txt\" \"backup.txt\")",
        effect: RegionEffect::Immediate,
    }
}
