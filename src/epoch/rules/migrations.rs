// audited: 2026-12-30
//! Every registered migration, ordered by epoch: the data one epoch bump adds.
//!
//! docs/epochs.md

mod early;

use super::{LexicalChange, Migration, MigrationRule, TimeArg};

/// All registered migrations, ordered by epoch: those of epochs 1 to 12,
/// then [`LATER`].
pub(super) fn all() -> impl Iterator<Item = &'static Migration> {
    early::EARLY.iter().chain(LATER)
}

/// The migrations from epoch 13 on, ordered by epoch.
///
/// When bumping [`super::CURRENT_EPOCH`], add a new entry here describing
/// the breaking changes. Renames are applied mechanically; removals
/// produce compile errors that tell the user what to do instead;
/// replacements rewrite call forms structurally using templates.
static LATER: &[Migration] = &[
    Migration {
        epoch: 13,
        summary: "string escapes: \\0, \\xHH and \\u{…} read as characters, and any other \
                  escape is a read error",
        rules: &[],
        lexical: &[LexicalChange {
            name: "string-escapes",
            summary: "a string reads \\0, \\xHH from 00 to 7f, and \\u{…}, and refuses any \
                      other escape; each escape whose meaning moved becomes the text epoch 12 \
                      read from it",
        }],
    },
    Migration {
        epoch: 14,
        summary: "durations in seconds: every call that waits takes :timeout in seconds, \
                  beside a new :deadline",
        rules: &[
            MigrationRule::MillisToSeconds {
                symbols: &[
                    "port/read",
                    "port/read-line",
                    "port/read-exact",
                    "port/read-all",
                    "port/write",
                    "port/flush",
                    "port/open",
                    "port/open-bytes",
                    "port/set-options",
                    "stream/read",
                    "stream/write",
                    "stream/flush",
                    "tcp/accept",
                    "tcp/connect",
                    "tcp/connect-ip",
                    "unix/accept",
                    "unix/connect",
                    "udp/send-to",
                    "udp/recv-from",
                ],
                arg: TimeArg::Keyword,
            },
            MigrationRule::MillisToSeconds {
                symbols: &["sys/join", "os/join", "chan/select", "chan/wait-ready"],
                arg: TimeArg::Last {
                    arity: 2,
                    negative_unbounded: false,
                },
            },
            MigrationRule::MillisToSeconds {
                symbols: &["io/wait"],
                arg: TimeArg::Last {
                    arity: 2,
                    negative_unbounded: true,
                },
            },
            MigrationRule::MillisToSeconds {
                symbols: &["ev/step"],
                arg: TimeArg::Last {
                    arity: 1,
                    negative_unbounded: true,
                },
            },
            MigrationRule::MillisToSeconds {
                symbols: &["ev/shutdown"],
                arg: TimeArg::Last {
                    arity: 1,
                    negative_unbounded: false,
                },
            },
            // `(ev/step)` did not wait, and a step with no bound now does.
            MigrationRule::Replace {
                symbol: "ev/step",
                arity: 0,
                template: "(ev/step :timeout 0)",
            },
        ],
        lexical: &[],
    },
    Migration {
        epoch: 15,
        summary: "one form per signal concept: (silent!) for (silence), (bound p ||) for \
                  (silence p), squelch takes its spec first, and muffle goes",
        rules: &[
            MigrationRule::Replace {
                symbol: "silence",
                arity: 0,
                template: "(silent!)",
            },
            MigrationRule::Replace {
                symbol: "silence",
                arity: 1,
                template: "(bound $1 ||)",
            },
            // The template keeps its head, so the walk rewrites a matched form
            // once and then descends into its elements.
            MigrationRule::Replace {
                symbol: "squelch",
                arity: 2,
                template: "(squelch $2 $1)",
            },
            MigrationRule::Remove {
                symbol: "muffle",
                message: "a boundary belongs to the caller; wrap the closure with \
                          (squelch spec f) where it is called",
            },
        ],
        lexical: &[],
    },
    Migration {
        epoch: 16,
        summary: "import-file goes: (import path) for (import-file path), include of a spec \
                  goes, and a module is one form: an old module folds into its last fn form",
        rules: &[
            // A call, not a rename: `import` is a macro, so an `import-file`
            // passed as a value has no spelling and stays as written.
            MigrationRule::Replace {
                symbol: "import-file",
                arity: 1,
                template: "(import $1)",
            },
            MigrationRule::Remove {
                symbol: "include",
                message: "a compile resolves no spec; write (include-file \"path\"), the path \
                          relative to this file",
            },
            MigrationRule::FoldModule,
        ],
        lexical: &[],
    },
    Migration {
        epoch: 17,
        summary: "a def binds only directly in a body, a change no rule can carry: \
                  the compiler refuses a def anywhere else",
        rules: &[],
        lexical: &[],
    },
    Migration {
        epoch: 18,
        summary: "a name exists from its def onward: a function that reads a name \
                  before its body's def of it is refused",
        rules: &[MigrationRule::DefsBeforeReads],
        lexical: &[],
    },
    Migration {
        epoch: 19,
        summary: "the syntax operations move under syntax/: syntax/->datum for \
                  syntax->datum, syntax/<-datum for datum->syntax, syntax/e for syntax-e; \
                  the bare names and the meta/ spellings go; syntax->list, syntax-first, \
                  syntax-rest and the kind predicates go, for syntax/children and \
                  syntax/kind; and \
                  three changes no rule can carry: if-let's else form sees every name, \
                  read and syntax/->datum answer a struct or set literal as its value, \
                  and a macro receives an atom argument as a syntax object",
        rules: &[
            rename("syntax->datum", "syntax/->datum"),
            rename("meta/syntax->datum", "syntax/->datum"),
            rename("datum->syntax", "syntax/<-datum"),
            rename("meta/datum->syntax", "syntax/<-datum"),
            rename("syntax-e", "syntax/e"),
            rename("meta/syntax-e", "syntax/e"),
        ],
        lexical: &[],
    },
    Migration {
        epoch: 20,
        summary: "a binding pattern and a parameter list are not expanded: a list pattern \
                  whose head names a macro binds that name, a change no rule can carry",
        rules: &[],
        lexical: &[],
    },
    Migration {
        epoch: 21,
        summary: "the splice is spelled ...: ...xs for ;xs and ,...xs for ,;xs, and a ; \
                  that starts no comment is a read error",
        rules: &[],
        lexical: &[LexicalChange {
            name: "splice",
            summary: "each ; splice becomes ..., set apart from an atom it touches, and each \
                      ,; becomes ,...; a symbol that starts with ... is refused",
        }],
    },
    Migration {
        epoch: 22,
        summary: "; starts a comment, and a # that starts a token is reserved for dispatch",
        rules: &[],
        lexical: &[LexicalChange {
            name: "comment-char",
            summary: "a comment's leading run of # becomes the same run of ;",
        }],
    },
    Migration {
        epoch: 23,
        summary: "the parameter *arguments* holds the program's arguments, and \
                  sys/args goes: a read of the parameter is not :ambient",
        rules: &[rename("sys/args", "*arguments*")],
        lexical: &[],
    },
];

/// The rule that renames `old` to `new`.
const fn rename(old: &'static str, new: &'static str) -> MigrationRule {
    MigrationRule::Rename { old, new }
}
