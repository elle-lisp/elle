// audited: 2026-12-05
//! The terminal behind a port: whether a descriptor is one, its size, and the modes a port changes and puts back.
//!
//! docs/io/tty.md

use super::{Port, PortKind};
use std::cell::Cell;
use std::io;
use std::os::fd::{AsRawFd, RawFd};

impl Port {
    /// The descriptor number: the stdio ports' fixed one, or the one this port
    /// owns. `None` once the port is closed.
    fn raw_fd(&self) -> Option<RawFd> {
        match self.kind {
            _ if self.closed.get() => None,
            PortKind::Stdin => Some(0),
            PortKind::Stdout => Some(1),
            PortKind::Stderr => Some(2),
            _ => self.fd.borrow().as_ref().map(|fd| fd.as_raw_fd()),
        }
    }

    /// The descriptor of a port that is open, or the error a closed one is.
    fn open_fd(&self) -> io::Result<RawFd> {
        self.raw_fd()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "port is closed"))
    }

    /// Whether the port's descriptor is a terminal; a closed port has none.
    pub(crate) fn is_tty(&self) -> bool {
        self.raw_fd().is_some_and(is_tty)
    }

    /// The size of the terminal behind the port.
    pub(crate) fn tty_size(&self) -> io::Result<Size> {
        size(self.open_fd()?)
    }

    /// Turn the terminal's echo or canonical input on or off.
    pub(crate) fn set_tty_modes(
        &self,
        echo: Option<bool>,
        canonical: Option<bool>,
    ) -> io::Result<()> {
        self.tty.change(self.open_fd()?, echo, canonical)
    }

    /// Put back the modes this port changed, if it changed any, and answer
    /// whether it did. The input it flushed may still sit in the scheduler,
    /// which `port/tty-reset` throws away (docs/io/tty.md).
    pub(crate) fn tty_reset(&self) -> io::Result<bool> {
        match self.raw_fd() {
            Some(fd) => self.tty.restore(fd),
            None => Ok(false),
        }
    }

    /// The restore a close or a drop makes. Neither has a caller to answer,
    /// and a terminal that hung up has no modes left to restore, so a
    /// refusal ends here.
    pub(super) fn restore_tty(&self) {
        let _ = self.tty_reset();
    }
}

/// A terminal's size, as `TIOCGWINSZ` reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Size {
    pub rows: u16,
    pub cols: u16,
    pub x_pixels: u16,
    pub y_pixels: u16,
}

/// Whether `fd` is a terminal.
pub(crate) fn is_tty(fd: RawFd) -> bool {
    // SAFETY: isatty reads no memory of ours.
    unsafe { libc::isatty(fd) == 1 }
}

/// The size of the terminal `fd` names.
pub(crate) fn size(fd: RawFd) -> io::Result<Size> {
    // SAFETY: TIOCGWINSZ writes one winsize into the zeroed struct.
    let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
    if unsafe { libc::ioctl(fd, libc::TIOCGWINSZ as _, &mut ws) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(Size {
        rows: ws.ws_row,
        cols: ws.ws_col,
        x_pixels: ws.ws_xpixel,
        y_pixels: ws.ws_ypixel,
    })
}

/// The modes a port found on its terminal before its first change, kept so
/// that a reset, a close or a drop puts them back.
#[derive(Default)]
pub(crate) struct Kept(Cell<Option<libc::termios>>);

impl Kept {
    /// Turn `ECHO` or `ICANON` on or off; `None` leaves that mode alone. The
    /// first change keeps the terminal's modes. `TCSANOW` keeps the input not
    /// yet read, and never waits for the terminal to read its output: on macOS
    /// `TCSADRAIN` waits for ever on a pty whose master reads nothing.
    pub(crate) fn change(
        &self,
        fd: RawFd,
        echo: Option<bool>,
        canonical: Option<bool>,
    ) -> io::Result<()> {
        // SAFETY: tcgetattr writes one termios into the zeroed struct.
        let mut t: libc::termios = unsafe { std::mem::zeroed() };
        if unsafe { libc::tcgetattr(fd, &mut t) } < 0 {
            return Err(io::Error::last_os_error());
        }
        if self.0.get().is_none() {
            self.0.set(Some(t));
        }
        for (on, bit) in [(echo, libc::ECHO), (canonical, libc::ICANON)] {
            match on {
                Some(true) => t.c_lflag |= bit,
                Some(false) => t.c_lflag &= !bit,
                None => {}
            }
        }
        set(fd, libc::TCSANOW, &t)
    }

    /// Put back the kept modes and forget them, and answer whether any were
    /// kept. The flush after the modes throws away the input not yet read, so
    /// a late answer to a query reaches no reader. It is `TCSAFLUSH` without
    /// that mode's wait for the output.
    pub(crate) fn restore(&self, fd: RawFd) -> io::Result<bool> {
        let Some(t) = self.0.take() else {
            return Ok(false);
        };
        set(fd, libc::TCSANOW, &t)?;
        // SAFETY: tcflush reads no memory of ours.
        if unsafe { libc::tcflush(fd, libc::TCIFLUSH) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(true)
    }
}

/// The message of the `:io-error` a terminal call raises, with ENOTTY spelled
/// for a reader.
pub(crate) fn refusal(prim_name: &str, err: &io::Error) -> String {
    if err.raw_os_error() == Some(libc::ENOTTY) {
        format!("{prim_name}: the port is not a terminal")
    } else {
        format!("{prim_name}: {err}")
    }
}

fn set(fd: RawFd, when: libc::c_int, t: &libc::termios) -> io::Result<()> {
    // SAFETY: tcsetattr reads one termios from the reference.
    if unsafe { libc::tcsetattr(fd, when, t) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
