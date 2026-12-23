// audited: 2026-12-21
//! The break classes of UAX #29: which scalar values each class holds under one table generation.
//!
//! docs/unicode.md
//!
//! The tables answer the class of one scalar value. A caller that builds
//! text needs the opposite, the scalar values of a class. So one scan for
//! each generation files every scalar value, and the ranges it makes live as
//! long as the process.

use super::{g16, g17, Generation};
use std::sync::LazyLock;

/// A class of code points that the grapheme rules of UAX #29 name.
///
/// The classes down to `Other` share no scalar value, and together they hold
/// each one. `IncbLinker` and `IncbExtend` are overlays: a scalar value in
/// one of them is in a class of the partition too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakClass {
    Cr,
    Lf,
    Control,
    Extend,
    Zwj,
    SpacingMark,
    Prepend,
    RegionalIndicator,
    L,
    V,
    T,
    Lv,
    Lvt,
    ExtendedPictographic,
    IncbConsonant,
    Other,
    IncbLinker,
    IncbExtend,
}

impl BreakClass {
    /// Every class, in the order of its discriminant.
    pub const ALL: &'static [BreakClass] = &[
        BreakClass::Cr,
        BreakClass::Lf,
        BreakClass::Control,
        BreakClass::Extend,
        BreakClass::Zwj,
        BreakClass::SpacingMark,
        BreakClass::Prepend,
        BreakClass::RegionalIndicator,
        BreakClass::L,
        BreakClass::V,
        BreakClass::T,
        BreakClass::Lv,
        BreakClass::Lvt,
        BreakClass::ExtendedPictographic,
        BreakClass::IncbConsonant,
        BreakClass::Other,
        BreakClass::IncbLinker,
        BreakClass::IncbExtend,
    ];

    /// The spelling of the keyword that names the class.
    pub fn name(self) -> &'static str {
        match self {
            BreakClass::Cr => "cr",
            BreakClass::Lf => "lf",
            BreakClass::Control => "control",
            BreakClass::Extend => "extend",
            BreakClass::Zwj => "zwj",
            BreakClass::SpacingMark => "spacing-mark",
            BreakClass::Prepend => "prepend",
            BreakClass::RegionalIndicator => "regional-indicator",
            BreakClass::L => "l",
            BreakClass::V => "v",
            BreakClass::T => "t",
            BreakClass::Lv => "lv",
            BreakClass::Lvt => "lvt",
            BreakClass::ExtendedPictographic => "extended-pictographic",
            BreakClass::IncbConsonant => "incb-consonant",
            BreakClass::Other => "other",
            BreakClass::IncbLinker => "incb-linker",
            BreakClass::IncbExtend => "incb-extend",
        }
    }

    /// The class a keyword's spelling names.
    pub fn from_name(name: &str) -> Option<BreakClass> {
        Self::ALL.iter().copied().find(|class| class.name() == name)
    }

    /// Whether the class lies over the partition.
    pub fn is_overlay(self) -> bool {
        matches!(self, BreakClass::IncbLinker | BreakClass::IncbExtend)
    }
}

// `Ranges` indexes by discriminant, so `ALL` must list each class at its own.
const _: () = {
    let mut i = 0;
    while i < BreakClass::ALL.len() {
        assert!(BreakClass::ALL[i] as usize == i);
        i += 1;
    }
};

/// A run of scalar values, both ends included. Each end is a `char`, so no
/// range starts or ends on a surrogate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScalarRange {
    lo: char,
    hi: char,
}

impl ScalarRange {
    pub fn lo(self) -> char {
        self.lo
    }

    pub fn hi(self) -> char {
        self.hi
    }

    pub fn contains(self, c: char) -> bool {
        self.lo <= c && c <= self.hi
    }

    /// The scalar values of the range, ascending.
    pub fn chars(self) -> std::ops::RangeInclusive<char> {
        self.lo..=self.hi
    }
}

/// What one generation's tables say of one scalar value.
struct Facts {
    class: BreakClass,
    linker: bool,
    beside_linker: bool,
}

/// A function from a scalar value to its `Facts`, read from one vendored
/// generation. The match is exhaustive, so a generation whose tables name a
/// new category does not compile until that category has a class.
macro_rules! facts_of {
    ($generation:ident) => {
        |c: char| {
            use $generation::tables::grapheme::GraphemeCat::*;
            let class = match $generation::tables::grapheme::grapheme_category(c).2 {
                GC_Any => BreakClass::Other,
                GC_CR => BreakClass::Cr,
                GC_Control => BreakClass::Control,
                GC_Extend => BreakClass::Extend,
                GC_Extended_Pictographic => BreakClass::ExtendedPictographic,
                GC_InCB_Consonant => BreakClass::IncbConsonant,
                GC_L => BreakClass::L,
                GC_LF => BreakClass::Lf,
                GC_LV => BreakClass::Lv,
                GC_LVT => BreakClass::Lvt,
                GC_Prepend => BreakClass::Prepend,
                GC_Regional_Indicator => BreakClass::RegionalIndicator,
                GC_SpacingMark => BreakClass::SpacingMark,
                GC_T => BreakClass::T,
                GC_V => BreakClass::V,
                GC_ZWJ => BreakClass::Zwj,
            };
            Facts {
                class,
                linker: $generation::tables::is_incb_linker(c),
                beside_linker: $generation::tables::derived_property::InCB_Extend(c),
            }
        }
    };
}

/// The ranges of every class under one generation, at each class's
/// discriminant.
struct Ranges([Vec<ScalarRange>; BreakClass::ALL.len()]);

impl Ranges {
    /// File every scalar value under each class `facts` gives it.
    fn scan(facts: impl Fn(char) -> Facts) -> Ranges {
        let mut ranges = Ranges(std::array::from_fn(|_| Vec::new()));
        for c in '\0'..=char::MAX {
            let facts = facts(c);
            ranges.file(facts.class, c);
            if facts.linker {
                ranges.file(BreakClass::IncbLinker, c);
            }
            if facts.beside_linker {
                ranges.file(BreakClass::IncbExtend, c);
            }
        }
        ranges
    }

    /// File `c`, which is above every scalar value filed under `class` so
    /// far. A scalar value one above the last range's end extends that range.
    fn file(&mut self, class: BreakClass, c: char) {
        let ranges = &mut self.0[class as usize];
        match ranges.last_mut() {
            Some(last) if last.hi as u32 + 1 == c as u32 => last.hi = c,
            _ => ranges.push(ScalarRange { lo: c, hi: c }),
        }
    }
}

/// The scalar values of `class` under `generation`, as ascending ranges of
/// which no two touch.
pub fn break_ranges(class: BreakClass, generation: Generation) -> &'static [ScalarRange] {
    static G16: LazyLock<Ranges> = LazyLock::new(|| Ranges::scan(facts_of!(g16)));
    static G17: LazyLock<Ranges> = LazyLock::new(|| Ranges::scan(facts_of!(g17)));
    let ranges = match generation {
        Generation::G16 => &*G16,
        Generation::G17 => &*G17,
    };
    &ranges.0[class as usize]
}

#[cfg(test)]
mod tests;
