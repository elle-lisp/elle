// audited: 2026-12-20
//! A compiled call's hand-off word: the offers a call site hands a call helper, and the positions the helper writes back.
//!
//! docs/impl/region/handoff.md
//! docs/impl/send/detach.md

use crate::vm::call::handoff::{Offered, Taken};

/// The offers a compiled call site handed a call helper in its hand-off word,
/// none for a null pointer. The word is zeroed here, so an exit that writes
/// nothing back reports that the callee took nothing.
#[inline]
pub(super) fn read_handoff(handoff: *mut u64) -> Offered {
    if handoff.is_null() {
        return Offered::NONE;
    }
    Offered::from_word(std::mem::take(unsafe { &mut *handoff }))
}

/// Report to the calling frame the positions its callee took, so the frame
/// stamps their slots `nil`.
#[inline]
pub(super) fn write_handoff(handoff: *mut u64, taken: Taken) {
    if !handoff.is_null() {
        unsafe { *handoff = taken.word() };
    }
}

/// A tail call's two hand-off words: its late mints, and its offers to a
/// native callee. Each reports back to the calling frame: the late mints the
/// helper made for a native suspend, whose stashes the frame fills, and the
/// moves the native took, whose slots the frame stamps `nil`.
#[derive(Clone, Copy)]
pub(crate) struct TailHandoff {
    pub(super) late: Offered,
    pub(super) moves: Offered,
    word: *mut u64,
}

impl TailHandoff {
    /// A spliced tail call, which carries no stash and offers nothing.
    pub(crate) const NONE: TailHandoff = TailHandoff {
        late: Offered::NONE,
        moves: Offered::NONE,
        word: std::ptr::null_mut(),
    };

    /// Read the two words at `word`, which then report nothing made and
    /// nothing taken until the helper writes them.
    pub(super) fn read(word: *mut u64) -> TailHandoff {
        if word.is_null() {
            return TailHandoff::NONE;
        }
        TailHandoff {
            late: read_handoff(word),
            // SAFETY: a tail call site spills two words (`tail_handoff_words`).
            moves: read_handoff(unsafe { word.add(1) }),
            word,
        }
    }

    /// Report that the helper made every late mint for a native suspend.
    pub(super) fn made(self) {
        if !self.word.is_null() {
            unsafe { *self.word = self.late.word() };
        }
    }

    /// Report the moves the native callee took.
    pub(super) fn took(self, taken: Taken) {
        if !self.word.is_null() {
            write_handoff(unsafe { self.word.add(1) }, taken);
        }
    }
}
