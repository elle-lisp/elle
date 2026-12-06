//! audited: 2026-12-05
//! Mock I/O backend for testing and benchmarking.
//!
//! docs/impl/io/overview.md
//!
//! Fulfills `IoRequest`s from in-memory state. No OS resources needed.
//! Completions resolve after a configurable latency (zero by default).

use crate::io::pending::Unread;
use crate::io::request::{IoOp, IoRequest, PortOp};
use crate::io::{Completion, SubmissionId};
use crate::value::Value;

use std::cell::RefCell;
use std::collections::BinaryHeap;
use std::time::{Duration, Instant};

/// In-memory I/O backend with configurable latency.
///
/// - `set_latency(dur)` — completions become available after `dur`
/// - `seed_read(data)` — pre-seed data for ReadLine/Read/ReadExact/ReadAll
/// - `inject_error(errno)` — make the next operation fail
/// - `take_log()` — retrieve and clear the operation log
pub(crate) struct MockBackend {
    inner: RefCell<MockInner>,
}

struct MockInner {
    next_id: u64,
    latency: Duration,
    pending: BinaryHeap<Pending>,
    read_data: Vec<Vec<u8>>,
    read_cursor: usize,
    error_queue: Vec<i32>,
    error_cursor: usize,
    log: Vec<String>,
}

/// A completion that becomes available at `deadline`.
struct Pending {
    deadline: Instant,
    completion: Completion,
    /// The heap the submission's results are born on, where a cancel builds
    /// the answer that replaces this completion.
    heap: *mut crate::value::fiberheap::FiberHeap,
}

impl Pending {
    fn new(
        deadline: Instant,
        completion: Completion,
        heap: *mut crate::value::fiberheap::FiberHeap,
    ) -> Pending {
        Pending {
            deadline,
            completion,
            heap,
        }
    }
}

// BinaryHeap is a max-heap; we want earliest deadline first.
impl Eq for Pending {}
impl PartialEq for Pending {
    fn eq(&self, other: &Self) -> bool {
        self.deadline == other.deadline
    }
}
impl Ord for Pending {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.deadline.cmp(&self.deadline) // reversed for min-heap
    }
}
impl PartialOrd for Pending {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl MockInner {
    /// Mint the next unique, monotonically increasing submission id.
    fn mint_id(&mut self) -> SubmissionId {
        let id = SubmissionId::from_raw(self.next_id);
        self.next_id += 1;
        id
    }
}

impl MockBackend {
    pub(crate) fn new() -> Self {
        MockBackend {
            inner: RefCell::new(MockInner {
                next_id: 1,
                latency: Duration::ZERO,
                pending: BinaryHeap::new(),
                read_data: Vec::new(),
                read_cursor: 0,
                error_queue: Vec::new(),
                error_cursor: 0,
                log: Vec::new(),
            }),
        }
    }

    /// Set the latency for future completions.
    #[allow(dead_code)]
    pub(crate) fn set_latency(&self, latency: Duration) {
        self.inner.borrow_mut().latency = latency;
    }

    /// Pre-seed read data. Each call adds one chunk that will be returned
    /// by the next ReadLine/Read/ReadExact/ReadAll operation.
    #[allow(dead_code)]
    pub(crate) fn seed_read(&self, data: Vec<u8>) {
        self.inner.borrow_mut().read_data.push(data);
    }

    /// Queue an error. The next operation will fail with the given errno.
    #[allow(dead_code)]
    pub(crate) fn inject_error(&self, errno: i32) {
        self.inner.borrow_mut().error_queue.push(errno);
    }

    /// Take the call log (clears it).
    #[allow(dead_code)]
    pub(crate) fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut self.inner.borrow_mut().log)
    }
}

impl crate::io::IoBackend for MockBackend {
    fn submit(
        &self,
        request: &IoRequest,
        submitter: crate::io::pending::Submitter,
    ) -> Result<SubmissionId, String> {
        // The mock completes inline and files no pending entry, so it has no
        // operands to hold and no fiber to ask about — only the heap its
        // results are born on.
        let heap = submitter.heap();
        let mut birth = crate::io::Birthplace::on(heap);
        let mut inner = self.inner.borrow_mut();
        let id = inner.mint_id();

        let op_name = match &request.op {
            IoOp::Port(PortOp::ReadLine { .. }) => "read-line",
            IoOp::Port(PortOp::Read { .. }) => "read",
            IoOp::Port(PortOp::ReadExact { .. }) => "read-exact",
            IoOp::Port(PortOp::ReadAll) => "read-all",
            IoOp::Port(PortOp::Write { .. }) => "write",
            IoOp::Port(PortOp::Flush) => "flush",
            IoOp::Port(PortOp::Accept { .. }) => "accept",
            IoOp::Port(PortOp::SendTo { .. }) => "send-to",
            IoOp::Port(PortOp::RecvFrom { .. }) => "recv-from",
            IoOp::Port(PortOp::Shutdown { .. }) => "shutdown",
            IoOp::Connect { .. } => "connect",
            IoOp::Sleep { .. } => "sleep",
            IoOp::Spawn(_) => "spawn",
            IoOp::ProcessWait => "process-wait",
            IoOp::Open { .. } => "open",
            IoOp::File(_) => "file",
            IoOp::Seek { .. } => "seek",
            IoOp::Tell => "tell",
            IoOp::Resolve { .. } => "resolve",
            IoOp::WatchNext => "watch-next",
            IoOp::SigNext => "sig-next",
            IoOp::Close => "close",
            IoOp::TtyReset => "tty-reset",
            IoOp::PollFd { .. } => "poll-fd",
            IoOp::ChanSelectPark(_) => "chan-select-park",
        };
        inner.log.push(op_name.to_string());

        // Check for injected error
        let result = if inner.error_cursor < inner.error_queue.len() {
            let errno = inner.error_queue[inner.error_cursor];
            inner.error_cursor += 1;
            Err(birth.error("io-error", format!("mock error: errno {}", errno)))
        } else {
            match &request.op {
                IoOp::Port(op) => match op {
                    PortOp::ReadLine { .. }
                    | PortOp::Read { .. }
                    | PortOp::ReadExact { .. }
                    | PortOp::ReadAll => {
                        if inner.read_cursor < inner.read_data.len() {
                            let data = inner.read_data[inner.read_cursor].clone();
                            inner.read_cursor += 1;
                            if data.is_empty() {
                                Ok(Value::NIL) // EOF
                            } else {
                                Ok(birth
                                    .alloc()
                                    .string(String::from_utf8_lossy(&data).as_ref()))
                            }
                        } else {
                            Ok(Value::NIL) // EOF — no data seeded
                        }
                    }
                    PortOp::Write { data } => {
                        let len = data.len();
                        Ok(Value::int(len as i64))
                    }
                    PortOp::Flush | PortOp::Shutdown { .. } => Ok(Value::NIL),
                    PortOp::Accept { .. } => {
                        Err(birth.error("io-error", "mock: accept not supported"))
                    }
                    PortOp::SendTo { data, .. } => {
                        let len = data
                            .with_string(|s| s.len())
                            .or_else(|| data.as_bytes().map(|b| b.len()))
                            .unwrap_or(0);
                        Ok(Value::int(len as i64))
                    }
                    PortOp::RecvFrom { result, .. } => {
                        if inner.read_cursor < inner.read_data.len() {
                            let payload = inner.read_data[inner.read_cursor].clone();
                            inner.read_cursor += 1;
                            // Fill the pre-allocated result struct (born on the
                            // requesting fiber's heap) in place — same discipline as
                            // the real backends, no fresh allocation here.
                            use crate::io::request::{
                                bytes_to_string_in_place, set_struct_field_in_place,
                                truncate_buffer, writeable_buffer_ptr,
                            };
                            use crate::value::heap::TableKey;
                            let struct_ref =
                                result.as_struct().expect("recv result must be a struct");
                            let data_buf = crate::value::sorted_struct_get(
                                struct_ref,
                                &TableKey::keyword("data"),
                            )
                            .copied()
                            .expect("recv result must have :data");
                            let addr_buf = crate::value::sorted_struct_get(
                                struct_ref,
                                &TableKey::keyword("addr"),
                            )
                            .copied()
                            .expect("recv result must have :addr");
                            unsafe {
                                let (dst, cap) = writeable_buffer_ptr(&data_buf);
                                let n = payload.len().min(cap);
                                std::ptr::copy_nonoverlapping(payload.as_ptr(), dst, n);
                                truncate_buffer(&data_buf, n);

                                let abytes = b"127.0.0.1";
                                let (dst, cap) = writeable_buffer_ptr(&addr_buf);
                                let n2 = abytes.len().min(cap);
                                std::ptr::copy_nonoverlapping(abytes.as_ptr(), dst, n2);
                                truncate_buffer(&addr_buf, n2);
                                let addr_val = bytes_to_string_in_place(addr_buf, &mut birth)
                                    .unwrap_or(addr_buf);
                                set_struct_field_in_place(
                                    result,
                                    &TableKey::keyword("addr"),
                                    addr_val,
                                );
                                // :port stays 0 (mock).
                            }
                            Ok(*result)
                        } else {
                            Ok(Value::NIL)
                        }
                    }
                },
                IoOp::Sleep { duration } => {
                    // Sleep honors its own duration as latency override
                    let deadline = Instant::now() + *duration;
                    let done = Completion::ok(id, birth, Value::NIL);
                    inner.pending.push(Pending::new(deadline, done, heap));
                    return Ok(id);
                }
                IoOp::Connect { .. } => Err(birth.error("io-error", "mock: connect not supported")),
                IoOp::Spawn(_) | IoOp::ProcessWait => {
                    Err(birth.error("io-error", "mock: subprocess ops not supported"))
                }
                IoOp::Open { .. } => Err(birth.error("io-error", "mock: open not supported")),
                IoOp::File(_) => Err(birth.error("io-error", "mock: file ops not supported")),
                IoOp::Seek { .. } | IoOp::Tell => {
                    Err(birth.error("io-error", "mock: seek/tell not supported"))
                }
                IoOp::Resolve { .. } => Err(birth.error("io-error", "mock: resolve not supported")),
                IoOp::WatchNext => Err(birth.error("io-error", "mock: watch not supported")),
                IoOp::SigNext => Err(birth.error("io-error", "mock: sig-next not supported")),
                IoOp::PollFd { .. } => Err(birth.error("io-error", "mock: poll-fd not supported")),
                IoOp::ChanSelectPark(_) => {
                    Err(birth.error("io-error", "mock: chan/wait-ready not supported"))
                }
                // Close and a reset complete synchronously in submit, and the
                // mock owns no terminal to reset.
                IoOp::Close | IoOp::TtyReset => Ok(Value::NIL),
            }
        };

        let deadline = Instant::now() + inner.latency;
        let done = Completion::new(id, birth, result);
        inner.pending.push(Pending::new(deadline, done, heap));
        Ok(id)
    }

    fn poll(&self) -> Vec<Completion> {
        let mut inner = self.inner.borrow_mut();
        let now = Instant::now();
        let mut ready = Vec::new();
        while let Some(top) = inner.pending.peek() {
            if top.deadline <= now {
                ready.push(inner.pending.pop().unwrap().completion);
            } else {
                break;
            }
        }
        ready
    }

    fn wait(&self, timeout: Option<Duration>) -> Result<Vec<Completion>, String> {
        // Fast path: check for already-ready completions
        let ready = self.poll();
        if !ready.is_empty() {
            return Ok(ready);
        }

        // Nothing ready — sleep until the earliest deadline or timeout
        let inner = self.inner.borrow();
        let earliest = match inner.pending.peek() {
            Some(p) => p.deadline,
            None => return Ok(Vec::new()), // nothing pending at all
        };
        drop(inner);

        let now = Instant::now();
        let wait_until = match timeout {
            // No bound waits until the earliest completion is due.
            None => earliest,
            Some(t) => now.checked_add(t).map_or(earliest, |end| earliest.min(end)),
        };

        if wait_until > now {
            std::thread::sleep(wait_until - now);
        }

        Ok(self.poll())
    }

    /// Replace the completion queued under `id`, if it is not due yet, with
    /// the `:cancelled` answer, due now. One already due stands for a
    /// completion built but not reaped, which a cancel does not reach.
    fn cancel(&self, id: SubmissionId) -> Result<bool, String> {
        let mut inner = self.inner.borrow_mut();
        let now = Instant::now();
        let mut reached = false;
        let old: Vec<Pending> = inner.pending.drain().collect();
        for p in old {
            if p.completion.id != id || p.deadline <= now {
                inner.pending.push(p);
                continue;
            }
            // Nobody will read it, so what it built is nobody's
            // (docs/impl/io/inflight.md).
            p.completion.discard();
            let answer = Unread::Cancelled.answer(id, p.heap);
            inner.pending.push(Pending::new(now, answer, p.heap));
            reached = true;
        }
        Ok(reached)
    }

    /// The mock files no pending entry and holds no operand, so it has no hold
    /// to release — but it does hold completions it assembled, and each of those
    /// owns what it built. Discarding them here is what lets those releases name
    /// a live store, exactly as the async backend's drain does.
    fn quiesce(&self) {
        let Ok(mut inner) = self.inner.try_borrow_mut() else {
            return;
        };
        let queued: Vec<Pending> = inner.pending.drain().collect();
        for p in queued {
            p.completion.discard();
        }
    }
}

impl Drop for MockBackend {
    fn drop(&mut self) {
        // The same reason `AsyncBackend` drops through its quiesce: a completion
        // nobody reaped owns what it built, and this is the last moment anything
        // can let that go.
        crate::io::IoBackend::quiesce(self);
    }
}

#[cfg(test)]
mod tests;
