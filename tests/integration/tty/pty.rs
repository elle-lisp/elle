// audited: 2026-12-29
// A pseudo-terminal pair: Elle opens the slave by its path, and the test drives the master.
// docs/io/tty.md
//
// The test keeps a descriptor on the slave of its own, so the master never
// reads a hangup while Elle's port is closed, and so `modes` can read the
// slave's termios at any time.

use std::ffi::CStr;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::sync::Mutex;
use std::time::Duration;

/// How long a master read waits for the next byte before the peer gives up.
const PEER_WAIT: Duration = Duration::from_secs(10);

/// How long the peer waits for each byte of a program's first word. A program
/// in a child `elle` writes it only once the child has booted
/// (tests/integration/overview.md).
const FIRST_WORD_WAIT: Duration = Duration::from_secs(60);

/// `ptsname` answers a static buffer, so two tests must not call it at once.
static PTSNAME: Mutex<()> = Mutex::new(());

/// The two terminal modes the tests change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Modes {
    pub echo: bool,
    pub canonical: bool,
}

impl Modes {
    /// Echo and line editing both on, as a terminal starts.
    pub const BOTH: Modes = Modes {
        echo: true,
        canonical: true,
    };
    /// Echo and line editing both off.
    pub const NEITHER: Modes = Modes {
        echo: false,
        canonical: false,
    };
}

fn check(rc: libc::c_int, what: &str) {
    assert!(rc >= 0, "{what}: {}", std::io::Error::last_os_error());
}

pub struct Pty {
    master: OwnedFd,
    slave: OwnedFd,
    path: String,
}

impl Pty {
    /// A fresh pair with the slave unlocked and open.
    pub fn new() -> Self {
        // SAFETY: plain libc calls on a descriptor this function owns.
        unsafe {
            let master = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
            check(master, "posix_openpt");
            let master = OwnedFd::from_raw_fd(master);
            check(libc::grantpt(master.as_raw_fd()), "grantpt");
            check(libc::unlockpt(master.as_raw_fd()), "unlockpt");
            let path = {
                let _held = PTSNAME.lock().unwrap();
                let name = libc::ptsname(master.as_raw_fd());
                assert!(!name.is_null(), "ptsname");
                CStr::from_ptr(name).to_str().unwrap().to_string()
            };
            let cpath = std::ffi::CString::new(path.clone()).unwrap();
            let slave = libc::open(cpath.as_ptr(), libc::O_RDWR | libc::O_NOCTTY);
            check(slave, "open slave");
            Pty {
                master,
                slave: OwnedFd::from_raw_fd(slave),
                path,
            }
        }
    }

    /// The slave's path as an Elle string literal.
    pub fn slave_literal(&self) -> String {
        format!("{:?}", self.path)
    }

    /// Set the window size the slave reports.
    pub fn set_size(&self, rows: u16, cols: u16, x: u16, y: u16) {
        let ws = libc::winsize {
            ws_row: rows,
            ws_col: cols,
            ws_xpixel: x,
            ws_ypixel: y,
        };
        // SAFETY: TIOCSWINSZ reads one winsize from the pointer.
        check(
            unsafe { libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ as _, &ws) },
            "TIOCSWINSZ",
        );
    }

    /// A descriptor of the slave a child takes as a stdio stream.
    pub fn slave_stdio(&self) -> std::process::Stdio {
        self.slave.try_clone().expect("dup the slave").into()
    }

    /// The slave's `ECHO` and `ICANON` bits.
    pub fn modes(&self) -> Modes {
        lflag_modes(self.slave.as_raw_fd())
    }

    /// The far end of the terminal, for a thread of its own.
    pub fn peer(&self) -> Peer {
        Peer {
            fd: self.master.as_raw_fd(),
            slave: self.slave.as_raw_fd(),
            seen: Vec::new(),
        }
    }
}

fn lflag_modes(fd: RawFd) -> Modes {
    // SAFETY: tcgetattr writes one termios into the zeroed struct.
    let mut t: libc::termios = unsafe { std::mem::zeroed() };
    check(unsafe { libc::tcgetattr(fd, &mut t) }, "tcgetattr");
    Modes {
        echo: t.c_lflag & libc::ECHO != 0,
        canonical: t.c_lflag & libc::ICANON != 0,
    }
}

/// The master side: what a user at the keyboard types and what the screen shows.
pub struct Peer {
    fd: RawFd,
    slave: RawFd,
    seen: Vec<u8>,
}

impl Peer {
    /// Read the screen until `needle` shows, and answer the bytes before it.
    /// `None` when nothing new shows within `PEER_WAIT`.
    pub fn until(&mut self, needle: &str) -> Option<String> {
        self.until_within(PEER_WAIT, needle)
    }

    /// Read as `until` does, and wait out a child's boot as well.
    pub fn until_first(&mut self, needle: &str) -> Option<String> {
        self.until_within(FIRST_WORD_WAIT, needle)
    }

    fn until_within(&mut self, limit: Duration, needle: &str) -> Option<String> {
        let needle = needle.as_bytes();
        loop {
            if let Some(at) = self.seen.windows(needle.len()).position(|w| w == needle) {
                let before = String::from_utf8_lossy(&self.seen[..at]).into_owned();
                self.seen.drain(..at + needle.len());
                return Some(before);
            }
            let mut poll = libc::pollfd {
                fd: self.fd,
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one pollfd, then a read into a stack buffer.
            let ready = unsafe { libc::poll(&mut poll, 1, limit.as_millis() as _) };
            if ready <= 0 {
                return None;
            }
            let mut buf = [0u8; 256];
            let n = unsafe { libc::read(self.fd, buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                return None;
            }
            self.seen.extend_from_slice(&buf[..n as usize]);
        }
    }

    /// Type `text` at the keyboard, in one write.
    pub fn type_in(&self, text: &str) {
        // SAFETY: a write from a borrowed slice.
        let n = unsafe { libc::write(self.fd, text.as_ptr().cast(), text.len()) };
        assert_eq!(n, text.len() as isize, "the master took every byte");
    }

    /// The slave's modes, read while Elle still runs.
    pub fn modes(&self) -> Modes {
        lflag_modes(self.slave)
    }
}
