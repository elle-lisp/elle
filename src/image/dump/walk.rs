// audited: 2026-11-29
//! What the copying walk carries: its policy, the sharing map, the spellings, the rebuilt fields, the carried values and what it leaves.
//!
//! docs/impl/send/walk.md
//! docs/impl/image/dumping.md

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::symbol::SymbolTable;
use crate::value::closure::{ClosureTemplate, CodePayload};
use crate::value::fiberheap::SlotAddr;
use crate::value::region_slice::RegionSlice;
use crate::value::Value;

use super::super::format::Ctor;
use super::super::parcel::carried::Carried;
use super::finish::Settle;
use super::policy::{Class, Policy, Verdict};
use super::ImageError;

/// The per-seal state the walk threads through every value.
pub(super) struct Walk<'a> {
    /// The column this seal answers every row with.
    pub(super) policy: Policy,
    /// Source payload address → its copy in the scratch region.
    pub(super) visited: HashMap<usize, Value>,
    /// Source code-payload backing → its copy, so two headers over one
    /// payload keep one payload copy (docs/impl/image/sealing.md).
    /// code.rs is the only reader.
    pub(super) payloads: HashMap<usize, RegionSlice<CodePayload>>,
    /// Source code-payload backing → the body header the walk built for it as
    /// somebody's child. Keyed like `payloads`, because one payload is one
    /// code object, and separate from it because a child table names the
    /// header rather than the payload.
    pub(super) children: HashMap<usize, Value>,
    /// The sealing instance's display memo, read for spellings.
    pub(super) memo: &'a SymbolTable,
    /// The spellings met, deduplicated and ordered by name — the order the
    /// name table is written in, so one graph writes one table whatever order
    /// the memo learned them in.
    names: BTreeSet<Box<str>>,
    /// The fields the receiving instance fills in for itself, by the address
    /// of the field inside its copy. Keyed by the field rather than by the
    /// object, because one object has two such fields.
    reconstructions: HashMap<usize, Ctor>,
    /// The sets and structs the finish pass settles, in the order their
    /// copies completed.
    pending: Vec<Settle>,
    /// Each slot the walk reserved for a carried value, with the Rust-side
    /// object a parcel carries for it (docs/impl/send/walk.md).
    carried: Vec<(SlotAddr, Carried)>,
}

/// What a walk leaves besides the copy: the name table, the fields the
/// receiving instance rebuilds, and the carried entries.
pub(super) struct Tables {
    pub(super) names: Vec<Box<str>>,
    pub(super) reconstructions: HashMap<usize, Ctor>,
    pub(super) carried: Vec<(SlotAddr, Carried)>,
}

impl<'a> Walk<'a> {
    pub(super) fn new(memo: &'a SymbolTable, policy: Policy) -> Self {
        Walk {
            policy,
            visited: HashMap::new(),
            payloads: HashMap::new(),
            children: HashMap::new(),
            memo,
            names: BTreeSet::new(),
            reconstructions: HashMap::new(),
            pending: Vec::new(),
            carried: Vec::new(),
        }
    }

    /// What this seal's column answers for `class`.
    pub(super) fn verdict(&self, class: Class) -> Verdict {
        self.policy.verdict(class)
    }

    /// Run `check` when the column refuses `class`, and name the policy in
    /// the refusal it answers. A column that admits the class skips it.
    pub(super) fn unless_admitted(
        &self,
        class: Class,
        check: impl FnOnce() -> Result<(), ImageError>,
    ) -> Result<(), ImageError> {
        if self.verdict(class) != Verdict::Refuse {
            return Ok(());
        }
        check().map_err(|e| match e {
            ImageError::Unsupported(what) => self.policy.refused(class, what),
            other => other,
        })
    }

    /// Record the spelling of a symbol or keyword the walk just met. A value
    /// whose spelling this instance never learned contributes none: it still
    /// seals, and it still prints as `#<symbol:hash>` on the other side
    /// (docs/impl/symbol.md).
    pub(super) fn note_name(&mut self, v: Value) {
        let memo = self.memo;
        let name = match v.as_symbol() {
            Some(id) => memo.name(id),
            None => crate::value::keyword::resolve_keyword_name(Some(memo), v.payload),
        };
        if let Some(name) = name {
            self.record(name);
        }
    }

    /// Record the spelling of every name `t`'s payload holds outside its value
    /// slots, which the value walk never meets (docs/impl/region/template.md).
    pub(super) fn note_payload_names(&mut self, t: &ClosureTemplate) {
        let memo = self.memo;
        t.for_each_name(|n| {
            if let Some((_, name)) = n.spelling(Some(memo)) {
                self.record(name);
            }
        });
    }

    fn record(&mut self, name: &str) {
        if !self.names.contains(name) {
            self.names.insert(name.into());
        }
    }

    /// Record that the field at `offset` inside the copy at `at` is one the
    /// receiving instance builds. `offset` comes from the layout probe, which
    /// has a slot for every field a reconstruction may name in an image.
    pub(super) fn reconstruct(&mut self, at: usize, offset: Option<usize>, ctor: Ctor) {
        let offset = offset.expect("a reconstructed field's variant carries a probed slot");
        self.reconstruct_field(at + offset, ctor);
    }

    /// Record that the field at the address `field` is one the receiving
    /// instance builds.
    pub(super) fn reconstruct_field(&mut self, field: usize, ctor: Ctor) {
        self.reconstructions.insert(field, ctor);
    }

    /// Leave a set or struct for the finish pass, once its copy is complete.
    pub(super) fn settle(&mut self, entry: Settle) {
        self.pending.push(entry);
    }

    /// Hand the finish pass every container the walk left it.
    pub(super) fn take_pending(&mut self) -> Vec<Settle> {
        std::mem::take(&mut self.pending)
    }

    /// Record the slot reserved for a carried value, with its entry.
    pub(super) fn carry(&mut self, slot: SlotAddr, entry: Carried) {
        self.carried.push((slot, entry));
    }

    /// The address of every slot reserved for a carried value: what the
    /// finish pass must never read through.
    pub(super) fn carried_slots(&self) -> HashSet<usize> {
        self.carried.iter().map(|(slot, _)| slot.addr()).collect()
    }

    pub(super) fn into_tables(self) -> Tables {
        Tables {
            names: self.names.into_iter().collect(),
            reconstructions: self.reconstructions,
            carried: self.carried,
        }
    }
}
