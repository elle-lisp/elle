// audited: 2026-11-30
//! Which keyword spellings an expansion learns, and how often it walks a node to learn them.
//!
//! docs/impl/symbol.md

use super::*;
use crate::syntax::convert::LEARN_VISITS;
use crate::value::keyword::keyword_hash;

/// Whether `symbols` can spell the keyword `name`.
fn spelled(symbols: &SymbolTable, name: &str) -> bool {
    symbols.keyword_name(keyword_hash(name)) == Some(name)
}

/// The nodes of `syntax`, itself included.
fn node_count(syntax: &Syntax) -> u64 {
    1 + syntax.kind.children().iter().map(node_count).sum::<u64>()
}

#[test]
fn a_tree_handed_to_expand_spells_every_keyword_in_it() {
    // A quote's data is no code, so no expansion step enters it. The
    // counter-factual is learning at each step: the quoted keyword is lost.
    crate::value::arena::with_test_region(|| {
        let (mut expander, mut symbols, mut vm, arena) = setup();
        let form = read_syntax(arena, "(f :zz-call '(:zz-quoted))", "<test>").unwrap();
        expander.expand(form, &mut symbols, &mut vm).unwrap();
        assert!(spelled(&symbols, "zz-call"));
        assert!(spelled(&symbols, "zz-quoted"));
    });
}

#[test]
fn each_form_handed_to_expand_forms_spells_its_keywords() {
    crate::value::arena::with_test_region(|| {
        let (mut expander, mut symbols, mut vm, arena) = setup();
        let forms = crate::reader::read_syntax_all(arena, "[:zz-first] '[:zz-second]", "<test>");
        expander
            .expand_forms(forms.unwrap(), &mut symbols, &mut vm)
            .unwrap();
        assert!(spelled(&symbols, "zz-first"));
        assert!(spelled(&symbols, "zz-second"));
    });
}

#[test]
fn a_form_an_include_reads_spells_its_keywords() {
    // The file's forms never pass through `expand` or `expand_forms`, so the
    // include is an entry of its own.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("keywords.lisp");
    std::fs::write(&path, "'[:zz-included]").unwrap();
    crate::value::arena::with_test_region(|| {
        let (mut expander, mut symbols, mut vm, arena) = setup();
        let text = format!("(include-file {:?})", path.to_str().unwrap());
        let form = read_syntax(arena, &text, "<test>").unwrap();
        expander.expand(form, &mut symbols, &mut vm).unwrap();
        assert!(spelled(&symbols, "zz-included"));
    });
}

#[test]
fn an_expansion_visits_each_node_once_to_learn_its_keywords() {
    // Each level of the nest is a list and a call of a macro, so the walk
    // recurses through every level and runs a transformer at each. The
    // counter-factual is a walk at every step of the recursion: a node at
    // depth d is then visited d + 1 times, and the count grows as the square
    // of the depth.
    crate::value::arena::with_test_region(|| {
        let (mut expander, mut symbols, mut vm, arena) = setup();
        // The first call compiles the transformer, a tree of its own that the
        // count must not hold, so the warm-up call makes that compile here.
        for text in ["(defmacro two () 2)", "(two)"] {
            let form = read_syntax(arena, text, "<test>").unwrap();
            expander.expand(form, &mut symbols, &mut vm).unwrap();
        }
        let depth = 30;
        let text = format!("{}:zz-deep{}", "(f (two) ".repeat(depth), ")".repeat(depth));
        let form = read_syntax(arena, &text, "<test>").unwrap();
        LEARN_VISITS.with(|visits| visits.set(0));
        expander.expand(form, &mut symbols, &mut vm).unwrap();
        let visits = LEARN_VISITS.with(|visits| visits.get());
        assert_eq!(visits, node_count(&form), "one visit for each node read");
        assert!(spelled(&symbols, "zz-deep"));
    });
}
