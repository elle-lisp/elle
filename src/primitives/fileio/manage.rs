// audited: 2026-12-15
//! The file/ primitives that change metadata: delete, mkdir, mktempdir and rename, and the size of a file.
//!
//! docs/io/files.md

use super::perms::path_mode_request;
use super::*;
use crate::io::request::Mode;

/// Delete a file
pub(crate) fn prim_delete_file(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    path_request(ctx, args, "file/delete", |path| FileOp::Delete { path })
}

/// Delete a directory (must be empty)
pub(crate) fn prim_delete_directory(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    path_request(ctx, args, "file/delete-dir", |path| FileOp::DeleteDir {
        path,
        recursive: false,
    })
}

/// Delete a directory and everything under it (need not be empty)
pub(crate) fn prim_delete_directory_all(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    path_request(ctx, args, "file/delete-dir-all", |path| FileOp::DeleteDir {
        path,
        recursive: true,
    })
}

/// Yield the operation `op` makes of the platform temp root, which names its
/// new entry: `file/mktempdir` and `file/mktemp`.
///
/// The root is `std::env::temp_dir()`, so `TMPDIR` (Unix) or `%TEMP%`
/// (Windows) redirects it — the seam for pointing scratch space at a
/// tmpfs like /dev/shm without any path appearing in Elle code. The root is
/// read here, on the thread that asks; the worker picks the name.
pub(crate) fn temp_request(
    ctx: &mut NativeCtx<'_>,
    name: &str,
    op: impl FnOnce(String) -> FileOp,
) -> (SignalBits, Value) {
    match std::env::temp_dir().into_os_string().into_string() {
        Ok(root) => file_request(ctx, op(root)),
        Err(root) => (
            SIG_ERROR,
            ctx.error(
                "io-error",
                format!(
                    "{}: the temp root is not UTF-8: {}",
                    name,
                    root.to_string_lossy()
                ),
            ),
        ),
    }
}

/// Create a uniquely-named directory, its owner's alone, under the platform
/// temp root.
pub(crate) fn prim_make_temp_directory(
    ctx: &mut NativeCtx<'_>,
    _args: &[Value],
) -> (SignalBits, Value) {
    temp_request(ctx, "file/mktempdir", |root| FileOp::MakeTempDir { root })
}

/// Create a directory, with `:mode` less the umask
pub(crate) fn prim_create_directory(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    path_mode_request(ctx, args, "file/mkdir", Mode::DIR, |path, mode| {
        FileOp::mkdir(path, false, mode)
    })
}

/// Create a directory and all parent directories, each with `:mode` less the
/// umask
pub(crate) fn prim_create_directory_all(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    path_mode_request(ctx, args, "file/mkdir-all", Mode::DIR, |path, mode| {
        FileOp::mkdir(path, true, mode)
    })
}

/// Rename a file
pub(crate) fn prim_rename_file(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    match string_pair(ctx, args, "file/rename") {
        Ok((from, to)) => file_request(ctx, FileOp::Rename { from, to }),
        Err(e) => e,
    }
}

/// Get file size in bytes
pub(crate) fn prim_file_size(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    path_request(ctx, args, "file/size", |path| FileOp::Size { path })
}
