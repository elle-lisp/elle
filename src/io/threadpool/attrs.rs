// audited: 2026-12-15
//! The operations a pool worker runs that set permissions, owners and times, make links and entries, or read a link or a filesystem.
//!
//! docs/io/permissions.md
//! docs/io/files.md

use super::file::failed;
use crate::io::request::{Mode, Owner, PathTest, Stamp, StatvfsRecord};
use std::ffi::CString;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};

/// What a call that answers nothing reports: 0, or its failure.
pub(super) fn done(r: std::io::Result<()>) -> (i32, Vec<u8>) {
    match r {
        Ok(()) => (0, Vec::new()),
        Err(e) => failed(&e),
    }
}

/// `path` as the C string a system call takes. A path that holds a NUL names
/// nothing, and fails with `EINVAL`.
fn c_path(path: &str) -> std::io::Result<CString> {
    CString::new(path).map_err(|_| std::io::Error::from_raw_os_error(libc::EINVAL))
}

/// 0 for a call that answered 0, or the failure its `errno` holds.
fn checked(ret: libc::c_int) -> std::io::Result<()> {
    if ret == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

pub(super) fn chmod(path: &str, mode: Mode) -> (i32, Vec<u8>) {
    done(std::fs::set_permissions(
        path,
        std::fs::Permissions::from_mode(mode.bits()),
    ))
}

/// Give what `path` names to `owner`, through a final symlink when `follow`
/// holds.
pub(super) fn chown(path: &str, owner: Owner, follow: bool) -> (i32, Vec<u8>) {
    done(if follow {
        std::os::unix::fs::chown(path, owner.uid, owner.gid)
    } else {
        std::os::unix::fs::lchown(path, owner.uid, owner.gid)
    })
}

/// Set the times of what `path` names, through a symlink. A `None` leaves its
/// time as it is, which `utimensat(2)` spells `UTIME_OMIT`.
pub(super) fn set_times(
    path: &str,
    accessed: Option<Stamp>,
    modified: Option<Stamp>,
) -> (i32, Vec<u8>) {
    let spec = |t: Option<Stamp>| match t {
        Some(t) => timespec(t.secs() as libc::time_t, t.nanos() as libc::c_long),
        None => timespec(0, libc::UTIME_OMIT),
    };
    let times = [spec(accessed), spec(modified)];
    done(c_path(path).and_then(|p| {
        checked(unsafe { libc::utimensat(libc::AT_FDCWD, p.as_ptr(), times.as_ptr(), 0) })
    }))
}

/// The `timespec` of `sec` and `nsec`. Some targets pad the struct, so it
/// starts zeroed rather than from a literal that names every field.
fn timespec(sec: libc::time_t, nsec: libc::c_long) -> libc::timespec {
    // SAFETY: a timespec is plain integers, for which zero is a value.
    let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
    ts.tv_sec = sec;
    ts.tv_nsec = nsec;
    ts
}

/// Set the length of the file `path` names. A length past what `off_t` holds
/// fails with `EFBIG`, as the kernel fails one past the filesystem's limit.
pub(super) fn truncate(path: &str, len: u64) -> (i32, Vec<u8>) {
    let Ok(len) = libc::off_t::try_from(len) else {
        return done(Err(std::io::Error::from_raw_os_error(libc::EFBIG)));
    };
    done(c_path(path).and_then(|p| checked(unsafe { libc::truncate(p.as_ptr(), len) })))
}

/// The target of the symlink `path`: 0 and its text. A target that is not
/// UTF-8 fails with `EINVAL`, since an Elle string cannot hold it.
pub(super) fn read_link(path: &str) -> (i32, Vec<u8>) {
    match std::fs::read_link(path) {
        Ok(target) => match target.into_os_string().into_string() {
            Ok(text) => (0, text.into_bytes()),
            Err(_) => failed(&std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "the link's target is not valid UTF-8",
            )),
        },
        Err(e) => failed(&e),
    }
}

pub(super) fn mkfifo(path: &str, mode: Mode) -> (i32, Vec<u8>) {
    done(
        c_path(path).and_then(|p| {
            checked(unsafe { libc::mkfifo(p.as_ptr(), mode.bits() as libc::mode_t) })
        }),
    )
}

/// Make an empty file at `path` where nothing is, `O_CREAT | O_EXCL`. A
/// dangling symlink is something, so the open refuses it. The open makes a
/// regular file, so it never waits, and the descriptor closes at once.
pub(super) fn create_new(path: &str, mode: Mode) -> std::io::Result<()> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode.bits())
        .open(path)
        .map(drop)
}

/// Make the directory `path` with `mode`, less the umask.
pub(super) fn mkdir(path: &str, mode: Mode) -> std::io::Result<()> {
    std::fs::DirBuilder::new().mode(mode.bits()).create(path)
}

/// The size and use of the filesystem that holds `path`: 0 and the encoded
/// [`StatvfsRecord`].
pub(super) fn statvfs(path: &str) -> (i32, Vec<u8>) {
    let p = match c_path(path) {
        Ok(p) => p,
        Err(e) => return failed(&e),
    };
    let mut st = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if let Err(e) = checked(unsafe { libc::statvfs(p.as_ptr(), st.as_mut_ptr()) }) {
        return failed(&e);
    }
    // SAFETY: statvfs(3) answered 0, so it filled `st`.
    let st = unsafe { st.assume_init() };
    (0, StatvfsRecord::from_statvfs(&st).encode())
}

/// Whether this process may use `path` as `test` asks, by its effective IDs,
/// as an open checks them. A path the OS cannot reach is one it may not use.
pub(super) fn access(path: &str, test: PathTest) -> bool {
    let how = match test {
        PathTest::Readable => libc::R_OK,
        PathTest::Writable => libc::W_OK,
        PathTest::Executable => libc::X_OK,
        PathTest::Exists | PathTest::File | PathTest::Dir => {
            unreachable!("access: {test:?} reads a stat")
        }
    };
    c_path(path).is_ok_and(|p| unsafe {
        libc::faccessat(libc::AT_FDCWD, p.as_ptr(), how, BY_EFFECTIVE_IDS) == 0
    })
}

/// The flag that makes `faccessat(2)` check the effective IDs.
#[cfg(not(target_os = "android"))]
const BY_EFFECTIVE_IDS: libc::c_int = libc::AT_EACCESS;
/// Bionic's `faccessat` refuses every flag, and libc names no `AT_EACCESS`
/// there. Android runs no setuid program, so a process's real and effective
/// IDs agree, and no flag asks the same question.
#[cfg(target_os = "android")]
const BY_EFFECTIVE_IDS: libc::c_int = 0;
