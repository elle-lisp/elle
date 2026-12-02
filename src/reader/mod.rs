// audited: 2026-12-01
//! The reader's entry points: prescan a source's epoch, lex it under that
//! epoch's lexicon, and parse the tokens into syntax trees or values.
//!
//! docs/impl/reader.md
//! docs/impl/lexicon.md

pub(crate) mod escape;
mod lexer;
mod names;
mod numeric;
mod parser;
mod syntax;
mod token;

// Re-export public API
pub use lexer::Lexer;
pub(crate) use names::name_stands_alone;
pub use parser::Reader;
pub use syntax::SyntaxReader;
pub use token::{OwnedToken, SourceLoc, Token, TokenWithLoc, UNKNOWN_FILE};

use std::borrow::Cow;

use crate::epoch::rules::Lexicon;
use crate::error::{LError, LResult};
use crate::symbol::SymbolTable;
use crate::syntax::Syntax;
use crate::value::Value;

/// The byte length of a leading shebang line, including its newline.
///
/// A shebang (`#!/usr/bin/env elle`) belongs to the operating system, not to
/// Elle, so it never reaches the lexer. Everything that translates between
/// original-source offsets and lexer offsets — the reader, the prescan, the
/// epoch detector, the rewriter, the formatter — measures the gap with this,
/// so they cannot disagree about where Elle's text begins.
pub fn shebang_len(input: &str) -> usize {
    if input.starts_with("#!") {
        input.find('\n').map(|i| i + 1).unwrap_or(input.len())
    } else {
        0
    }
}

/// The source the lexer sees: everything after a shebang line.
fn strip_shebang(input: &str) -> &str {
    &input[shebang_len(input)..]
}

/// The lexicon that tokenizes `input` (docs/impl/lexicon.md).
///
/// Pass the original source: the prescan skips a shebang itself, and it
/// must read the declaration before any rule the declaration selects has
/// been applied to the text.
pub(crate) fn lexicon_for(input: &str) -> LResult<Lexicon> {
    Ok(Lexicon::for_epoch(crate::epoch::prescan_epoch(input)?))
}

/// Main public entry point for reading Lisp code from a string. The result is
/// born in a fresh region on `heap` (the caller's instance heap — an embedder
/// passes `runtime.heap()`), escaping value-based to the caller.
pub fn read_str(
    input: &str,
    heap: &mut crate::value::fiberheap::FiberHeap,
    symbols: &mut SymbolTable,
) -> LResult<Value> {
    let lexicon = lexicon_for(input)?;
    let mut lexer = Lexer::new(strip_shebang(input)).in_lexicon(lexicon);
    let mut tokens = Vec::new();
    let mut locations = Vec::new();

    while let Some(token_with_loc) = lexer.next_token_with_loc()? {
        tokens.push(OwnedToken::from(token_with_loc.token));
        locations.push(token_with_loc.loc);
    }

    if tokens.is_empty() {
        return Err(LError::syntax_error("No input", None));
    }

    let mut reader = Reader::with_locations(tokens, locations);
    // The read's allocation capability over a fresh region on the caller's heap
    // (docs/impl/region/ctx.md — explicit region). The returned Value lives in
    // this region and escapes to the caller value-based; the caller owns its
    // lifetime (this entry point runs no per-read teardown).
    let region = heap.new_runtime_region();
    let mut ctx = crate::primitives::ctx::Alloc::with_region(region, heap);
    reader.read(&mut ctx, symbols)
}

/// Tokenized source ready for the syntax parser.
struct LexedTokens {
    tokens: Vec<OwnedToken>,
    locations: Vec<SourceLoc>,
    lengths: Vec<usize>,
    byte_offsets: Vec<usize>,
}

/// Lex source into tokens with source locations and byte offsets, under the
/// lexicon its own epoch declaration selects.
fn lex_all(input: &str, source_name: &str) -> LResult<LexedTokens> {
    let lexicon =
        lexicon_for(input).map_err(|e| e.with_location(SourceLoc::new(source_name, 1, 1)))?;
    lex_all_under(input, source_name, lexicon)
}

/// Lex source into tokens with source locations and byte offsets, under an
/// explicit lexicon.
fn lex_all_under(input: &str, source_name: &str, lexicon: Lexicon) -> LResult<LexedTokens> {
    let mut lexer = Lexer::with_file(strip_shebang(input), source_name).in_lexicon(lexicon);
    let mut tokens = Vec::new();
    let mut locations = Vec::new();
    let mut lengths = Vec::new();
    let mut byte_offsets = Vec::new();

    while let Some(twl) = lexer.next_token_with_loc()? {
        tokens.push(OwnedToken::from(twl.token));
        locations.push(twl.loc);
        lengths.push(twl.len);
        byte_offsets.push(twl.byte_offset);
    }

    Ok(LexedTokens {
        tokens,
        locations,
        lengths,
        byte_offsets,
    })
}

/// Parse source code into a Syntax tree, born in `arena`
pub fn read_syntax(
    arena: crate::syntax::SyntaxArena,
    input: &str,
    source_name: &str,
) -> LResult<Syntax> {
    let lex = lex_all(input, source_name)?;

    if lex.tokens.is_empty() {
        return Err(LError::syntax_error("No input", None));
    }

    let mut parser = SyntaxReader::with_byte_offsets(
        lex.tokens,
        lex.locations,
        lex.lengths,
        lex.byte_offsets,
        arena,
    );
    let result = parser.read()?;

    if let Some(err) = parser.check_exhausted() {
        return Err(err);
    }

    Ok(result)
}

/// Parse source code into multiple Syntax trees, born in `arena`
pub fn read_syntax_all(
    arena: crate::syntax::SyntaxArena,
    input: &str,
    source_name: &str,
) -> LResult<Vec<Syntax>> {
    parse_all(lex_all(input, source_name)?, arena)
}

/// Parse source code into multiple Syntax trees under the current epoch's
/// lexicon, whatever the text declares (docs/impl/lexicon.md).
///
/// The REPL reads this way. A declaration pasted at the prompt is a form in
/// the session, not a choice of lexer for the prompt that follows it.
pub fn read_syntax_all_current(
    arena: crate::syntax::SyntaxArena,
    input: &str,
    source_name: &str,
) -> LResult<Vec<Syntax>> {
    read_syntax_all_in(arena, input, source_name, Lexicon::current())
}

/// Parse source code into multiple Syntax trees under `lexicon`, whatever
/// the text declares. `elle rewrite --from` reads an undeclared file so.
pub(crate) fn read_syntax_all_in(
    arena: crate::syntax::SyntaxArena,
    input: &str,
    source_name: &str,
    lexicon: Lexicon,
) -> LResult<Vec<Syntax>> {
    parse_all(lex_all_under(input, source_name, lexicon)?, arena)
}

/// Parse a lexed token stream into every form it holds.
fn parse_all(lex: LexedTokens, arena: crate::syntax::SyntaxArena) -> LResult<Vec<Syntax>> {
    if lex.tokens.is_empty() {
        return Ok(Vec::new());
    }

    let mut parser = SyntaxReader::with_byte_offsets(
        lex.tokens,
        lex.locations,
        lex.lengths,
        lex.byte_offsets,
        arena,
    );
    parser.read_all()
}

/// The code of a document's ```lisp and ```elle fences, each byte at the
/// offset it has in `source`. Every other character becomes spaces of its
/// width and every line break stays, so a line, a column and a byte offset
/// name one place in both texts.
pub fn strip_markdown(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    for (_, line, code) in fence_lines(source) {
        if code {
            out.push_str(line);
            continue;
        }
        for c in line.chars() {
            match c {
                '\n' | '\r' => out.push(c),
                _ => out.extend(std::iter::repeat_n(' ', c.len_utf8())),
            }
        }
    }
    out
}

/// The byte offset of the first line inside a document's first ```lisp or
/// ```elle fence, where `elle rewrite` puts an epoch declaration.
pub(crate) fn markdown_code_start(source: &str) -> Option<usize> {
    let mut opened = false;
    for (offset, _, _) in fence_lines(source) {
        if opened {
            return Some(offset);
        }
        opened = fence_mark(source, offset) == Some(true);
    }
    opened.then_some(source.len())
}

/// Each line of `source` with its line break, its byte offset, and whether
/// it is code inside a ```lisp or ```elle fence.
fn fence_lines(source: &str) -> impl Iterator<Item = (usize, &str, bool)> {
    let mut in_code = false;
    let mut offset = 0;
    source.split_inclusive('\n').map(move |line| {
        let at = offset;
        offset += line.len();
        match fence_mark(source, at) {
            Some(true) if !in_code => in_code = true,
            Some(_) if in_code => in_code = false,
            _ => return (at, line, in_code),
        }
        (at, line, false)
    })
}

/// Whether the line at `offset` opens an Elle fence (`Some(true)`), is
/// another fence mark (`Some(false)`), or is no fence mark at all.
fn fence_mark(source: &str, offset: usize) -> Option<bool> {
    let line = source[offset..].lines().next().unwrap_or("").trim();
    line.starts_with("```")
        .then(|| line == "```lisp" || line == "```elle")
}

/// The s-expression text inside `input`: a literate document contributes
/// only its fenced code, everything else contributes itself. One home for
/// the rule, so the epoch prescan reads exactly the bytes the lexer will.
pub(crate) fn sexp_text<'a>(input: &'a str, source_name: &str) -> Cow<'a, str> {
    if source_name.ends_with(".md") {
        Cow::Owned(strip_markdown(input))
    } else {
        Cow::Borrowed(input)
    }
}

/// The epoch whose lexicon tokenizes `input` under `source_name` — the same
/// choice [`read_syntax_all_for`] makes (docs/impl/lexicon.md). The pipeline
/// compares this against the declaration in the parsed tree.
pub fn prescanned_epoch_for(input: &str, source_name: &str) -> LResult<u64> {
    crate::epoch::prescan_epoch(&sexp_text(input, source_name))
}

/// Parse every form of a source as s-expressions. A source named `.md`
/// contributes only the code of its fences.
pub fn read_syntax_all_for(
    arena: crate::syntax::SyntaxArena,
    input: &str,
    source_name: &str,
) -> LResult<Vec<Syntax>> {
    read_syntax_all(arena, &sexp_text(input, source_name), source_name)
}

#[cfg(test)]
mod tests;
