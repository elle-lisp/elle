// audited: 2026-12-15
//! Mode, Owner and Stamp — the permission bits, the owner and the time a file operation carries, each checked where it is made.
//!
//! docs/io/permissions.md

/// Permission bits: the read, write and execute bits of the owner, the group
/// and others, and the setuid, setgid and sticky bits above them. Only
/// [`Mode::new`] and the constants make one, so every mode holds 0 to 0o7777.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mode(u32);

impl Mode {
    /// What a new directory takes when its call names no mode.
    pub const DIR: Mode = Mode(0o777);
    /// What a new file or fifo takes when its call names no mode.
    pub const FILE: Mode = Mode(0o666);
    /// What a temporary directory takes: its owner's alone.
    pub const PRIVATE_DIR: Mode = Mode(0o700);
    /// What a temporary file takes: its owner's alone.
    pub const PRIVATE_FILE: Mode = Mode(0o600);

    /// The mode `bits` spell, or `None` outside 0 to 0o7777.
    pub fn new(bits: i64) -> Option<Mode> {
        u32::try_from(bits).ok().filter(|b| *b <= 0o7777).map(Mode)
    }

    pub fn bits(self) -> u32 {
        self.0
    }
}

/// The user and the group a chown gives a file. `None` leaves that ID as it
/// is, which the kernel spells as the ID `u32::MAX`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owner {
    pub uid: Option<u32>,
    pub gid: Option<u32>,
}

impl Owner {
    /// The ID `n` names, or `None` outside 0 to `u32::MAX - 1`: the kernel
    /// reads `u32::MAX` as "leave it", which `None` already says.
    pub fn id(n: i64) -> Option<u32> {
        u32::try_from(n).ok().filter(|id| *id != u32::MAX)
    }
}

/// A time as seconds since the epoch, split as `utimensat(2)` takes it: whole
/// seconds, which may be negative, and the nanoseconds after them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    secs: i64,
    nanos: u32,
}

impl Stamp {
    /// The stamp of `seconds`, rounded to the nanosecond, or `None` for a
    /// number that is not finite or that whole seconds in an `i64` cannot
    /// hold.
    pub fn from_seconds(seconds: f64) -> Option<Stamp> {
        if !seconds.is_finite() || seconds < i64::MIN as f64 || seconds >= i64::MAX as f64 {
            return None;
        }
        let whole = seconds.floor();
        let nanos = ((seconds - whole) * 1e9).round() as u32;
        let secs = whole as i64;
        // A fraction a hair under one rounds up to a whole second.
        Some(if nanos >= 1_000_000_000 {
            Stamp {
                secs: secs.checked_add(1)?,
                nanos: 0,
            }
        } else {
            Stamp { secs, nanos }
        })
    }

    pub fn secs(self) -> i64 {
        self.secs
    }

    pub fn nanos(self) -> u32 {
        self.nanos
    }
}
