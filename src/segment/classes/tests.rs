// audited: 2026-12-21
//! Tests of the break classes: each generation's ranges against its own segmenter, and the vendored 17.0 tables against the dependency.
//!
//! docs/unicode.md

use super::{break_ranges, BreakClass};
use crate::segment::{grapheme_count, Generation};

/// The classes that share no code point.
fn partition() -> impl Iterator<Item = BreakClass> {
    BreakClass::ALL
        .iter()
        .copied()
        .filter(|class| !class.is_overlay())
}

fn holds(class: BreakClass, gen: Generation, c: char) -> bool {
    break_ranges(class, gen).iter().any(|r| r.contains(c))
}

/// The 17.0 classes come from a vendored copy of the tables the dependency
/// segments with, because the dependency keeps its own private. When this
/// fails, the Cargo pin moved: roll the generations as src/segment.rs says.
#[test]
fn the_vendored_newest_tables_are_the_dependencys_version() {
    assert_eq!(
        crate::segment::g17::tables::UNICODE_VERSION,
        unicode_segmentation::UNICODE_VERSION
    );
    assert_eq!(
        crate::segment::g17::tables::UNICODE_VERSION,
        Generation::NEWEST.version()
    );
}

/// After a letter, a scalar value joins the cluster when its class is
/// Extend, ZWJ or SpacingMark, and starts a cluster otherwise. Every scalar
/// value of each generation is checked against that generation's segmenter.
/// The counter-factual: a g17 vendored from another release of the crate
/// carries the same version triple only by luck, and passes every test of
/// shape below.
#[test]
fn each_generations_classes_agree_with_its_segmenter() {
    for gen in Generation::ALL {
        let mut joins = vec![false; char::MAX as usize + 1];
        for class in [BreakClass::Extend, BreakClass::Zwj, BreakClass::SpacingMark] {
            for range in break_ranges(class, *gen) {
                for c in range.chars() {
                    joins[c as usize] = true;
                }
            }
        }
        let mut s = String::new();
        for c in '\0'..=char::MAX {
            s.clear();
            s.push('a');
            s.push(c);
            let want = if joins[c as usize] { 1 } else { 2 };
            assert_eq!(
                grapheme_count(&s, *gen),
                want,
                "U+{:04X} after a letter, under {:?}",
                c as u32,
                gen
            );
        }
    }
}

#[test]
fn each_scalar_value_is_in_one_class_of_the_partition() {
    for gen in Generation::ALL {
        let mut classes = vec![0u8; char::MAX as usize + 1];
        for class in partition() {
            for range in break_ranges(class, *gen) {
                for c in range.chars() {
                    classes[c as usize] += 1;
                }
            }
        }
        for (cp, count) in classes.iter().enumerate() {
            let want = u8::from(char::from_u32(cp as u32).is_some());
            assert_eq!(*count, want, "U+{:04X} under {:?}", cp, gen);
        }
    }
}

/// A class's ranges ascend, and two that touch are one range. The
/// counter-factual: the tables cut a gap between two rows at each multiple
/// of 0x80, so a walk of their answers gives `:other` in pieces.
#[test]
fn the_ranges_of_a_class_ascend_and_never_touch() {
    for gen in Generation::ALL {
        for class in BreakClass::ALL {
            let ranges = break_ranges(*class, *gen);
            assert!(!ranges.is_empty(), "{:?} under {:?}", class, gen);
            for range in ranges {
                assert!(range.lo() <= range.hi(), "{:?} under {:?}", class, gen);
            }
            for pair in ranges.windows(2) {
                assert!(
                    pair[0].hi() as u32 + 1 < pair[1].lo() as u32,
                    "{:?} under {:?}: U+{:04X} then U+{:04X}",
                    class,
                    gen,
                    pair[0].hi() as u32,
                    pair[1].lo() as u32
                );
            }
        }
    }
}

/// U+10EFA is Extend in the 17.0 tables and unassigned in 16.0, so a
/// `break_ranges` that answers one generation for both fails here.
#[test]
fn the_generations_file_a_new_extend_apart() {
    let c = '\u{10EFA}';
    assert!(holds(BreakClass::Extend, Generation::G17, c));
    assert!(!holds(BreakClass::Other, Generation::G17, c));
    assert!(holds(BreakClass::Other, Generation::G16, c));
    assert!(!holds(BreakClass::Extend, Generation::G16, c));
}

#[test]
fn an_overlay_lies_over_the_partition() {
    for gen in Generation::ALL {
        let virama = '\u{94D}';
        assert!(holds(BreakClass::Extend, *gen, virama));
        assert!(holds(BreakClass::IncbLinker, *gen, virama));
        assert!(!holds(BreakClass::IncbExtend, *gen, virama));
        let zwj = '\u{200D}';
        assert!(holds(BreakClass::Zwj, *gen, zwj));
        assert!(holds(BreakClass::IncbExtend, *gen, zwj));
        assert!(holds(BreakClass::IncbConsonant, *gen, '\u{915}'));
    }
}

#[test]
fn a_name_finds_its_class_and_no_other() {
    for class in BreakClass::ALL {
        assert_eq!(BreakClass::from_name(class.name()), Some(*class));
    }
    let mut names: Vec<&str> = BreakClass::ALL.iter().map(|class| class.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(
        names.len(),
        BreakClass::ALL.len(),
        "two classes share a name"
    );
    assert_eq!(BreakClass::from_name("vowel"), None);
    assert_eq!(BreakClass::from_name("CR"), None);
}
