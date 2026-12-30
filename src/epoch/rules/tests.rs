// audited: 2026-12-30
//! Tests for the epoch rule tables, the collectors that read them, and the
//! lexical change each epoch whose lexicon moves declares.
//!
//! docs/epochs.md
//! docs/impl/lexicon.md

use super::*;
use std::collections::HashMap;

#[test]
fn the_table_holds_one_migration_per_epoch_in_order() {
    // The collectors filter by range and never sort, and a rename chains
    // only when its epochs come in order.
    let epochs: Vec<u64> = migrations_in_range(0, CURRENT_EPOCH)
        .map(|m| m.epoch)
        .collect();
    assert_eq!(epochs, (1..=CURRENT_EPOCH).collect::<Vec<_>>());
}

#[test]
fn epoch_17_carries_no_rule_and_its_summary_names_the_def_change() {
    // No rule can tell where a def stands before expansion. The
    // counter-factual carried one, which moved each def it could read.
    let found: Vec<&Migration> = migrations_in_range(16, 17).collect();
    let [epoch_17] = found[..] else {
        panic!("epoch 17 holds {} migrations", found.len());
    };
    assert!(epoch_17.rules.is_empty());
    assert!(epoch_17.lexical.is_empty());
    for words in ["directly in a body", "no rule"] {
        assert!(epoch_17.summary.contains(words), "{}", epoch_17.summary);
    }
}

#[test]
fn epoch_20_carries_no_rule_and_its_summary_names_the_pattern_change() {
    // No rule can find a binding pattern a macro rewrote, so the summary is
    // all `--list-rules` shows an author whose file breaks at epoch 20.
    let found: Vec<&Migration> = migrations_in_range(19, 20).collect();
    let [epoch_20] = found[..] else {
        panic!("epoch 20 holds {} migrations", found.len());
    };
    assert!(epoch_20.rules.is_empty());
    assert!(epoch_20.lexical.is_empty());
    for words in ["binding pattern", "parameter list"] {
        assert!(epoch_20.summary.contains(words), "{}", epoch_20.summary);
    }
}
#[test]
fn epochs_21_and_22_each_carry_one_lexical_change_and_no_tree_rule() {
    // Respelling carries both changes, so a tree rule would rewrite what a
    // rewrite of the tokens already wrote.
    let found: Vec<&Migration> = migrations_in_range(20, 22).collect();
    let [epoch_21, epoch_22] = found[..] else {
        panic!("epochs 21 and 22 hold {} migrations", found.len());
    };
    for (migration, words) in [(epoch_21, "..."), (epoch_22, "comment")] {
        assert!(migration.rules.is_empty(), "epoch {}", migration.epoch);
        assert_eq!(migration.lexical.len(), 1, "epoch {}", migration.epoch);
        assert!(migration.summary.contains(words), "{}", migration.summary);
    }
}

#[test]
fn test_empty_range() {
    let renames = collapsed_renames(0, 0);
    assert!(renames.is_empty());
}

#[test]
fn test_renames_through_current() {
    let renames = collapsed_renames(0, CURRENT_EPOCH);
    // epoch 2: print→println, newline→println
    // epoch 3: display→print
    // epoch 4: stream/{read,read-line,read-all,write,flush} → port/...
    assert_eq!(renames.get("print"), Some(&"println"));
    assert_eq!(renames.get("newline"), Some(&"println"));
    assert_eq!(renames.get("display"), Some(&"print"));
    assert_eq!(renames.get("stream/read-line"), Some(&"port/read-line"));
    assert_eq!(renames.get("stream/read"), Some(&"port/read"));
    assert_eq!(renames.get("stream/read-all"), Some(&"port/read-all"));
    assert_eq!(renames.get("stream/write"), Some(&"port/write"));
    assert_eq!(renames.get("stream/flush"), Some(&"port/flush"));
    // epoch 5: string-contains?→has?, string/contains?→has?
    assert_eq!(renames.get("string-contains?"), Some(&"has?"));
    assert_eq!(renames.get("string/contains?"), Some(&"has?"));
    // epoch 10: cons→pair, car→first, cdr→rest
    assert_eq!(renames.get("cons"), Some(&"pair"));
    assert_eq!(renames.get("car"), Some(&"first"));
    assert_eq!(renames.get("cdr"), Some(&"rest"));
    // epoch 11: sys/spawn→sys/spawn-vm, os/spawn→os/spawn-vm
    // (bare `spawn` is intentionally NOT renamed — it is also a local)
    assert_eq!(renames.get("spawn"), None);
    assert_eq!(renames.get("sys/spawn"), Some(&"sys/spawn-vm"));
    assert_eq!(renames.get("os/spawn"), Some(&"os/spawn-vm"));
    // epoch 12: coro/* → fiber/*, coroutine-* → fiber/*, etc.
    assert_eq!(renames.get("coro/resume"), Some(&"fiber/resume"));
    assert_eq!(renames.get("coro/status"), Some(&"fiber/status"));
    assert_eq!(renames.get("coro/done?"), Some(&"fiber/done?"));
    assert_eq!(renames.get("coro/value"), Some(&"fiber/value"));
    assert_eq!(renames.get("coroutine-resume"), Some(&"fiber/resume"));
    assert_eq!(renames.get("coroutine-status"), Some(&"fiber/status"));
    assert_eq!(renames.get("coroutine-done?"), Some(&"fiber/done?"));
    assert_eq!(renames.get("coroutine-value"), Some(&"fiber/value"));
    assert_eq!(renames.get("coroutine?"), Some(&"fiber?"));
    assert_eq!(renames.get("coro?"), Some(&"fiber?"));
    assert_eq!(renames.get("yield-from"), Some(&"yield*"));
    // epoch 19: the syntax operations, bare and under meta/
    // (src/epoch/transform/tests/syntax.rs checks each one)
    assert_eq!(renames.get("datum->syntax"), Some(&"syntax/<-datum"));
    assert_eq!(renames.get("meta/syntax-e"), Some(&"syntax/e"));
    assert_eq!(renames.get("syntax-first"), None);
    // epoch 23: the program's arguments
    // (src/epoch/transform/tests/arguments.rs)
    assert_eq!(renames.get("sys/args"), Some(&"*arguments*"));
    // 13 base renames (epochs 1–10) + 2 spawn (epoch 11) + 11 coro (epoch 12)
    // + 6 syntax operations (epoch 19) + 1 arguments (epoch 23)
    assert_eq!(renames.len(), 33);
}

#[test]
fn test_replace_rules_empty_range() {
    let replaces = replace_rules_in_range(0, 0);
    assert!(replaces.is_empty());
}

#[test]
fn test_replace_rules_epoch_1() {
    let replaces = replace_rules_in_range(0, 1);
    assert_eq!(replaces.len(), 9);
    // First rule should be assert-true
    assert_eq!(replaces[0].0, "assert-true");
}

#[test]
fn test_removals_epoch_2() {
    let removals = removals_in_range(0, CURRENT_EPOCH);
    assert!(removals.contains_key("write"));
    // epoch 12: coro/>iterator, coroutine->iterator, coroutine-next
    assert!(removals.contains_key("coro/>iterator"));
    assert!(removals.contains_key("coroutine->iterator"));
    assert!(removals.contains_key("coroutine-next"));
    // epoch 15: muffle
    assert!(removals.contains_key("muffle"));
    // epoch 16: include
    assert!(removals.contains_key("include"));
    assert_eq!(removals.len(), 6);
}

#[test]
fn test_flatten_rules_epoch_7() {
    let flattens = flatten_rules_in_range(0, CURRENT_EPOCH);
    assert!(flattens.contains(&"let"));
    assert!(flattens.contains(&"letrec"));
    assert!(flattens.contains(&"let*"));
    assert!(flattens.contains(&"if-let"));
    assert!(flattens.contains(&"when-let"));
    assert!(flattens.contains(&"when-ok"));
    assert_eq!(flattens.len(), 6);
}

#[test]
fn test_rename_chaining() {
    // Simulate chained renames manually
    let mut table: HashMap<&str, &str> = HashMap::new();

    // Epoch 1: A → B
    table.insert("A", "B");

    // Epoch 2: B → C — should update A → C
    let original = table.iter().find(|(_, v)| **v == "B").map(|(k, _)| *k);
    if let Some(original) = original {
        table.insert(original, "C");
    } else {
        table.insert("B", "C");
    }

    assert_eq!(table.get("A"), Some(&"C"));
    assert!(!table.contains_key("B"));
}

#[test]
fn every_desugar_rule_names_a_token_the_reader_wraps_a_form_in() {
    // The rule carries the token alone and reads the form from it, so a rule
    // naming a token that stands for no form has nothing to rewrite to. The
    // pass would refuse it at run time; this refuses it at test time, before
    // an epoch ships one.
    for shorthand in desugar_rules_in_range(0, CURRENT_EPOCH) {
        assert!(
            shorthand.shorthand_form().is_some(),
            "{shorthand:?} is not a reader shorthand"
        );
    }
}

#[test]
fn an_epoch_declares_a_lexical_change_exactly_when_its_lexicon_moves() {
    // The descriptor is what `--list-rules` prints under its epoch. A
    // lexicon that moves without one is a breaking change nothing tells the
    // author about; a descriptor without a moved lexicon describes a change
    // that did not happen.
    for epoch in 1..=CURRENT_EPOCH {
        let moved = Lexicon::for_epoch(epoch) != Lexicon::for_epoch(epoch - 1);
        let declared = lexical_changes_in_range(epoch - 1, epoch).next().is_some();
        assert_eq!(moved, declared, "epoch {epoch}");
    }
}

mod lexicon;
