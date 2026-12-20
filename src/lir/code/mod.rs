// audited: 2026-12-20
//! The frozen form of LIR: plain records, read through one view by everything but the lowerer.
//!
//! src/lir/overview.md
//! docs/impl/lir.md

mod body;
mod call;
mod child;
mod compare;
mod decode;
pub mod form;
mod gpu;
mod head;
mod instr;
mod live;
mod op;
mod operand;
mod owned;
mod proof;
mod raise;
mod record;
mod site;
mod slice;
mod slots;
mod split;
mod view;

pub use body::LirBody;
pub use child::ChildIndex;
pub(crate) use head::{Files, PayloadHeader};
pub use instr::InstrRef;
pub use live::{BlockLiveness, LiveSlots, SlotLiveness};
pub use op::Op;
pub use operand::{ArenaSlots, ConstList, ConstRef, Offer, OfferBuf, Offers, Slots, TemplateBytes};
pub use owned::{FrozenModule, LirCode, LirOwned};
pub(crate) use record::{flag, term};
pub use record::{BlockRec, ConstRec, Node, SiteRec, SlotRec, NO_FILE, NO_REG};
pub use site::SiteRef;
pub use slots::SlotRef;
pub(crate) use view::Parts;
pub use view::{BlockRef, LirView, NodeRef};

#[cfg(test)]
mod tests;
