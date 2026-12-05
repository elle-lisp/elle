//! audited: 2026-12-05
//! The stdin worker's reads of descriptor 0: each serves the bytes an earlier read took past its answer first, and each yields to a shutdown.
//!
//! docs/impl/io/platforms.md
//! docs/io.md

use super::*;

/// Poll fd 0 and `shutdown_read_fd` simultaneously. Returns `Ok(true)`
/// when stdin has input available, `Ok(false)` when shutdown was
/// signalled, `Err` on real syscall errors. The shutdown branch wins
/// any race so close-then-arrive-input doesn't leak data into a
/// completion the caller will never read.
fn poll_stdin_or_shutdown(shutdown_read_fd: RawFd) -> Result<bool, String> {
    loop {
        let mut pfds = [
            libc::pollfd {
                fd: 0,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: shutdown_read_fd,
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let ret = unsafe { libc::poll(pfds.as_mut_ptr(), 2, -1) };
        if ret < 0 {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() == Some(libc::EINTR) {
                continue;
            }
            return Err(format!("poll: {}", err));
        }
        // Shutdown wins races against pending stdin input.
        if pfds[1].revents != 0 {
            return Ok(false);
        }
        if pfds[0].revents != 0 {
            return Ok(true);
        }
        // No revents but poll > 0 should not happen; loop defensively.
    }
}

/// One iteration of "wait + read" against fd 0 with shutdown
/// observation. Returns:
///   - `Ok(Some(bytes))` — fresh bytes read.
///   - `Ok(None)` — EOF.
///   - `Err(STDIN_CLOSED_MSG)` — shutdown was signalled.
///   - `Err(other)` — real I/O error.
fn read_chunk_with_cancel(shutdown_read_fd: RawFd, max: usize) -> Result<Option<Vec<u8>>, String> {
    if !poll_stdin_or_shutdown(shutdown_read_fd)? {
        return Err(STDIN_CLOSED_MSG.to_string());
    }
    let mut buf = vec![0u8; max];
    loop {
        let ret = unsafe { libc::read(0, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
        if ret < 0 {
            let err = std::io::Error::last_os_error();
            match err.raw_os_error() {
                Some(libc::EINTR) | Some(libc::EAGAIN) => {
                    // Re-poll: input may have been consumed by another
                    // reader, or the signal was harmless.
                    if !poll_stdin_or_shutdown(shutdown_read_fd)? {
                        return Err(STDIN_CLOSED_MSG.to_string());
                    }
                    continue;
                }
                _ => return Err(format!("read: {}", err)),
            }
        }
        if ret == 0 {
            return Ok(None);
        }
        buf.truncate(ret as usize);
        return Ok(Some(buf));
    }
}

pub(super) fn read_line_with_cancel(
    shutdown_read_fd: RawFd,
    leftover: &mut Vec<u8>,
) -> Result<Vec<u8>, String> {
    // If a previous read consumed past a newline, the bytes after the
    // newline went into `leftover`. Serve from there first.
    if let Some(nl) = leftover.iter().position(|&b| b == b'\n') {
        let mut line: Vec<u8> = leftover.drain(..=nl).collect();
        line.pop(); // drop \n
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        return Ok(line);
    }
    // Read chunks until newline or EOF.
    let mut accum = std::mem::take(leftover);
    loop {
        match read_chunk_with_cancel(shutdown_read_fd, 4096)? {
            Some(bytes) => {
                accum.extend_from_slice(&bytes);
                if let Some(nl) = accum.iter().position(|&b| b == b'\n') {
                    let mut line: Vec<u8> = accum.drain(..=nl).collect();
                    line.pop(); // drop \n
                    if line.last() == Some(&b'\r') {
                        line.pop();
                    }
                    *leftover = accum;
                    return Ok(line);
                }
            }
            None => {
                // EOF: return whatever we have. `Ok(Vec::new())`
                // signals EOF to the completion handler.
                return Ok(accum);
            }
        }
    }
}

pub(super) fn read_n_with_cancel(
    shutdown_read_fd: RawFd,
    count: usize,
    leftover: &mut Vec<u8>,
) -> Result<Vec<u8>, String> {
    // Drain leftover bytes first. `port/read` answers up to N bytes, as
    // one `read(2)` does, so leftover bytes are the whole answer.
    if !leftover.is_empty() {
        let take = leftover.len().min(count);
        let chunk: Vec<u8> = leftover.drain(..take).collect();
        return Ok(chunk);
    }
    if count == 0 {
        return Ok(Vec::new());
    }
    match read_chunk_with_cancel(shutdown_read_fd, count)? {
        Some(bytes) => Ok(bytes),
        None => Ok(Vec::new()), // EOF
    }
}

pub(super) fn read_all_with_cancel(
    shutdown_read_fd: RawFd,
    leftover: &mut Vec<u8>,
) -> Result<Vec<u8>, String> {
    let mut accum = std::mem::take(leftover);
    loop {
        match read_chunk_with_cancel(shutdown_read_fd, 4096)? {
            Some(bytes) => accum.extend_from_slice(&bytes),
            None => return Ok(accum),
        }
    }
}
