// audited: 2026-12-20
//! The offers a call instruction carries in the bytecode, and the frame slots each one names.
//!
//! docs/impl/region/handoff.md
//! docs/impl/bytecode.md

use super::{Offered, Positions, Taken};
use crate::lir::Offer;
use crate::value::Value;
use crate::vm::core::CodeList;

/// The offers a call instruction carries in the bytecode: a count byte, then a
/// position byte and a big-endian `u16` slot each (docs/impl/bytecode.md).
#[derive(Clone, Copy)]
pub(crate) struct CodeOffers<'a>(CodeList<'a, 3>);

impl<'a> CodeOffers<'a> {
    /// A call that offers nothing.
    pub(crate) const NONE: CodeOffers<'static> = CodeOffers(CodeList::NONE);

    /// Read the offers at `ip`, and step `ip` past them.
    pub(crate) fn read(bytecode: &'a [u8], ip: &mut usize) -> CodeOffers<'a> {
        CodeOffers(CodeList::read(bytecode, ip))
    }

    pub(crate) fn iter(self) -> impl Iterator<Item = Offer> + 'a {
        self.0.entries().map(Offer::of_code)
    }

    pub(crate) fn offered(self) -> Offered {
        Offered(Positions(self.iter().fold(0, |word, o| word | o.bit())))
    }

    /// Stamp `nil` into the slot of each offer the callee took, in the frame
    /// whose locals start at `base` on `stack`. The frame's release of each
    /// such slot then loads an immediate and does nothing.
    pub(crate) fn discharge(self, taken: Taken, stack: &mut [Value], base: usize) {
        for offer in self.iter().filter(|o| taken.contains(o.position())) {
            stack[slot(base, offer)] = Value::NIL;
        }
    }

    /// Does the slot of every offer hold `nil`, in the frame whose locals
    /// start at `base` on `stack`?
    pub(in crate::vm::call) fn all_nil(self, stack: &[Value], base: usize) -> bool {
        self.iter().all(|offer| stack[slot(base, offer)].is_nil())
    }

    /// Write the argument at each offer's position back into its slot, in the
    /// frame whose locals start at `base` on `stack`.
    pub(in crate::vm::call) fn restore(self, args: &[Value], stack: &mut [Value], base: usize) {
        for offer in self.iter() {
            stack[slot(base, offer)] = args[offer.position()];
        }
    }
}

/// Where on the stack the slot `offer` names lies, in the frame whose locals
/// start at `base`. A slot past the stack is a defect in the bytecode, and the
/// index panics.
fn slot(base: usize, offer: Offer) -> usize {
    base + offer.slot() as usize
}
