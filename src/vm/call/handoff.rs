// audited: 2026-12-20
//! What a call hands its callee: the offers its bytecode carries, the positions a closure or a native takes, and each parameter's reference.
//!
//! docs/impl/region/handoff.md

use crate::lir::Offer;
use crate::primitives::def::PrimitiveDef;
use crate::value::arena::{incref_for_escape, result_region_of, EscapeSite};
use crate::value::fiberheap::FiberHeap;
use crate::value::{Arity, Closure, Value, VarargTag};

mod code;
pub(crate) use code::CodeOffers;

/// A set of argument positions, each below [`Offer::LIMIT`], a bit each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Positions(u64);

impl Positions {
    fn contains(self, position: usize) -> bool {
        position < Offer::LIMIT && self.0 & (1 << position) != 0
    }

    fn with(self, position: usize) -> Positions {
        debug_assert!(position < Offer::LIMIT);
        Positions(self.0 | (1 << position))
    }

    /// One past the highest position, so 0 for no positions. A walk over the
    /// arguments stops here, and walks none where nothing is offered.
    fn end(self) -> usize {
        (u64::BITS - self.0.leading_zeros()) as usize
    }

    /// The argument at each position, among `args`.
    fn of(self, args: &[Value]) -> impl Iterator<Item = Value> + '_ {
        args.iter()
            .take(self.end())
            .enumerate()
            .filter(move |(i, _)| self.contains(*i))
            .map(|(_, &arg)| arg)
    }
}

/// The positions a call offered to move into its callee.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Offered(Positions);

/// The positions a callee took: offered, and filling an owned parameter. The
/// frame stamps each taken argument's slot `nil`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Taken(Positions);

impl Offered {
    /// No offers: a JIT call that carries none, or a test's native dispatch.
    #[cfg(any(test, feature = "jit"))]
    pub(crate) const NONE: Offered = Offered(Positions(0));

    /// The offers `def` may take: those at the positions its `takes` lists,
    /// and none where it lists none (docs/impl/send/detach.md).
    pub(crate) fn to_native(self, def: &PrimitiveDef) -> Offered {
        let listed = def
            .takes
            .iter()
            .filter(|&&i| self.0.contains(i))
            .fold(Positions::default(), |p, &i| p.with(i));
        Offered(listed)
    }

    /// Whether the call offered the argument at `position`.
    pub(crate) fn contains(self, position: usize) -> bool {
        self.0.contains(position)
    }

    /// The positions compiled code hands `elle_jit_call` in its hand-off word.
    #[cfg(feature = "jit")]
    pub(crate) fn from_word(word: u64) -> Offered {
        Offered(Positions(word))
    }

    /// The offers `closure` takes for a call's arguments, `fixed` of which fill
    /// its fixed parameters: those offers that fill a parameter the closure
    /// owns. A captured parameter is held by its cell, and a rest argument by
    /// the collection.
    pub(crate) fn take(self, closure: &Closure, fixed: FixedArgs) -> Taken {
        let taken = (0..fixed.0.min(self.0.end()))
            .filter(|&i| self.0.contains(i) && !param_is_celled(closure, i))
            .fold(Positions::default(), Positions::with);
        Taken(taken)
    }

    /// The word a JIT tail-call helper writes back: the late mints it made for
    /// a native suspend, whose stashes the frame fills.
    #[cfg(feature = "jit")]
    pub(crate) fn word(self) -> u64 {
        self.0 .0
    }

    /// Mint, for the argument at each position, the reference a borrowed tail
    /// argument hands its callee: a late mint, made once the callee is known.
    /// Answers the positions minted, for a call that must give the mints back.
    pub(crate) fn mint(self, heap: &mut FiberHeap, args: &[Value]) -> Minted {
        for arg in self.0.of(args) {
            let region = result_region_of(heap, arg);
            incref_for_escape(heap, region, EscapeSite::CallArgument);
        }
        Minted(self.0)
    }
}

/// The positions a late mint counted, held until the call is certain to hand
/// their arguments to a callee.
#[must_use]
pub(crate) struct Minted(Positions);

impl Minted {
    /// Leave what [`Offered::mint`] took with its holder: the tail callee, or
    /// the stash a suspend writes each argument back into.
    pub(crate) fn keep(self) {}

    /// Give back what [`Offered::mint`] took from `args`, for a closure callee
    /// whose environment refused its arguments, so no callee runs to release
    /// them.
    pub(crate) fn unmint(self, heap: &mut FiberHeap, args: &[Value]) {
        for arg in self.0.of(args) {
            if let Some(region) = result_region_of(heap, arg) {
                heap.decref_region(region);
            }
        }
    }
}

impl Taken {
    /// No positions taken: a JIT native call that refused before it ran.
    #[cfg(feature = "jit")]
    pub(crate) const NONE: Taken = Taken(Positions(0));

    pub(crate) fn contains(self, position: usize) -> bool {
        self.0.contains(position)
    }

    /// These positions, and `position`.
    pub(crate) fn with(self, position: usize) -> Taken {
        Taken(self.0.with(position))
    }

    pub(crate) fn is_empty(self) -> bool {
        self.0 == Positions::default()
    }

    /// The word a JIT call helper writes back to the caller's hand-off word.
    #[cfg(feature = "jit")]
    pub(crate) fn word(self) -> u64 {
        self.0 .0
    }
}

/// How many of a call's arguments fill the callee's fixed parameters. The rest
/// are collected into its rest parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FixedArgs(usize);

impl FixedArgs {
    /// How many of `args` fill `closure`'s fixed parameters. A keyword
    /// collector fills an optional parameter only with a non-keyword argument.
    pub(crate) fn of(closure: &Closure, args: &[Value]) -> FixedArgs {
        let Arity::AtLeast(min) = closure.template.arity() else {
            return FixedArgs(args.len());
        };
        let fixed_slots = closure.template.num_params() - 1;
        let collects_keywords = matches!(
            closure.template.vararg_tag(),
            VarargTag::Struct | VarargTag::StrictStruct
        );
        if !collects_keywords {
            return FixedArgs(args.len().min(fixed_slots));
        }
        let mut count = args.len().min(min);
        while count < fixed_slots && count < args.len() && !args[count].is_keyword() {
            count += 1;
        }
        FixedArgs(count)
    }

    pub(crate) fn count(self) -> usize {
        self.0
    }
}

/// Is `closure`'s parameter `i` held by a capture cell rather than owned?
pub(crate) fn param_is_celled(closure: &Closure, i: usize) -> bool {
    closure.template.param_is_celled(i)
}

/// The reference a callee's environment takes for each owned parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArgRefs {
    /// A fresh one per argument: a call, or a spliced call in either position.
    Mint,
    /// The frame's own: a tail call, or an FFI callback. The trampoline's call
    /// of a compiled tail callee takes none either, because the tail call's
    /// resolver took every reference the callee owns.
    Move,
    /// The frame's own for each taken position, and a fresh one for the rest.
    MintExcept(Taken),
}

impl ArgRefs {
    /// The references a tail call hands: the frame's own, or a fresh one each
    /// where the call is spliced and the frame holds none to move.
    pub(crate) fn tail(spliced: bool) -> ArgRefs {
        if spliced {
            ArgRefs::Mint
        } else {
            ArgRefs::Move
        }
    }

    /// Does the parameter at `position` take a fresh reference?
    pub(crate) fn mints(self, position: usize) -> bool {
        match self {
            ArgRefs::Mint => true,
            ArgRefs::Move => false,
            ArgRefs::MintExcept(taken) => !taken.contains(position),
        }
    }
}
