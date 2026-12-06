// audited: 2026-12-05
//! The filesystem watcher's events, and the platform arm that hears them:
//! inotify on Linux, an FSEvents stream on macOS.
//!
//! docs/impl/io/watch.md

use std::path::PathBuf;

/// A filesystem event a watcher reports.
#[derive(Debug, Clone)]
pub(crate) struct WatchEvent {
    pub kind: WatchEventKind,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum WatchEventKind {
    Create,
    Modify,
    Remove,
    Rename,
}

impl WatchEventKind {
    pub fn as_keyword(&self) -> &'static str {
        match self {
            WatchEventKind::Create => "create",
            WatchEventKind::Modify => "modify",
            WatchEventKind::Remove => "remove",
            WatchEventKind::Rename => "rename",
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod linux;
#[cfg(any(target_os = "linux", target_os = "android"))]
pub(crate) use linux::FsWatcher;

#[cfg(target_os = "macos")]
mod fsevents;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod stream;
#[cfg(target_os = "macos")]
pub(crate) use macos::FsWatcher;
