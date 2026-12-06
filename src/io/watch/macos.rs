// audited: 2026-12-05
//! The macOS watcher: one FSEvents stream writes each event into a pipe, and
//! the backend reads the pipe as it reads inotify on Linux.
//!
//! docs/impl/io/watch.md

use super::fsevents as fse;
use super::stream::{Sink, Stream, HEADER};
use super::{WatchEvent, WatchEventKind};
use std::cell::RefCell;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::io::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A watched path, and whether a change below its own entries counts.
struct Root {
    path: PathBuf,
    recursive: bool,
}

impl Root {
    fn reports(&self, path: &Path) -> bool {
        path == self.path
            || if self.recursive {
                path.starts_with(&self.path)
            } else {
                path.parent() == Some(self.path.as_path())
            }
    }
}

fn kind_of(flags: u32) -> WatchEventKind {
    if flags & fse::kFSEventStreamEventFlagItemRemoved != 0 {
        WatchEventKind::Remove
    } else if flags & fse::kFSEventStreamEventFlagItemRenamed != 0 {
        WatchEventKind::Rename
    } else if flags & fse::kFSEventStreamEventFlagItemCreated != 0 {
        WatchEventKind::Create
    } else {
        WatchEventKind::Modify
    }
}

pub(crate) struct FsWatcher {
    inner: RefCell<FsWatcherInner>,
}

struct FsWatcherInner {
    /// The pipe's read end, which `watch-next` reads. `None` once closed.
    read: Option<OwnedFd>,
    sink: Option<Arc<Sink>>,
    roots: Vec<Root>,
    /// `None` while no path is watched.
    stream: Option<Stream>,
    /// The bytes of a record that the last read ended inside.
    partial: Vec<u8>,
}

impl FsWatcher {
    pub fn new() -> Result<Self, String> {
        let mut fds = [0 as RawFd; 2];
        if unsafe { libc::pipe(fds.as_mut_ptr()) } < 0 {
            return Err(crate::io::os_error("watch: pipe failed"));
        }
        // SAFETY: two fresh descriptors this call owns.
        let (read, write) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
        unsafe {
            libc::fcntl(read.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(write.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(write.as_raw_fd(), fse::F_SETNOSIGPIPE, 1);
        }
        Ok(FsWatcher {
            inner: RefCell::new(FsWatcherInner {
                read: Some(read),
                sink: Some(Sink::new(write)),
                roots: Vec::new(),
                stream: None,
                partial: Vec::new(),
            }),
        })
    }

    pub fn add(&self, path: &str, recursive: bool) -> Result<(), String> {
        let path = Path::new(path)
            .canonicalize()
            .map_err(|e| format!("watch-add: cannot resolve \"{}\": {}", path, e))?;
        let mut inner = self.inner.borrow_mut();
        if inner.read.is_none() {
            return Err("watch-add: watcher is closed".into());
        }
        inner.roots.retain(|r| r.path != path);
        inner.roots.push(Root { path, recursive });
        inner.restart()
    }

    pub fn remove(&self, path: &str) -> Result<(), String> {
        let path = Path::new(path)
            .canonicalize()
            .map_err(|e| format!("watch-remove: cannot resolve \"{}\": {}", path, e))?;
        let mut inner = self.inner.borrow_mut();
        if inner.read.is_none() {
            return Err("watch-remove: watcher is closed".into());
        }
        let before = inner.roots.len();
        inner.roots.retain(|r| r.path != path);
        if inner.roots.len() == before {
            return Err(format!("watch-remove: not watched: \"{}\"", path.display()));
        }
        inner.restart()
    }

    pub fn raw_fd(&self) -> Result<RawFd, String> {
        match &self.inner.borrow().read {
            Some(fd) => Ok(fd.as_raw_fd()),
            None => Err("watcher is closed".into()),
        }
    }

    pub fn close(&self) {
        let mut inner = self.inner.borrow_mut();
        // The read end goes first, so a callback blocked on a full pipe
        // returns with EPIPE before the stream is stopped.
        inner.read = None;
        inner.stream = None;
        inner.sink = None;
        inner.roots.clear();
        inner.partial.clear();
    }

    /// Parse the records in BUF, after any partial record the last read
    /// left, and keep the bytes of a record BUF ends inside.
    pub fn parse_events(&self, buf: &[u8]) -> Vec<WatchEvent> {
        let mut inner = self.inner.borrow_mut();
        let mut data = std::mem::take(&mut inner.partial);
        data.extend_from_slice(buf);
        let mut events = Vec::new();
        let mut at = 0;
        while data.len() - at >= HEADER {
            let flags = u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
            let len = u32::from_le_bytes(data[at + 4..at + 8].try_into().unwrap()) as usize;
            if data.len() - at - HEADER < len {
                break;
            }
            let path = PathBuf::from(OsStr::from_bytes(&data[at + HEADER..at + HEADER + len]));
            at += HEADER + len;
            if flags & fse::kFSEventStreamEventFlagHistoryDone != 0 {
                continue;
            }
            if inner.roots.iter().any(|r| r.reports(&path)) {
                events.push(WatchEvent {
                    kind: kind_of(flags),
                    path,
                });
            }
        }
        inner.partial = data.split_off(at);
        events
    }
}

impl FsWatcherInner {
    /// Replace the stream with one over the current roots. It starts from the
    /// last event the old stream delivered, so the history covers the gap.
    fn restart(&mut self) -> Result<(), String> {
        let since = self
            .stream
            .take()
            .map_or(fse::kFSEventStreamEventIdSinceNow, |s| s.latest_event_id());
        if self.roots.is_empty() {
            return Ok(());
        }
        let sink = self.sink.as_ref().ok_or("watcher is closed")?;
        let paths: Vec<&Path> = self.roots.iter().map(|r| r.path.as_path()).collect();
        self.stream = Some(Stream::start(&paths, sink, since)?);
        Ok(())
    }
}

impl std::fmt::Debug for FsWatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner = self.inner.borrow();
        write!(
            f,
            "FsWatcher(fd={:?}, paths={}, closed={})",
            inner.read.as_ref().map(|fd| fd.as_raw_fd()),
            inner.roots.len(),
            inner.read.is_none()
        )
    }
}
