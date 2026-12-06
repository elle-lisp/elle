// audited: 2026-12-05
//! The FSEvents stream behind a macOS watcher, and the callback that writes
//! each event it delivers into the watcher's pipe as one record.
//!
//! docs/impl/io/watch.md

use super::fsevents as fse;
use std::ffi::CStr;
use std::os::raw::{c_char, c_void};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::io::{AsRawFd, OwnedFd};
use std::path::Path;
use std::sync::Arc;

/// A record's header: the event's flags, then the length of its path.
pub(super) const HEADER: usize = 8;

/// The pipe's write end. The stream holds a reference through its context,
/// so the descriptor outlives every callback the stream can still make.
pub(super) struct Sink {
    fd: OwnedFd,
}

impl Sink {
    pub(super) fn new(fd: OwnedFd) -> Arc<Sink> {
        Arc::new(Sink { fd })
    }

    /// Write one record whole. Fails once the read end is closed.
    fn write_all(&self, mut bytes: &[u8]) -> Result<(), ()> {
        while !bytes.is_empty() {
            let n = unsafe { libc::write(self.fd.as_raw_fd(), bytes.as_ptr().cast(), bytes.len()) };
            if n > 0 {
                bytes = &bytes[n as usize..];
            } else if std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
                return Err(());
            }
        }
        Ok(())
    }
}

extern "C" fn retain_sink(info: *const c_void) -> *const c_void {
    unsafe { Arc::increment_strong_count(info as *const Sink) };
    info
}

extern "C" fn release_sink(info: *const c_void) {
    unsafe { Arc::decrement_strong_count(info as *const Sink) };
}

/// Write each event as a record: flags (u32), path length (u32), path.
extern "C" fn on_events(
    _stream: fse::ConstFSEventStreamRef,
    info: *mut c_void,
    count: usize,
    paths: *mut c_void,
    flags: *const u32,
    _ids: *const fse::FSEventStreamEventId,
) {
    let sink = unsafe { &*(info as *const Sink) };
    let paths = paths as *const *const c_char;
    for i in 0..count {
        let flag = unsafe { *flags.add(i) };
        let path = unsafe { CStr::from_ptr(*paths.add(i)) }.to_bytes();
        let mut record = Vec::with_capacity(HEADER + path.len());
        record.extend_from_slice(&flag.to_le_bytes());
        record.extend_from_slice(&(path.len() as u32).to_le_bytes());
        record.extend_from_slice(path);
        if sink.write_all(&record).is_err() {
            return;
        }
    }
}

/// A running stream and its serial queue. Dropping it stops the stream.
pub(super) struct Stream {
    stream: fse::FSEventStreamRef,
    queue: fse::dispatch_queue_t,
}

impl Stream {
    /// Start a stream over PATHS that writes into SINK, from the event after
    /// SINCE.
    pub(super) fn start(paths: &[&Path], sink: &Arc<Sink>, since: u64) -> Result<Stream, String> {
        let paths = cf_paths(paths)?;
        let context = fse::FSEventStreamContext {
            version: 0,
            info: Arc::as_ptr(sink) as *mut c_void,
            retain: Some(retain_sink),
            release: Some(release_sink),
            copyDescription: None,
        };
        let flags = fse::kFSEventStreamCreateFlagFileEvents | fse::kFSEventStreamCreateFlagNoDefer;
        let stream = unsafe {
            let s = fse::FSEventStreamCreate(
                std::ptr::null(),
                on_events,
                &context,
                paths,
                since,
                0.0,
                flags,
            );
            fse::CFRelease(paths);
            s
        };
        if stream.is_null() {
            return Err("watch-add: FSEventStreamCreate failed".into());
        }
        let queue = unsafe { fse::dispatch_queue_create(c"elle.watch".as_ptr(), std::ptr::null()) };
        let started = Stream { stream, queue };
        unsafe { fse::FSEventStreamSetDispatchQueue(stream, queue) };
        if unsafe { fse::FSEventStreamStart(stream) } == 0 {
            return Err("watch-add: FSEventStreamStart failed".into());
        }
        Ok(started)
    }

    pub(super) fn latest_event_id(&self) -> u64 {
        unsafe { fse::FSEventStreamGetLatestEventId(self.stream) }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        unsafe {
            fse::FSEventStreamStop(self.stream);
            fse::FSEventStreamInvalidate(self.stream);
            fse::FSEventStreamRelease(self.stream);
            fse::dispatch_release(self.queue);
        }
    }
}

/// A CFArray of PATHS, which the caller releases.
fn cf_paths(paths: &[&Path]) -> Result<fse::CFArrayRef, String> {
    let mut strings = Vec::with_capacity(paths.len());
    for path in paths {
        let bytes = path.as_os_str().as_bytes();
        let s = unsafe {
            fse::CFStringCreateWithBytes(
                std::ptr::null(),
                bytes.as_ptr(),
                bytes.len() as fse::CFIndex,
                fse::kCFStringEncodingUTF8,
                0,
            )
        };
        if s.is_null() {
            strings.iter().for_each(|s| unsafe { fse::CFRelease(*s) });
            return Err(format!(
                "watch-add: path is not UTF-8: \"{}\"",
                path.display()
            ));
        }
        strings.push(s);
    }
    let array = unsafe {
        fse::CFArrayCreate(
            std::ptr::null(),
            strings.as_ptr(),
            strings.len() as fse::CFIndex,
            &fse::kCFTypeArrayCallBacks,
        )
    };
    strings.iter().for_each(|s| unsafe { fse::CFRelease(*s) });
    Ok(array)
}
