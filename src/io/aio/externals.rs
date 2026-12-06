// audited: 2026-12-05
//! The submissions that name an OS object the request carries or creates: a
//! watcher, a signal receiver, a file, a child.
//!
//! docs/impl/io/platforms.md
//! docs/impl/io/process.md

use super::*;
use crate::io::pending::FileStage;

impl AsyncBackend {
    /// Submit a watch-next operation: one read of the watcher's descriptor
    /// (docs/impl/io/watch.md).
    pub(super) fn submit_watch_next(&self, watcher_val: &Value) -> Result<SubmissionId, String> {
        use crate::io::watch::FsWatcher;

        let watcher = watcher_val
            .as_external::<FsWatcher>()
            .ok_or("watch-next: expected a watcher handle")?;
        let fd = watcher.raw_fd()?;

        self.submit_op(
            4096,
            |d| match &mut *d.platform {
                #[cfg(target_os = "linux")]
                PlatformBackend::Uring(ring) => crate::io::uring::submit_uring_watch_next(
                    ring,
                    d.id,
                    fd,
                    d.buffer_pool,
                    d.buffer,
                ),
                PlatformBackend::ThreadPool => {
                    // A watcher on a directory nothing touches waits forever,
                    // so the read carries a stop pipe. `fs/watch` names no
                    // deadline, so the stop is the whole bound.
                    let bounds = d.hub.bounds(d.id, Bound::NONE);
                    d.hub.submit(d.id, PoolOp::WatchRead { fd }, bounds)
                }
            },
            |buffer, ()| PendingOp::WatchNext {
                watcher: *watcher_val,
                buffer_handle: buffer,
            },
        )
    }

    /// Submit a sig-next operation. Reads from the signalfd / kqueue fd.
    /// The buffer holds several batched `signalfd_siginfo` structs (Linux) or
    /// several kevent result pairs (macOS).
    pub(super) fn submit_sig_next(&self, receiver_val: &Value) -> Result<SubmissionId, String> {
        use crate::io::sigfd::{posix_trace, SignalReceiver};

        let receiver = receiver_val
            .as_external::<SignalReceiver>()
            .ok_or("sig-next: expected a signal receiver handle")?;
        let fd = receiver.raw_fd()?;
        // The receiver's own instance trace cell — used for the diagnostic below
        // and carried into the threadpool `PoolOp` so the worker's blocking-read
        // `posix_trace` gates per-instance.
        let trace = receiver.trace();
        posix_trace(&trace, format_args!("submit_sig_next fd={}", fd));

        // signalfd_siginfo is 128 bytes on Linux; round up generously.
        self.submit_op(
            1024,
            |d| {
                match &mut *d.platform {
                    #[cfg(target_os = "linux")]
                    PlatformBackend::Uring(ring) => {
                        // One `IORING_OP_READ` on the signalfd, completing
                        // through the kernel's poll pipeline with no worker
                        // thread of ours. The arm below is reached only in a
                        // build without the `uring` feature, or where the ring
                        // would not open.
                        crate::io::uring::submit_uring_sig_next(
                            ring,
                            d.id,
                            fd,
                            d.buffer_pool,
                            d.buffer,
                        )?;
                    }
                    PlatformBackend::ThreadPool => {
                        // A signal that never arrives waits forever, so the
                        // read carries a stop pipe. `os/sig-watch` names no
                        // deadline, so the stop is the whole bound. Each arm
                        // opens its own, because a platform with no signal read
                        // at all must not open a pipe it will never hand over.
                        #[cfg(any(target_os = "linux", target_os = "android"))]
                        {
                            let bounds = d.hub.bounds(d.id, Bound::NONE);
                            d.hub
                                .submit(d.id, PoolOp::SigfdRead { fd, trace }, bounds)?;
                        }
                        #[cfg(target_os = "macos")]
                        {
                            let bounds = d.hub.bounds(d.id, Bound::NONE);
                            d.hub.submit(
                                d.id,
                                PoolOp::KqSigRead {
                                    fd,
                                    // The worker pthread_sigmask-unblocks these
                                    // so kqueue's EVFILT_SIGNAL has a thread the
                                    // kernel can pick as the delivery target —
                                    // see `event::kq_sig_read`.
                                    signals: receiver.signals(),
                                    trace,
                                },
                                bounds,
                            )?;
                        }
                        #[cfg(not(any(
                            target_os = "linux",
                            target_os = "android",
                            target_os = "macos"
                        )))]
                        {
                            let _ = (d.id, fd);
                            return Err("sig-next: not supported on this platform".into());
                        }
                    }
                }
                Ok(())
            },
            |buffer, ()| PendingOp::SigNext {
                receiver: *receiver_val,
                buffer_handle: buffer,
            },
        )
    }

    /// Submit a file open operation. Open creates the port its completion
    /// fills, so `port` arrives pre-allocated rather than in `request.port`.
    ///
    /// The ring runs it as `IORING_OP_OPENAT`, and the pool on a worker that
    /// asks without parking (docs/impl/io/platforms.md). Both add `O_NONBLOCK`
    /// to the open and clear it on the descriptor, so a request that asks for
    /// the flag itself is refused: neither could tell its flag from their own.
    pub(super) fn submit_open(
        &self,
        path: &str,
        flags: i32,
        mode: u32,
        bound: Bound,
        port: Value,
    ) -> Result<SubmissionId, String> {
        let c_path = std::ffi::CString::new(path)
            .map_err(|_| format!("port/open: path contains null byte: {}", path))?;
        if flags & libc::O_NONBLOCK != 0 {
            return Err(format!(
                "port/open: {}: O_NONBLOCK is not an open mode",
                path
            ));
        }

        self.submit_op(
            0,
            |d| match &mut *d.platform {
                #[cfg(target_os = "linux")]
                PlatformBackend::Uring(ring) => crate::io::uring::submit_uring_open(
                    ring,
                    d.id,
                    &c_path,
                    flags,
                    mode,
                    bound.next_wait(),
                    d.buffer_pool,
                    d.buffer,
                ),
                PlatformBackend::ThreadPool => {
                    let bounds = d.hub.bounds(d.id, bound);
                    d.hub.submit(
                        d.id,
                        PoolOp::Open {
                            path: c_path,
                            flags,
                            mode,
                        },
                        bounds,
                    )
                }
            },
            |buffer, ()| PendingOp::Open {
                path: path.to_string(),
                buffer_handle: buffer,
                port,
                bound,
            },
        )
    }

    /// Submit an operation on a file named by its path.
    ///
    /// The ring runs it as its own opcodes when its kernel takes them, and a
    /// pool worker runs a walk and anything else (docs/impl/io/platforms.md).
    /// On the pool, `FileOp::bounds` declares what the operation may wait on.
    pub(super) fn submit_file(&self, op: &FileOp) -> Result<SubmissionId, String> {
        let path = op.path();
        if path.contains('\0') {
            return Err(format!(
                "{}: path contains null byte: {}",
                op.kind().primitive(),
                path
            ));
        }

        self.submit_op(
            0,
            |d| {
                #[cfg(target_os = "linux")]
                if let PlatformBackend::Uring(ring) = &mut *d.platform {
                    if ring.takes(op) {
                        return crate::io::uring::submit_uring_file(
                            ring,
                            d.id,
                            op,
                            d.buffer_pool,
                            d.buffer,
                        );
                    }
                }
                let bounds = op.bounds(d.hub, d.id);
                d.hub.submit(d.id, PoolOp::File(op.clone()), bounds)?;
                Ok(FileStage::Whole)
            },
            |buffer, stage| PendingOp::file(op.kind(), path, buffer, stage),
        )
    }

    /// Start a subprocess. The child is spawned in this call, so the result is
    /// ready before it returns: no CQE will arrive, and there is no pending
    /// entry and no buffer for a kernel write to land in.
    pub(super) fn submit_spawn(
        &self,
        req: &SpawnRequest,
        origin_heap: *mut crate::value::fiberheap::FiberHeap,
    ) -> Result<SubmissionId, String> {
        // Build the spawn result on the requesting fiber's heap (`origin_heap`),
        // so there are no cross-heap references. The requesting fiber receives
        // this value via fiber/resume, and the heap that built it is the heap
        // that manages its lifetime. Built before the backend is borrowed, so
        // the spawn cannot re-enter it.
        let mut birth = crate::io::Birthplace::on(origin_heap);
        let result = req.spawn_to_subprocess(&mut birth);

        let mut inner = self.inner.borrow_mut();
        let id = inner.mint_id();
        inner
            .completions
            .push_back(Completion::new(id, birth, result));
        Ok(id)
    }

    /// Wait for a subprocess to exit.
    ///
    /// The dispatch decides whether the entry carries a `siginfo_t`. io_uring's
    /// `IORING_OP_WAITID` needs one for the kernel to fill, while the pool
    /// worker reaps with `wait4(2)` and reports the code, so its entry holds
    /// null.
    pub(super) fn submit_process_wait(&self, handle_val: &Value) -> Result<SubmissionId, String> {
        let handle = handle_val
            .as_external::<ProcessHandle>()
            .ok_or_else(|| "io/submit: ProcessWait requires a subprocess".to_string())?;

        // Fast path: this process is already holding the child's status, so
        // there is nothing left to reap. Push an immediate completion and file
        // no pending entry (docs/impl/io/process.md): the status is here whether the
        // wait that took it was read or cancelled.
        if let Some(code) = handle.exit().status() {
            let mut inner = self.inner.borrow_mut();
            let id = inner.mint_id();
            let birth = crate::io::Birthplace::on(inner.origin_heap);
            inner
                .completions
                .push_back(Completion::ok(id, birth, Value::int(code as i64)));
            return Ok(id);
        }

        let pid = handle.pid();
        let exit = handle.exit().clone();
        // The dispatch takes its own clone rather than borrowing `exit`, which
        // the pending entry below moves.
        let pool_exit = exit.clone();
        self.submit_op(
            0,
            |d| match &mut *d.platform {
                #[cfg(target_os = "linux")]
                PlatformBackend::Uring(ring) => {
                    // The kernel fills this on child exit, so it must outlive the
                    // SQE — `PendingOp::ProcessWait` owns it until the CQE arrives,
                    // and completion processing reclaims it.
                    // SAFETY: zeroed() is valid for siginfo_t (all-zero is a valid
                    // initialized state).
                    let siginfo: *mut libc::siginfo_t =
                        Box::into_raw(unsafe { Box::new(std::mem::zeroed()) });
                    match crate::io::uring::submit_uring_process_wait(ring, d.id, pid, siginfo) {
                        Ok(()) => Ok(siginfo),
                        Err(e) => {
                            // SAFETY: we own siginfo, allocated just above, and no
                            // pending entry will be filed to hand it on.
                            unsafe { drop(Box::from_raw(siginfo)) };
                            Err(e)
                        }
                    }
                }
                PlatformBackend::ThreadPool => {
                    // A child that never exits waits forever, so the wait
                    // carries a stop pipe. `subprocess/wait` names no deadline,
                    // so the stop is the whole bound.
                    let bounds = d.hub.bounds(d.id, Bound::NONE);
                    d.hub.submit(
                        d.id,
                        PoolOp::ProcessWait {
                            pid,
                            exit: pool_exit,
                        },
                        bounds,
                    )?;
                    Ok(std::ptr::null_mut())
                }
            },
            |buffer, siginfo| PendingOp::ProcessWait {
                buffer_handle: buffer,
                handle_val: *handle_val,
                siginfo,
                exit,
            },
        )
    }
}
