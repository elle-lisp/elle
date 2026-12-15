// audited: 2026-12-15
//! FileKind — what a completion builds from a file operation, and the primitive its error names.
//!
//! docs/io/files.md

use super::{FileOp, PathTest};

/// What a completion builds from a [`FileOp`]'s result, which the pending
/// entry keeps in place of the operation.
///
/// A kind carries what picks the primitive its error names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Sync,
    Stat { follow: bool },
    Size,
    List,
    Mkdir { parents: bool },
    Delete,
    DeleteDir { recursive: bool },
    Rename,
    MakeTempDir,
    MakeTemp,
    Probe(PathTest),
    Canonicalize,
    Chmod,
    Chown { follow: bool },
    SetTimes,
    Truncate,
    Symlink,
    Link,
    ReadLink,
    Mkfifo,
    CreateNew,
    Statvfs,
}

impl FileKind {
    /// The primitive that raises this kind of operation, which its error names.
    pub fn primitive(self) -> &'static str {
        match self {
            FileKind::Sync => "file/sync",
            FileKind::Stat { follow: true } => "file/stat",
            FileKind::Stat { follow: false } => "file/lstat",
            FileKind::Size => "file/size",
            FileKind::List => "file/ls",
            FileKind::Mkdir { parents: false } => "file/mkdir",
            FileKind::Mkdir { parents: true } => "file/mkdir-all",
            FileKind::Delete => "file/delete",
            FileKind::DeleteDir { recursive: false } => "file/delete-dir",
            FileKind::DeleteDir { recursive: true } => "file/delete-dir-all",
            FileKind::Rename => "file/rename",
            FileKind::MakeTempDir => "file/mktempdir",
            FileKind::MakeTemp => "file/mktemp",
            FileKind::Probe(PathTest::Exists) => "path/exists?",
            FileKind::Probe(PathTest::File) => "path/file?",
            FileKind::Probe(PathTest::Dir) => "path/dir?",
            FileKind::Probe(PathTest::Readable) => "path/readable?",
            FileKind::Probe(PathTest::Writable) => "path/writable?",
            FileKind::Probe(PathTest::Executable) => "path/executable?",
            FileKind::Canonicalize => "path/canonicalize",
            FileKind::Chmod => "file/chmod",
            FileKind::Chown { follow: true } => "file/chown",
            FileKind::Chown { follow: false } => "file/lchown",
            FileKind::SetTimes => "file/set-times",
            FileKind::Truncate => "file/truncate",
            FileKind::Symlink => "file/symlink",
            FileKind::Link => "file/link",
            FileKind::ReadLink => "file/readlink",
            FileKind::Mkfifo => "file/mkfifo",
            FileKind::CreateNew => "file/create-new",
            FileKind::Statvfs => "file/statvfs",
        }
    }
}

impl FileOp {
    /// The kind of answer this operation's completion builds.
    pub fn kind(&self) -> FileKind {
        match self {
            FileOp::Sync { .. } => FileKind::Sync,
            FileOp::Stat { follow, .. } => FileKind::Stat { follow: *follow },
            FileOp::Size { .. } => FileKind::Size,
            FileOp::List { .. } => FileKind::List,
            FileOp::Mkdir { parents, .. } => FileKind::Mkdir { parents: *parents },
            FileOp::Delete { .. } => FileKind::Delete,
            FileOp::DeleteDir { recursive, .. } => FileKind::DeleteDir {
                recursive: *recursive,
            },
            FileOp::Rename { .. } => FileKind::Rename,
            FileOp::MakeTempDir { .. } => FileKind::MakeTempDir,
            FileOp::MakeTemp { .. } => FileKind::MakeTemp,
            FileOp::Probe { test, .. } => FileKind::Probe(*test),
            FileOp::Canonicalize { .. } => FileKind::Canonicalize,
            FileOp::Chmod { .. } => FileKind::Chmod,
            FileOp::Chown { follow, .. } => FileKind::Chown { follow: *follow },
            FileOp::SetTimes { .. } => FileKind::SetTimes,
            FileOp::Truncate { .. } => FileKind::Truncate,
            FileOp::Symlink { .. } => FileKind::Symlink,
            FileOp::Link { .. } => FileKind::Link,
            FileOp::ReadLink { .. } => FileKind::ReadLink,
            FileOp::Mkfifo { .. } => FileKind::Mkfifo,
            FileOp::CreateNew { .. } => FileKind::CreateNew,
            FileOp::Statvfs { .. } => FileKind::Statvfs,
        }
    }
}
