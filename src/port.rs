// audited: 2026-12-05
//! The port: an OS file descriptor with its direction, encoding, kind, lifecycle and own `:timeout`.
//!
//! docs/io.md
//! docs/impl/io/descriptor.md
//! docs/io/tty.md
//!
//! Ports are represented as ExternalObject values with type_name "port".

use std::cell::{Cell, RefCell};
use std::fmt;
use std::os::unix::io::OwnedFd;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// The kind of underlying OS resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PortKind {
    File,
    Stdin,
    Stdout,
    Stderr,
    TcpListener,
    TcpStream,
    UdpSocket,
    UnixListener,
    UnixStream,
    Pipe, // subprocess stdin/stdout/stderr pipe fd
}

/// Which operations are permitted on this port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Read,
    Write,
    ReadWrite,
}

/// How bytes are interpreted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Text,   // UTF-8
    Binary, // raw bytes
}

/// A port's identity, minted once per `Port` and never reused.
///
/// A descriptor NUMBER is not an identity: the OS hands it out again as soon as
/// the descriptor closes, so two ports that never coexisted can carry the same
/// number. Per-descriptor state the I/O backend holds (`io::types::FdState`, the
/// bytes a read left over) is keyed by number *and* identity, so the next port on
/// a recycled number cannot reach what the previous one left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PortId(u64);

impl PortId {
    /// The next unused identity. Process-wide and monotonic, so two instances on
    /// two threads never mint the same one.
    fn next() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        PortId(NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// A standalone identity for a test that builds a `PortKey` without a port.
    #[cfg(test)]
    pub(crate) fn fresh() -> Self {
        Self::next()
    }
}

/// A port wrapping an OS file descriptor.
///
/// Wrapped in `ExternalObject` via `Value::external("port", port)`.
/// Access from primitives via `value.as_external::<Port>()`.
///
/// # Lifecycle
///
/// A port that owns a descriptor holds a **share** of it rather than owning it
/// outright, because an in-flight I/O operation holds a share of its own
/// ([`Port::fd_share`]). `port/close` drops the port's share, and default Drop
/// does the same if close wasn't called explicitly; the number goes back to the
/// OS when the last share goes.
///
/// Stdio ports do NOT own their fd — `fd` is `None` from construction.
/// `port/close` on a stdio port just sets the `closed` flag.
///
/// A port that changed its terminal's modes puts them back when it closes or
/// drops, before it gives up its descriptor (docs/io/tty.md).
pub(crate) struct Port {
    id: PortId,
    fd: RefCell<Option<Rc<OwnedFd>>>,
    kind: PortKind,
    direction: Direction,
    encoding: Encoding,
    closed: Cell<bool>,
    /// Original path for file ports (display and error messages).
    path: Option<String>,
    /// The `:timeout` each call on this port takes when it names none, set by
    /// `port/set-options` (docs/io/timeout.md).
    timeout: Cell<Option<Duration>>,
    /// The terminal's modes before this port first changed them.
    tty: tty::Kept,
}

impl Port {
    /// The one place a `Port` is built. Every named constructor below differs
    /// only in its descriptor, kind, direction, encoding, and path, so each of
    /// them is a call to this — which is what makes a port's identity
    /// unforgeable: there is no other way to make one.
    fn build(
        fd: Option<OwnedFd>,
        kind: PortKind,
        direction: Direction,
        encoding: Encoding,
        path: Option<String>,
    ) -> Self {
        Port {
            id: PortId::next(),
            fd: RefCell::new(fd.map(Rc::new)),
            kind,
            direction,
            encoding,
            closed: Cell::new(false),
            path,
            timeout: Cell::new(None),
            tty: tty::Kept::default(),
        }
    }

    /// This port's identity — see [`PortId`].
    pub(crate) fn id(&self) -> PortId {
        self.id
    }

    /// Create a file port from an owned fd.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new_file(fd: OwnedFd, direction: Direction, encoding: Encoding, path: String) -> Self {
        Self::build(Some(fd), PortKind::File, direction, encoding, Some(path))
    }

    /// Create an unopened port (fd filled in later by IO completion).
    pub fn new_unopened(
        kind: PortKind,
        direction: Direction,
        encoding: Encoding,
        path: String,
    ) -> Self {
        Self::build(None, kind, direction, encoding, Some(path))
    }

    /// Set the fd on an unopened port (called by IO completion).
    pub fn set_fd(&self, fd: OwnedFd) {
        *self.fd.borrow_mut() = Some(Rc::new(fd));
    }

    /// Create a stdin port. Does not own the fd.
    pub fn stdin() -> Self {
        Self::build(None, PortKind::Stdin, Direction::Read, Encoding::Text, None)
    }

    /// Create a stdout port. Does not own the fd.
    pub fn stdout() -> Self {
        Self::build(
            None,
            PortKind::Stdout,
            Direction::Write,
            Encoding::Text,
            None,
        )
    }

    /// Create a stderr port. Does not own the fd.
    pub fn stderr() -> Self {
        Self::build(
            None,
            PortKind::Stderr,
            Direction::Write,
            Encoding::Text,
            None,
        )
    }

    pub fn new_tcp_listener(fd: OwnedFd, bound_addr: String) -> Self {
        Self::build(
            Some(fd),
            PortKind::TcpListener,
            Direction::Read,
            Encoding::Text,
            Some(bound_addr),
        )
    }

    /// Binary encoding: TCP is a byte stream. `port/read` returns bytes,
    /// enabling binary protocols (TLS, msgpack, custom wire formats).
    /// `port/write` accepts both bytes and strings, and `port/read-line`
    /// always returns a string regardless of encoding.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new_tcp_stream(fd: OwnedFd, peer_addr: String) -> Self {
        Self::build(
            Some(fd),
            PortKind::TcpStream,
            Direction::ReadWrite,
            Encoding::Binary,
            Some(peer_addr),
        )
    }

    pub fn new_udp_socket(fd: OwnedFd, bound_addr: String) -> Self {
        Self::build(
            Some(fd),
            PortKind::UdpSocket,
            Direction::ReadWrite,
            Encoding::Binary,
            Some(bound_addr),
        )
    }

    pub fn new_unix_listener(fd: OwnedFd, path: String) -> Self {
        Self::build(
            Some(fd),
            PortKind::UnixListener,
            Direction::Read,
            Encoding::Text,
            Some(path),
        )
    }

    /// Binary encoding: Unix streams are byte streams, same as TCP, so
    /// `port/read` returns bytes for binary protocols (h2, gRPC, and the like).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new_unix_stream(fd: OwnedFd, peer_path: String) -> Self {
        Self::build(
            Some(fd),
            PortKind::UnixStream,
            Direction::ReadWrite,
            Encoding::Binary,
            Some(peer_path),
        )
    }

    /// Create a pipe port from a subprocess stdio fd.
    ///
    /// `label` is displayed as the path: `"pid:1234:stdout"` etc.
    /// A subprocess spawn passes Binary, because subprocess output is an
    /// arbitrary byte stream. Text decoding is the caller's responsibility.
    pub fn new_pipe(fd: OwnedFd, direction: Direction, encoding: Encoding, label: String) -> Self {
        Self::build(Some(fd), PortKind::Pipe, direction, encoding, Some(label))
    }

    /// Close the port. Idempotent.
    ///
    /// For a port that owns a descriptor: drops the port's share of it. The
    /// number goes back to the OS with the last share, which is this one
    /// whenever no operation is in flight on the port.
    /// For stdio ports: sets `closed` flag only (does NOT close the OS fd).
    pub fn close(&self) {
        if !self.closed.get() {
            self.restore_tty();
            // A port that owns a descriptor drops its share (the last one closes
            // the fd).
            // For stdio ports, fd is already None — take() is a no-op.
            self.fd.borrow_mut().take();
            self.closed.set(true);
        }
    }

    /// A share of this port's descriptor, for an operation that names it.
    ///
    /// A descriptor number goes back to the OS when the last share of it drops.
    /// An in-flight operation resolves the number when it runs rather than when
    /// it was submitted, so it takes a share of its own and holds it for its
    /// whole lifetime: the number cannot be handed to a new port under a
    /// running worker, however the port itself goes away
    /// (docs/impl/io/descriptor.md).
    ///
    /// `None` for a port that owns no descriptor (stdio) or is already closed.
    pub(crate) fn fd_share(&self) -> Option<Rc<OwnedFd>> {
        if self.closed.get() {
            return None;
        }
        self.fd.borrow().clone()
    }

    /// Whether this port has been closed.
    pub fn is_closed(&self) -> bool {
        self.closed.get()
    }

    /// Whether this port owns a file descriptor.
    /// Stdio ports don't own their fd (fd is None from construction).
    pub fn has_fd(&self) -> bool {
        self.fd.borrow().is_some()
    }

    /// The port kind.
    pub fn kind(&self) -> PortKind {
        self.kind
    }

    /// The port direction.
    #[cfg(test)]
    pub fn direction(&self) -> Direction {
        self.direction
    }

    /// Builder: set the port's encoding.  Used by `tcp/connect` /
    /// `tcp/accept` / `unix/connect` / `unix/accept` to honor an
    /// explicit `:encoding text|binary` keyword override; the raw
    /// stream constructors default to `Binary` (the bytes-stream
    /// interpretation of POSIX sockets) but line-oriented text
    /// protocols (SMTP, IRC, plain HTTP/1.x) want `Text`.
    #[allow(dead_code)]
    pub fn with_encoding(mut self, enc: Encoding) -> Self {
        self.encoding = enc;
        self
    }

    /// The port encoding.
    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// The original file path, if this is a file port.
    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// The port's own `:timeout`, or `None` when it has none.
    pub fn timeout(&self) -> Option<Duration> {
        self.timeout.get()
    }

    /// Give the port a `:timeout` of its own, or take it away with `None`.
    pub fn set_timeout(&self, timeout: Option<Duration>) {
        self.timeout.set(timeout);
    }

    /// Borrow the fd for I/O operations.
    ///
    /// Returns `None` if the port is closed or is a stdio port, which owns no
    /// descriptor. The backend addresses stdio by descriptor number instead
    /// (docs/impl/io/overview.md).
    pub fn with_fd<R>(&self, f: impl FnOnce(&OwnedFd) -> R) -> Option<R> {
        if self.closed.get() {
            return None;
        }
        let borrow = self.fd.borrow();
        borrow.as_ref().map(|fd| f(fd))
    }
}

impl fmt::Display for Port {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self.kind {
            PortKind::Stdin => "stdin",
            PortKind::Stdout => "stdout",
            PortKind::Stderr => "stderr",
            PortKind::File => "file",
            PortKind::TcpListener => "tcp-listener",
            PortKind::TcpStream => "tcp-stream",
            PortKind::UdpSocket => "udp",
            PortKind::UnixListener => "unix-listener",
            PortKind::UnixStream => "unix-stream",
            PortKind::Pipe => "pipe",
        };
        write!(f, "#<port:{}", name)?;
        if let Some(ref path) = self.path {
            write!(f, " \"{}\"", path)?;
        }
        // Stdio ports carry fixed metadata and listeners transfer no bytes, so
        // only the data-carrying kinds print their direction and encoding.
        if matches!(
            self.kind,
            PortKind::File
                | PortKind::TcpStream
                | PortKind::UdpSocket
                | PortKind::UnixStream
                | PortKind::Pipe
        ) {
            match self.direction {
                Direction::Read => write!(f, " :read")?,
                Direction::Write => write!(f, " :write")?,
                Direction::ReadWrite => write!(f, " :read-write")?,
            }
            match self.encoding {
                Encoding::Text => write!(f, " :text")?,
                Encoding::Binary => write!(f, " :binary")?,
            }
        }
        if self.closed.get() {
            write!(f, " [closed]")?;
        }
        write!(f, ">")
    }
}

/// A port dropped unclosed puts back the terminal modes it changed.
impl Drop for Port {
    fn drop(&mut self) {
        self.restore_tty();
    }
}

pub(crate) mod tty;

#[cfg(test)]
mod tests;
