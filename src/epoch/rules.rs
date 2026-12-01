// audited: 2026-11-30
//! Epoch migration rule definitions.
//!
//! docs/epochs.md
//!
//! Each breaking change to Elle increments the epoch counter and adds
//! migration rules here. Rules are pure data so they can be consumed
//! by both the in-pipeline transformer and the `elle rewrite` CLI tool.

mod collect;
mod migrations;

pub use collect::{
    collapsed_renames, desugar_rules_in_range, flatten_clause_rules_in_range,
    flatten_rules_in_range, lexical_changes_in_range, migrations_in_range, millis_rules_in_range,
    removals_in_range, replace_rules_in_range, unwrap_rules_in_range,
};

use crate::reader::escape::StringEscapes;
use crate::reader::Token;
use std::fmt;

/// Current language epoch. Bump this when making a breaking change
/// and add a corresponding entry to the table in `migrations`.
pub const CURRENT_EPOCH: u64 = 22;

/// How a lexicon spells the splice. A `,` written before the spelling fuses
/// with it into the unquote-splicing token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Splice {
    /// `;x`, through epoch 20.
    Semicolon,
    /// `...x`, from epoch 21.
    Dots,
}

impl Splice {
    /// The text that spells the splice.
    pub(crate) fn spelling(self) -> &'static str {
        match self {
            Splice::Semicolon => ";",
            Splice::Dots => "...",
        }
    }
}

/// The epoch-gated lexer rules (docs/impl/lexicon.md). The lexer consults
/// a `Lexicon` instead of hard-coding these, so an epoch bump can change
/// tokenization itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lexicon {
    /// The character that starts a comment running to end of line. The
    /// lexer checks it before every other rule.
    pub(crate) comment_char: char,
    /// How the splice is spelled. A `;` that neither comments nor splices is
    /// a lex error, and so is a `#` that does not comment.
    pub(crate) splice: Splice,
    /// Which escapes a string literal accepts.
    pub(crate) string_escapes: StringEscapes,
}

impl Lexicon {
    /// The lexicon for the given epoch. Callers validate the epoch number
    /// first: the prescan and `extract_epoch` both reject epochs above
    /// [`CURRENT_EPOCH`].
    pub fn for_epoch(epoch: u64) -> Lexicon {
        debug_assert!(epoch <= CURRENT_EPOCH, "unregistered epoch {epoch}");
        Lexicon {
            comment_char: if epoch < 22 { '#' } else { ';' },
            splice: if epoch < 21 {
                Splice::Semicolon
            } else {
                Splice::Dots
            },
            string_escapes: if epoch < 13 {
                StringEscapes::Lenient
            } else {
                StringEscapes::Strict
            },
        }
    }

    /// The hint a lex error appends when an older epoch reads the text this
    /// lexicon refused: the declaration that restores that reading
    /// (docs/impl/lexicon.md). `reads` answers whether a lexicon reads the
    /// text. `None` when no older epoch reads it either.
    pub(crate) fn older_reading_hint(&self, reads: impl Fn(&Lexicon) -> bool) -> Option<String> {
        let epoch = (0..=CURRENT_EPOCH).rev().find(|&epoch| {
            let older = Lexicon::for_epoch(epoch);
            older != *self && reads(&older)
        })?;
        Some(format!(
            "; if this file targets epoch {epoch} or earlier, declare \
             (elle/epoch {epoch}) as its first form, then run `elle rewrite`"
        ))
    }

    /// The current epoch's lexicon.
    pub fn current() -> Lexicon {
        Lexicon::for_epoch(CURRENT_EPOCH)
    }

    /// The character that starts a comment under this lexicon.
    pub fn comment_char(&self) -> char {
        self.comment_char
    }

    /// The text that spells `token` — read under `self` from the source text
    /// `lexeme` — with its meaning intact under `target`. `None` when both
    /// lexicons spell it alike, which is every token whose rules did not move.
    ///
    /// This is the only place a token crosses between two lexicons, so
    /// `elle rewrite` and the lexer read the same fields and cannot drift
    /// apart (docs/impl/lexicon.md).
    ///
    /// A token `target` cannot spell at all is an error, not an unchanged
    /// token: leaving those bytes in place would keep a file that parses
    /// and means something else.
    pub(crate) fn respell(
        &self,
        token: &Token<'_>,
        lexeme: &str,
        target: &Lexicon,
    ) -> Result<Option<String>, String> {
        let moved = self.splice != target.splice;
        match token {
            // A comment is its run of introducers and the rest of the line.
            // Only the run belongs to the lexicon; the rest is the author's.
            Token::Comment(text) if self.comment_char != target.comment_char => {
                let body = text.trim_start_matches(self.comment_char);
                let run = text[..text.len() - body.len()].chars().count();
                let introducer = target.comment_char.to_string().repeat(run);
                Ok(Some(format!("{introducer}{body}")))
            }
            // The token holds the decoded string, so the escapes are read
            // from the source text.
            Token::String(_) if self.string_escapes != target.string_escapes => {
                self.string_escapes.respell(lexeme, target.string_escapes)
            }
            Token::Splice if moved => Ok(Some(target.splice.spelling().to_string())),
            Token::UnquoteSplicing if moved => Ok(Some(format!(",{}", target.splice.spelling()))),
            Token::Symbol(name) if moved && name.starts_with(target.splice.spelling()) => {
                Err(format!(
                    "the symbol `{name}` reads as a splice under the target lexicon; rename it"
                ))
            }
            _ => Ok(None),
        }
    }
}

/// A token-level change an epoch made, for the reader of a changelog.
///
/// The rewrite itself comes from `Lexicon::respell`; this only names the
/// change so `elle rewrite --list-rules` can show it under its epoch,
/// beside the tree rules (docs/impl/lexicon.md).
#[derive(Debug, Clone)]
pub struct LexicalChange {
    /// Short name, in the shape of a rule name: `comment-char`, `splice`.
    pub name: &'static str,
    /// Human-readable summary for changelogs and error messages.
    pub summary: &'static str,
}

/// A set of changes introduced at a given epoch.
#[derive(Debug, Clone)]
pub struct Migration {
    /// The epoch these rules migrate TO (from epoch - 1).
    pub epoch: u64,
    /// Human-readable summary for changelogs and error messages.
    pub summary: &'static str,
    /// The individual rules in this migration.
    pub rules: &'static [MigrationRule],
    /// The token-level changes in this migration. Non-empty exactly when
    /// this epoch's [`Lexicon`] differs from its predecessor's; a test
    /// pins the pairing.
    pub lexical: &'static [LexicalChange],
}

/// A single mechanical transformation.
#[derive(Debug, Clone)]
pub enum MigrationRule {
    /// Rename a symbol: all occurrences of `old` become `new`.
    Rename {
        old: &'static str,
        new: &'static str,
    },
    /// A form has been removed. Any occurrence of this symbol in head
    /// position of a list emits the provided error message.
    Remove {
        symbol: &'static str,
        message: &'static str,
    },
    /// Unwrap a call that wraps a single zero-arg lambda. Matches
    /// `(symbol (fn [] body...))` or `(symbol (fn () body...))` and
    /// replaces with `(begin body...)`. If the form doesn't match this
    /// pattern, produces a compile error with `message` (like Remove).
    Unwrap {
        symbol: &'static str,
        message: &'static str,
    },
    /// Replace a call form structurally. Matches `(symbol arg1 ... argN)`
    /// by head symbol and arity, then rewrites using a template with
    /// positional placeholders `$1`, `$2`, etc.
    Replace {
        symbol: &'static str,
        arity: usize,
        template: &'static str,
    },
    /// Flatten nested-pair binding vectors into flat alternating pairs.
    /// Matches `(symbol [[p1 v1] [p2 v2] ...] body...)` where the
    /// bindings container has children that are all 2-element lists/arrays,
    /// and splices each child's contents into the parent container.
    FlattenBindings { symbols: &'static [&'static str] },
    /// Flatten parenthesized clauses into flat pairs.
    /// Matches `(symbol <skip args> (test body) (test body) ...)` and
    /// splices each clause's contents flat. Multi-body arms get `(begin ...)`.
    /// `(else body)` in cond becomes just the body as a trailing default.
    FlattenClauses {
        symbols: &'static [&'static str],
        /// Number of leading args to skip (0 for cond, 1 for match — the value expr)
        skip: usize,
    },
    /// Replace a reader shorthand with the form it stands for: `...x` becomes
    /// `(splice x)`. An epoch declares this when it takes the shorthand's
    /// spelling away, so the rule always accompanies a lexical change.
    ///
    /// The rule names only the token. Which form the shorthand stands for is
    /// the reader's to say, and [`Token::shorthand_form`] says it, so an
    /// epoch can neither desugar a token that wraps nothing nor name the
    /// wrong form for one that does.
    ///
    /// Only `elle rewrite` consumes it. The shorthand and the form read to
    /// the same tree, so an old file compiles without any tree rewrite —
    /// which is also the condition an epoch must check before declaring one
    /// (docs/impl/lexicon.md).
    Desugar { shorthand: Token<'static> },
    /// Rewrite a duration a call gave in milliseconds as a `:timeout` in
    /// seconds. `arg` says where each call in `symbols` took the duration;
    /// `crate::epoch::seconds` says what each shape of it becomes.
    MillisToSeconds {
        symbols: &'static [&'static str],
        arg: TimeArg,
    },
    /// Fold a module of several forms into its last `fn` form. Runs after the
    /// table rules, and over a module alone; `crate::epoch::fold` reads the
    /// forms.
    FoldModule,
    /// Refuse a body across the epoch that binds a name from its def onward,
    /// where a function reads a name before the body's def of it. Changes no
    /// form. Runs last; `crate::epoch::forward` reads each body.
    DefsBeforeReads,
}

/// Where a call named by [`MigrationRule::MillisToSeconds`] gave its duration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeArg {
    /// The value after the `:timeout` keyword.
    Keyword,
    /// The last argument of a call with exactly `arity` arguments.
    /// `negative_unbounded` when the call read a negative duration as no
    /// bound.
    Last {
        arity: usize,
        negative_unbounded: bool,
    },
}

impl fmt::Display for TimeArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TimeArg::Keyword => write!(f, ":timeout in milliseconds → seconds"),
            TimeArg::Last {
                arity,
                negative_unbounded,
            } => {
                write!(f, "last of {arity} arguments → :timeout in seconds")?;
                if *negative_unbounded {
                    write!(f, ", a negative one → no bound")?;
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests;
