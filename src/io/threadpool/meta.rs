// audited: 2026-12-15
//! The operations a pool worker runs on a path's metadata in one call or one claim, and what each reports.
//!
//! docs/io/files.md
//! docs/impl/io/platforms.md

use super::attrs;
use super::file::failed;
use crate::io::request::{Mode, PathTest, StatRecord};
use std::sync::atomic::{AtomicU64, Ordering};

/// The number the next temporary entry of this process takes.
pub(in crate::io) static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// How many names a temporary entry tries before it gives up.
pub(in crate::io) const TEMP_ATTEMPTS: u64 = 1024;

/// The metadata of `path`, through a final symlink when `follow` holds: 0 and
/// the encoded [`StatRecord`].
pub(super) fn stat(path: &str, follow: bool) -> (i32, Vec<u8>) {
    let meta = if follow {
        std::fs::metadata(path)
    } else {
        std::fs::symlink_metadata(path)
    };
    match meta {
        Ok(meta) => (0, StatRecord::from_metadata(&meta).encode()),
        Err(e) => failed(&e),
    }
}

/// The length of the file `path` names: 0 and eight little-endian bytes.
pub(super) fn size(path: &str) -> (i32, Vec<u8>) {
    match std::fs::metadata(path) {
        Ok(meta) => (0, meta.len().to_le_bytes().to_vec()),
        Err(e) => failed(&e),
    }
}

/// The path the `n`th temporary directory of this process takes under `root`.
pub(in crate::io) fn temp_candidate(root: &str, n: u64) -> String {
    crate::path::join(&[root, &format!("elle-{}-{}", std::process::id(), n)])
}

/// Make a directory under `root` with a name nothing holds, that only its
/// owner may use, taking each candidate's number from `counter`: 0 and the
/// new path.
pub(super) fn make_temp_dir(root: &str, counter: &AtomicU64) -> (i32, Vec<u8>) {
    claim_temp(root, counter, |p| attrs::mkdir(p, Mode::PRIVATE_DIR))
}

/// Make an empty file the same way: 0 and the new path.
pub(super) fn make_temp_file(root: &str, counter: &AtomicU64) -> (i32, Vec<u8>) {
    claim_temp(root, counter, |p| attrs::create_new(p, Mode::PRIVATE_FILE))
}

/// Claim a name under `root` with `claim`, which makes the entry and fails
/// with `EEXIST` where something is: 0 and the new path.
///
/// `claim` is atomic. A name that exists already, which a recycled pid meets
/// when a dead process left one, takes the next number; any other failure
/// ends the search.
fn claim_temp(
    root: &str,
    counter: &AtomicU64,
    claim: impl Fn(&str) -> std::io::Result<()>,
) -> (i32, Vec<u8>) {
    for _ in 0..TEMP_ATTEMPTS {
        let candidate = temp_candidate(root, counter.fetch_add(1, Ordering::Relaxed));
        match claim(&candidate) {
            Ok(()) => return (0, candidate.into_bytes()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return failed(&e),
        }
    }
    out_of_names()
}

/// What a temporary directory answers once every name it tried was taken.
pub(in crate::io) fn out_of_names() -> (i32, Vec<u8>) {
    let why = format!("no free name after {TEMP_ATTEMPTS} attempts");
    (-libc::EEXIST, why.into_bytes())
}

/// Whether `path` names what `test` asks for: 1 or 0, and never a failure. A
/// path the OS cannot reach answers 0.
pub(super) fn probe(path: &str, test: PathTest) -> (i32, Vec<u8>) {
    let holds = if test.asks_access() {
        attrs::access(path, test)
    } else {
        std::fs::metadata(path).is_ok_and(|meta| match test {
            PathTest::File => meta.is_file(),
            PathTest::Dir => meta.is_dir(),
            _ => true,
        })
    };
    (i32::from(holds), Vec::new())
}
