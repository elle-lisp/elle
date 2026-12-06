// audited: 2026-12-05
//! The CoreServices, CoreFoundation and libdispatch calls the macOS watcher
//! makes, declared as their C headers state them.
//!
//! docs/impl/io/watch.md

#![allow(non_camel_case_types, non_upper_case_globals, non_snake_case)]

use std::os::raw::{c_char, c_void};

pub(super) type CFIndex = isize;
pub(super) type CFAllocatorRef = *const c_void;
pub(super) type CFStringRef = *const c_void;
pub(super) type CFArrayRef = *const c_void;
pub(super) type FSEventStreamRef = *mut c_void;
pub(super) type ConstFSEventStreamRef = *const c_void;
pub(super) type FSEventStreamEventId = u64;
pub(super) type dispatch_queue_t = *mut c_void;

pub(super) const kFSEventStreamEventIdSinceNow: FSEventStreamEventId = u64::MAX;
pub(super) const kFSEventStreamCreateFlagNoDefer: u32 = 0x0000_0002;
pub(super) const kFSEventStreamCreateFlagFileEvents: u32 = 0x0000_0010;
pub(super) const kFSEventStreamEventFlagHistoryDone: u32 = 0x0000_0010;
pub(super) const kFSEventStreamEventFlagItemCreated: u32 = 0x0000_0100;
pub(super) const kFSEventStreamEventFlagItemRemoved: u32 = 0x0000_0200;
pub(super) const kFSEventStreamEventFlagItemRenamed: u32 = 0x0000_0800;
pub(super) const kCFStringEncodingUTF8: u32 = 0x0800_0100;
/// `<sys/fcntl.h>`: a write to a pipe with no reader fails with EPIPE and
/// raises no SIGPIPE.
pub(super) const F_SETNOSIGPIPE: std::os::raw::c_int = 73;

/// The stream's callback. Without `kFSEventStreamCreateFlagUseCFTypes`,
/// `eventPaths` is a C array of NUL-terminated UTF-8 paths.
pub(super) type FSEventStreamCallback = extern "C" fn(
    streamRef: ConstFSEventStreamRef,
    clientCallBackInfo: *mut c_void,
    numEvents: usize,
    eventPaths: *mut c_void,
    eventFlags: *const u32,
    eventIds: *const FSEventStreamEventId,
);

#[repr(C)]
pub(super) struct FSEventStreamContext {
    pub version: CFIndex,
    pub info: *mut c_void,
    pub retain: Option<extern "C" fn(info: *const c_void) -> *const c_void>,
    pub release: Option<extern "C" fn(info: *const c_void)>,
    pub copyDescription: Option<extern "C" fn(info: *const c_void) -> CFStringRef>,
}

/// Only its address is taken: `kCFTypeArrayCallBacks` is CoreFoundation's.
#[repr(C)]
pub(super) struct CFArrayCallBacks {
    version: CFIndex,
    retain: *const c_void,
    release: *const c_void,
    copyDescription: *const c_void,
    equal: *const c_void,
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    pub(super) static kCFTypeArrayCallBacks: CFArrayCallBacks;
    pub(super) fn CFStringCreateWithBytes(
        alloc: CFAllocatorRef,
        bytes: *const u8,
        numBytes: CFIndex,
        encoding: u32,
        isExternalRepresentation: u8,
    ) -> CFStringRef;
    pub(super) fn CFArrayCreate(
        alloc: CFAllocatorRef,
        values: *const *const c_void,
        numValues: CFIndex,
        callBacks: *const CFArrayCallBacks,
    ) -> CFArrayRef;
    pub(super) fn CFRelease(cf: *const c_void);
}

#[link(name = "CoreServices", kind = "framework")]
extern "C" {
    pub(super) fn FSEventStreamCreate(
        allocator: CFAllocatorRef,
        callback: FSEventStreamCallback,
        context: *const FSEventStreamContext,
        pathsToWatch: CFArrayRef,
        sinceWhen: FSEventStreamEventId,
        latency: f64,
        flags: u32,
    ) -> FSEventStreamRef;
    pub(super) fn FSEventStreamSetDispatchQueue(stream: FSEventStreamRef, q: dispatch_queue_t);
    pub(super) fn FSEventStreamStart(stream: FSEventStreamRef) -> u8;
    pub(super) fn FSEventStreamStop(stream: FSEventStreamRef);
    pub(super) fn FSEventStreamInvalidate(stream: FSEventStreamRef);
    pub(super) fn FSEventStreamRelease(stream: FSEventStreamRef);
    pub(super) fn FSEventStreamGetLatestEventId(
        stream: ConstFSEventStreamRef,
    ) -> FSEventStreamEventId;
}

// libdispatch is part of libSystem, which every macOS binary links.
extern "C" {
    pub(super) fn dispatch_queue_create(
        label: *const c_char,
        attr: *const c_void,
    ) -> dispatch_queue_t;
    pub(super) fn dispatch_release(object: *mut c_void);
}
