// audited: 2026-12-15
//! FileOp — a metadata operation or a sync on a file named by its path, and the kind of answer its completion builds.
//!
//! docs/impl/io/platforms.md
//! docs/io/files.md
//! docs/io/permissions.md

use super::mode::{Mode, Owner, Stamp};

mod kind;
pub use kind::FileKind;

/// An operation on a file named by its path, which the ring or a pool worker
/// runs (docs/impl/io/platforms.md). None moves a file's contents; the calls
/// that do are port calls (docs/io/files.md).
///
/// Every field is owned and `Send`, so the submission clones the operation
/// into the `PoolOp` the worker runs.
#[derive(Debug, Clone)]
pub enum FileOp {
    /// Flush the file or directory at `path` to stable storage, as fsync(2)
    /// does. Returns nil.
    Sync { path: String },
    /// Read the metadata of what `path` names, through a final symlink when
    /// `follow` holds. Returns the stat struct.
    Stat { path: String, follow: bool },
    /// Read the size of the file `path` names. Returns an int.
    Size { path: String },
    /// Read the names in the directory `path` names. Returns a list of strings.
    List { path: String },
    /// Make the directory `path` with `mode`, less the umask, and every
    /// missing parent with it when `parents` holds. Returns true.
    Mkdir {
        path: String,
        parents: bool,
        mode: Mode,
    },
    /// Remove the file `path` names. Returns true.
    Delete { path: String },
    /// Remove the directory `path`, and everything under it when `recursive`
    /// holds. Returns true.
    DeleteDir { path: String, recursive: bool },
    /// Rename `from` to `to`. Returns true.
    Rename { from: String, to: String },
    /// Make a directory with a name nothing else holds, under `root`, that
    /// only its owner may use. Returns its path.
    MakeTempDir { root: String },
    /// Make an empty file the same way. Returns its path.
    MakeTemp { root: String },
    /// Ask whether `path` names what `test` asks for. Returns a bool, and
    /// false for a path it cannot reach.
    Probe { path: String, test: PathTest },
    /// Resolve `path` to an absolute one with no symlink in it. Returns the
    /// resolved path.
    Canonicalize { path: String },
    /// Set the permission bits of what `path` names, through a symlink.
    /// Returns true.
    Chmod { path: String, mode: Mode },
    /// Give what `path` names to `owner`, through a final symlink when
    /// `follow` holds. Returns true.
    Chown {
        path: String,
        owner: Owner,
        follow: bool,
    },
    /// Set the times of what `path` names, through a symlink, leaving a
    /// `None` as it is. Returns true.
    SetTimes {
        path: String,
        accessed: Option<Stamp>,
        modified: Option<Stamp>,
    },
    /// Set the length of the file `path` names. Returns true.
    Truncate { path: String, len: u64 },
    /// Make `link` a symlink that holds `target`. Returns true.
    Symlink { target: String, link: String },
    /// Make `to` a second name for the file `from` names. Returns true.
    Link { from: String, to: String },
    /// Read the target of the symlink `path`. Returns it.
    ReadLink { path: String },
    /// Make a fifo at `path` with `mode`, less the umask. Returns true.
    Mkfifo { path: String, mode: Mode },
    /// Make an empty file at `path` with `mode`, less the umask, where
    /// nothing is. Returns true.
    CreateNew { path: String, mode: Mode },
    /// Read the size and use of the filesystem that holds `path`. Returns the
    /// statvfs struct.
    Statvfs { path: String },
}

/// What a [`FileOp::Probe`] asks of a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathTest {
    /// Anything is there, through a final symlink.
    Exists,
    /// A regular file is there.
    File,
    /// A directory is there.
    Dir,
    /// This process may read it, by its effective IDs.
    Readable,
    /// This process may write it, by its effective IDs.
    Writable,
    /// This process may execute or search it, by its effective IDs.
    Executable,
}

impl PathTest {
    /// Whether the test asks `faccessat(2)` rather than reading a stat.
    pub fn asks_access(self) -> bool {
        matches!(
            self,
            PathTest::Readable | PathTest::Writable | PathTest::Executable
        )
    }
}

impl FileOp {
    /// Make the directory `path` with `mode`, and its missing parents with it
    /// when `parents` holds.
    pub fn mkdir(path: impl Into<String>, parents: bool, mode: Mode) -> FileOp {
        FileOp::Mkdir {
            path: path.into(),
            parents,
            mode,
        }
    }

    /// The path the operation names, which its error reports: for a rename or
    /// a link, the file it moves from or names again; for a symlink, the link;
    /// and for a temporary entry, the root it makes one under.
    pub fn path(&self) -> &str {
        match self {
            FileOp::Sync { path }
            | FileOp::Stat { path, .. }
            | FileOp::Size { path }
            | FileOp::List { path }
            | FileOp::Mkdir { path, .. }
            | FileOp::Delete { path }
            | FileOp::DeleteDir { path, .. }
            | FileOp::Probe { path, .. }
            | FileOp::Canonicalize { path }
            | FileOp::Chmod { path, .. }
            | FileOp::Chown { path, .. }
            | FileOp::SetTimes { path, .. }
            | FileOp::Truncate { path, .. }
            | FileOp::ReadLink { path }
            | FileOp::Mkfifo { path, .. }
            | FileOp::CreateNew { path, .. }
            | FileOp::Statvfs { path } => path,
            FileOp::Rename { from, .. } | FileOp::Link { from, .. } => from,
            FileOp::Symlink { link, .. } => link,
            FileOp::MakeTempDir { root } | FileOp::MakeTemp { root } => root,
        }
    }

    /// What a submission to the pool declares about the wait this operation may
    /// enter (docs/impl/io/cancel.md). A sync opens its path non-blocking, and
    /// `fsync(2)` waits on nothing outside this process. A walk takes one
    /// blocking call per entry or path component, and a stop pipe from `hub`
    /// that it checks before each. Every other operation is one blocking step
    /// that no stop pipe reaches.
    pub(in crate::io) fn bounds(
        &self,
        hub: &mut crate::io::threadpool::CompletionHub,
        id: crate::io::SubmissionId,
    ) -> crate::io::threadpool::Bounds {
        use crate::io::threadpool::Bounds;
        match self {
            FileOp::Sync { .. } => Bounds::prompt(),
            FileOp::List { .. }
            | FileOp::Mkdir { parents: true, .. }
            | FileOp::DeleteDir {
                recursive: true, ..
            }
            | FileOp::Canonicalize { .. } => hub.bounds(id, super::Bound::NONE),
            FileOp::Stat { .. }
            | FileOp::Size { .. }
            | FileOp::Mkdir { parents: false, .. }
            | FileOp::Delete { .. }
            | FileOp::DeleteDir {
                recursive: false, ..
            }
            | FileOp::Rename { .. }
            | FileOp::MakeTempDir { .. }
            | FileOp::MakeTemp { .. }
            | FileOp::Probe { .. }
            | FileOp::Chmod { .. }
            | FileOp::Chown { .. }
            | FileOp::SetTimes { .. }
            | FileOp::Truncate { .. }
            | FileOp::Symlink { .. }
            | FileOp::Link { .. }
            | FileOp::ReadLink { .. }
            | FileOp::Mkfifo { .. }
            | FileOp::CreateNew { .. }
            | FileOp::Statvfs { .. } => Bounds::uninterruptible(),
        }
    }
}
