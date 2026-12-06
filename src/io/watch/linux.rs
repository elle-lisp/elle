// audited: 2026-12-05
//! The Linux watcher: an inotify instance, with a watch on each directory a
//! recursive `watch-add` reaches.
//!
//! docs/impl/io/watch.md

use super::{WatchEvent, WatchEventKind};
use std::cell::RefCell;
use std::collections::HashMap;
use std::os::unix::io::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};

pub(crate) struct FsWatcher {
    inner: RefCell<FsWatcherInner>,
}

struct FsWatcherInner {
    /// The inotify fd. `None` once the watcher is closed; the `OwnedFd`
    /// closes the descriptor on drop, so there is no manual `close`
    /// call and no risk of a double-close. (`wd_*` hold inotify *watch
    /// descriptors*, not file descriptors — removed via `inotify_rm_watch`.)
    fd: Option<OwnedFd>,
    wd_to_path: HashMap<i32, PathBuf>,
    path_to_wd: HashMap<PathBuf, i32>,
}

impl FsWatcher {
    pub fn new() -> Result<Self, String> {
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
        if fd < 0 {
            return Err(crate::io::os_error("inotify_init1 failed"));
        }
        Ok(FsWatcher {
            inner: RefCell::new(FsWatcherInner {
                // SAFETY: fresh inotify fd we own.
                fd: Some(unsafe { OwnedFd::from_raw_fd(fd) }),
                wd_to_path: HashMap::new(),
                path_to_wd: HashMap::new(),
            }),
        })
    }

    pub fn add(&self, path: &str, recursive: bool) -> Result<(), String> {
        let path = Path::new(path)
            .canonicalize()
            .map_err(|e| format!("watch-add: cannot resolve \"{}\": {}", path, e))?;
        self.add_single(&path)?;
        if recursive && path.is_dir() {
            self.add_recursive(&path)?;
        }
        Ok(())
    }

    fn add_single(&self, path: &Path) -> Result<(), String> {
        let mut inner = self.inner.borrow_mut();
        let watch_fd = match &inner.fd {
            Some(fd) => fd.as_raw_fd(),
            None => return Err("watch-add: watcher is closed".into()),
        };
        let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes())
            .map_err(|_| "watch-add: path contains null byte".to_string())?;
        let mask = libc::IN_MODIFY
            | libc::IN_CREATE
            | libc::IN_DELETE
            | libc::IN_MOVED_FROM
            | libc::IN_MOVED_TO;
        let wd = unsafe { libc::inotify_add_watch(watch_fd, c_path.as_ptr(), mask) };
        if wd < 0 {
            return Err(crate::io::os_error(&format!(
                "watch-add: failed for \"{}\"",
                path.display()
            )));
        }
        inner.wd_to_path.insert(wd, path.to_path_buf());
        inner.path_to_wd.insert(path.to_path_buf(), wd);
        Ok(())
    }

    fn add_recursive(&self, dir: &Path) -> Result<(), String> {
        let entries = std::fs::read_dir(dir)
            .map_err(|e| format!("watch-add: cannot read \"{}\": {}", dir.display(), e))?;
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                self.add_single(&p)?;
                self.add_recursive(&p)?;
            }
        }
        Ok(())
    }

    pub fn remove(&self, path: &str) -> Result<(), String> {
        let path = Path::new(path)
            .canonicalize()
            .map_err(|e| format!("watch-remove: cannot resolve \"{}\": {}", path, e))?;
        let mut inner = self.inner.borrow_mut();
        let watch_fd = match &inner.fd {
            Some(fd) => fd.as_raw_fd(),
            None => return Err("watch-remove: watcher is closed".into()),
        };
        let wd = inner
            .path_to_wd
            .remove(&path)
            .ok_or_else(|| format!("watch-remove: not watched: \"{}\"", path.display()))?;
        inner.wd_to_path.remove(&wd);
        unsafe { libc::inotify_rm_watch(watch_fd, wd as _) };
        Ok(())
    }

    pub fn raw_fd(&self) -> Result<RawFd, String> {
        let inner = self.inner.borrow();
        match &inner.fd {
            Some(fd) => Ok(fd.as_raw_fd()),
            None => Err("watcher is closed".into()),
        }
    }

    pub fn close(&self) {
        let mut inner = self.inner.borrow_mut();
        // Dropping the OwnedFd closes the inotify descriptor.
        if inner.fd.take().is_some() {
            inner.wd_to_path.clear();
            inner.path_to_wd.clear();
        }
    }

    pub fn parse_events(&self, buf: &[u8]) -> Vec<WatchEvent> {
        let inner = self.inner.borrow();
        let mut events = Vec::new();
        let mut offset = 0;
        let event_size = std::mem::size_of::<libc::inotify_event>();

        while offset + event_size <= buf.len() {
            let raw = unsafe { &*(buf.as_ptr().add(offset) as *const libc::inotify_event) };
            let name_len = raw.len as usize;
            if offset + event_size + name_len > buf.len() {
                break;
            }

            let kind = if raw.mask & libc::IN_CREATE != 0 {
                WatchEventKind::Create
            } else if raw.mask & libc::IN_MODIFY != 0 {
                WatchEventKind::Modify
            } else if raw.mask & libc::IN_DELETE != 0 {
                WatchEventKind::Remove
            } else if raw.mask & (libc::IN_MOVED_FROM | libc::IN_MOVED_TO) != 0 {
                WatchEventKind::Rename
            } else {
                offset += event_size + name_len;
                continue;
            };

            let base_path = inner.wd_to_path.get(&raw.wd).cloned().unwrap_or_default();
            let file_name = if name_len > 0 {
                let name_bytes = &buf[offset + event_size..offset + event_size + name_len];
                let end = name_bytes.iter().position(|&b| b == 0).unwrap_or(name_len);
                String::from_utf8_lossy(&name_bytes[..end]).to_string()
            } else {
                String::new()
            };

            let path = if file_name.is_empty() {
                base_path
            } else {
                base_path.join(&file_name)
            };

            events.push(WatchEvent { kind, path });
            offset += event_size + name_len;
        }
        events
    }
}

// No explicit Drop: the `Option<OwnedFd>` field closes the inotify
// descriptor when the FsWatcher is dropped.

impl std::fmt::Debug for FsWatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner = self.inner.borrow();
        write!(
            f,
            "FsWatcher(fd={:?}, paths={}, closed={})",
            inner.fd.as_ref().map(|fd| fd.as_raw_fd()),
            inner.path_to_wd.len(),
            inner.fd.is_none()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::FsWatcher;

    /// The inotify fd is live until `close`, gone after, and `close`
    /// is idempotent — the `Option<OwnedFd>` must never double-close.
    #[test]
    fn fd_lifecycle_across_close_is_safe() {
        let w = FsWatcher::new().expect("inotify_init1");
        assert!(w.raw_fd().expect("open watcher has an fd") >= 0);

        // Exercise the watch-descriptor maps with a real path.
        let dir = std::env::temp_dir();
        let dir = dir.to_str().unwrap();
        w.add(dir, false).expect("watch temp dir");
        w.remove(dir).expect("unwatch temp dir");

        // close drops the OwnedFd → raw_fd now reports closed.
        w.close();
        assert!(w.raw_fd().is_err(), "closed watcher exposes no fd");
        // Idempotent: a second close must not double-close / panic.
        w.close();
        // Operations after close are rejected, not UB on a stale fd.
        assert!(w.add(dir, false).is_err());
    }
}
