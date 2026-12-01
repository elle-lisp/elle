// audited: 2026-11-30
// A literate document that `make doctest` runs must be able to reach the end of itself.
//
// docs/README.md
// docs/testing.md
//
// A document is a program, so a plugin it cannot load is a runtime condition,
// and the sanctioned answer to an unloadable optional dependency is to gate
// (docs/testing.md). A gate exits 0. So a document naming a plugin nothing
// builds is reported as passing by every `make doctest` job on every platform.
// None of the Elle below the import runs: the coverage disappears and nothing
// anywhere fails.
//
// These tests are the standing check on the two ways that happens: the plugin
// is never built, or it is named by a path that only one build profile has.
// Both cost a read of the Makefile and of each document. doctest_scope.rs
// checks the other half: that the recipe lists every document, and that each
// keeps its Elle where the reader runs it.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use crate::common::documents::doctest_documents;
use crate::common::{makefile_rules, repo_root};

/// Every cargo package `make TARGET` builds, following prerequisites.
///
/// The names come from the `-p NAME` of each `cargo` line, which is how this
/// Makefile asks for one package out of the workspace.
fn packages_built_by(target: &str) -> BTreeSet<String> {
    let rules = makefile_rules();
    let mut packages = BTreeSet::new();
    let mut pending = vec![target.to_string()];
    let mut seen = BTreeSet::new();

    while let Some(name) = pending.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some((prerequisites, recipe)) = rules.get(&name) else {
            continue;
        };
        pending.extend(prerequisites.split_whitespace().map(str::to_string));
        let mut words = recipe.split_whitespace();
        while let Some(word) = words.next() {
            if word == "-p" {
                if let Some(package) = words.next() {
                    packages.insert(package.to_string());
                }
            }
        }
    }
    packages
}

/// The Elle a document actually executes: its `lisp`/`elle` fences, with the
/// comments dropped so a commented-out example is not read as a live one. The
/// comment character is the one the document's epoch reads.
fn executable_elle(document: &PathBuf) -> String {
    let source = fs::read_to_string(document).expect("read a doctest document");
    let name = document.to_string_lossy();
    let epoch = elle::reader::prescanned_epoch_for(&source, &name).expect("a known epoch");
    let comment = elle::epoch::rules::Lexicon::for_epoch(epoch).comment_char();
    let mut out = String::new();
    for line in elle::reader::strip_markdown(&source).lines() {
        let mut in_string = false;
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' if in_string => {
                    out.push(c);
                    if let Some(escaped) = chars.next() {
                        out.push(escaped);
                    }
                    continue;
                }
                '"' => in_string = !in_string,
                c if c == comment && !in_string => break,
                _ => {}
            }
            out.push(c);
        }
        out.push('\n');
    }
    out
}

/// Every string literal in `code` that opens with `opening`, without it.
fn literals_starting_with(code: &str, opening: &str) -> Vec<String> {
    let needle = format!("\"{opening}");
    code.match_indices(&needle)
        .filter_map(|(at, _)| {
            let rest = &code[at + needle.len()..];
            rest.split_once('"').map(|(body, _)| body.to_string())
        })
        .collect()
}

/// The documents, paired with the Elle they run.
fn documents_and_code() -> Vec<(PathBuf, String)> {
    doctest_documents()
        .into_iter()
        .map(|document| {
            let code = executable_elle(&document);
            (document, code)
        })
        .collect()
}

// `make doctest` gates four PR jobs on three platforms, and a document whose
// plugin was never built passes all four having run nothing below its import.
// The counter-factual: drop the `myplugin` prerequisite from the `doctest`
// target and `make doctest` still exits 0 — with docs/cookbook/plugins.md
// failing to import, docs/testing.md gating itself out, and every form after
// each import unexecuted.
#[test]
fn every_plugin_a_literate_document_imports_is_built_by_the_doctest_target() {
    let built = packages_built_by("doctest");
    let root = repo_root();
    let manifest =
        fs::read_to_string(root.join("Cargo.toml")).expect("read the workspace manifest");

    let mut imported = BTreeSet::new();
    for (document, code) in documents_and_code() {
        for plugin in literals_starting_with(&code, "plugin/") {
            let package = format!("elle-{plugin}");
            assert!(
                built.contains(&package),
                "{} imports `plugin/{plugin}`, so it needs {package} in \
                 target/<profile>/. Nothing `make doctest` runs builds it, so the \
                 import fails and every form below it in that document is dead. \
                 A document that shows a plugin the build does not make takes it \
                 as a parameter instead (docs/README.md).",
                document.display()
            );
            assert!(
                manifest.contains(&format!("\"demos/{plugin}\"")),
                "{package} is built for the doctest gate but is not a member of the \
                 workspace in Cargo.toml, so its library never lands in the \
                 target/<profile>/ directory `import` searches."
            );
            imported.insert(plugin);
        }
    }

    assert!(
        !imported.is_empty(),
        "no literate document imports a plugin. Either the extraction stopped \
         working or the documents stopped covering plugin loading — teach this \
         test the new shape rather than letting it pass by matching nothing."
    );
}

// The other way the gate goes quiet. `import/load-plugin` takes the path as
// written, so `target/release/libX.so` resolves only under a release build;
// `make doctest` on a debug binary loads nothing and the document gates itself
// out. `import` picks the running binary's profile instead (docs/testing.md).
#[test]
fn no_literate_document_loads_a_native_library_by_a_written_out_path() {
    for (document, code) in documents_and_code() {
        for (at, _) in code.match_indices("(import/load-plugin") {
            let Some((_, rest)) = code[at..].split_once('"') else {
                continue;
            };
            let Some((path, _)) = rest.split_once('"') else {
                continue;
            };
            // A library named outside `target/` names no build profile: a
            // document that shows a denial loads a path nothing builds.
            let library =
                path.ends_with(".so") || path.ends_with(".dylib") || path.ends_with(".dll");
            assert!(
                !(library && path.contains("target/")),
                "{} loads `{path}` by path. The path names one build profile, so \
                 the document runs its real body under that profile and gates \
                 itself out under the other. Import it as `plugin/NAME`.",
                document.display()
            );
        }
    }
}
