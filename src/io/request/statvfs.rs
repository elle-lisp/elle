// audited: 2026-12-15
//! StatvfsRecord — what a statvfs answers, in the fixed-width form a pool worker sends and a completion reads.
//!
//! docs/io/files.md

/// The size and use of a filesystem, as `file/statvfs` answers them.
///
/// The worker builds one from what `statvfs(3)` fills and sends it encoded,
/// and the completion decodes it and builds the struct. So the struct's keys
/// depend on this record alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatvfsRecord {
    /// The unit of the block counts, in bytes: `f_frsize`.
    pub block_size: u64,
    pub blocks: u64,
    pub blocks_free: u64,
    pub blocks_available: u64,
    pub files: u64,
    pub files_free: u64,
    pub files_available: u64,
    pub name_max: u64,
    pub readonly: bool,
}

/// The little-endian words an encoded record takes, one per field.
const WORDS: usize = 9;

impl StatvfsRecord {
    /// The record of what `statvfs(3)` filled in `st`.
    ///
    /// `fsblkcnt_t`, `fsfilcnt_t` and `c_ulong` differ in width across
    /// targets, so a widening that is a no-op on one target is not on another.
    #[allow(clippy::useless_conversion)]
    pub fn from_statvfs(st: &libc::statvfs) -> StatvfsRecord {
        StatvfsRecord {
            block_size: u64::from(st.f_frsize),
            blocks: u64::from(st.f_blocks),
            blocks_free: u64::from(st.f_bfree),
            blocks_available: u64::from(st.f_bavail),
            files: u64::from(st.f_files),
            files_free: u64::from(st.f_ffree),
            files_available: u64::from(st.f_favail),
            name_max: u64::from(st.f_namemax),
            readonly: st.f_flag & libc::ST_RDONLY != 0,
        }
    }

    /// The struct's keys beside the record's values, in the order `encode`
    /// writes them.
    pub fn fields(&self) -> [(&'static str, u64); WORDS] {
        [
            ("block-size", self.block_size),
            ("blocks", self.blocks),
            ("blocks-free", self.blocks_free),
            ("blocks-available", self.blocks_available),
            ("files", self.files),
            ("files-free", self.files_free),
            ("files-available", self.files_available),
            ("name-max", self.name_max),
            ("readonly", u64::from(self.readonly)),
        ]
    }

    /// The record as fixed-width little-endian bytes.
    pub fn encode(&self) -> Vec<u8> {
        self.fields()
            .iter()
            .flat_map(|(_, w)| w.to_le_bytes())
            .collect()
    }

    /// The record `bytes` encode, or `None` for bytes that are not exactly
    /// one encoded record.
    pub fn decode(bytes: &[u8]) -> Option<StatvfsRecord> {
        if bytes.len() != WORDS * 8 {
            return None;
        }
        let w: Vec<u64> = bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| u64::from_le_bytes(*c))
            .collect();
        if w[8] > 1 {
            return None;
        }
        Some(StatvfsRecord {
            block_size: w[0],
            blocks: w[1],
            blocks_free: w[2],
            blocks_available: w[3],
            files: w[4],
            files_free: w[5],
            files_available: w[6],
            name_max: w[7],
            readonly: w[8] == 1,
        })
    }
}
