// audited: 2026-12-01
//! The s-expression lexer: source text to tokens with spans, under the rules
//! an epoch's lexicon selects.
//!
//! docs/impl/reader.md
//! docs/impl/lexicon.md

use super::token::{SourceLoc, Token, TokenWithLoc, UNKNOWN_FILE};
use crate::epoch::rules::{Lexicon, Splice};
use crate::error::{LError, LResult};

/// Whether `c` is a Lisp delimiter: a character that ends a symbol.
#[inline]
fn is_delimiter(c: char) -> bool {
    matches!(
        c,
        '(' | ')' | '[' | ']' | '{' | '}' | '\'' | '`' | ',' | ':' | '@' | ';' | '|'
    )
}

/// Check if a character can start a symbol name (for qualified name parsing).
/// Used to determine if `module:name` should be read as a single qualified symbol.
#[inline]
fn is_symbol_start(c: char) -> bool {
    c.is_alphabetic() || matches!(c, '_' | '-' | '+' | '*' | '/' | '!' | '?' | '<' | '>' | '=')
}

pub struct Lexer<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
    line: usize,
    col: usize,
    file: String,
    lexicon: Lexicon,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Lexer::with_file(input, UNKNOWN_FILE)
    }

    pub fn with_file(input: &'a str, file: impl Into<String>) -> Self {
        Lexer {
            input,
            bytes: input.as_bytes(),
            pos: 0,
            line: 1,
            col: 1,
            file: file.into(),
            lexicon: Lexicon::current(),
        }
    }

    /// Lex under `lexicon` instead of the current epoch's
    /// (docs/impl/lexicon.md). The reader's epoch prescan picks it. This
    /// is a builder rather than a third constructor so that a caller who
    /// also needs a file name (`with_file`) can have both.
    pub fn in_lexicon(mut self, lexicon: Lexicon) -> Self {
        self.lexicon = lexicon;
        self
    }

    fn get_loc(&self) -> SourceLoc {
        SourceLoc::new(&self.file, self.line, self.col)
    }

    /// Bundle `token` with the span running from `start_pos` to the cursor's
    /// current position. Every arm of `next_token_with_loc` captures `loc` and
    /// `start_pos` before consuming the lexeme and then calls this once it has
    /// advanced past it, so the `len = pos - start_pos`, `byte_offset =
    /// start_pos` relationship lives here rather than being re-derived (and
    /// re-typo'd) at each of the ~28 token sites.
    fn spanned(&self, token: Token<'a>, loc: SourceLoc, start_pos: usize) -> TokenWithLoc<'a> {
        TokenWithLoc::new(token, loc, self.pos - start_pos, start_pos)
    }

    pub(super) fn current(&self) -> Option<char> {
        if self.pos >= self.bytes.len() {
            return None;
        }
        // Decode UTF-8 character at current position
        let byte = self.bytes[self.pos];
        if byte < 128 {
            Some(byte as char)
        } else {
            // Multi-byte UTF-8 character
            self.input[self.pos..].chars().next()
        }
    }

    pub(super) fn advance(&mut self) -> Option<char> {
        let c = self.current();
        if let Some(ch) = c {
            if ch == '\n' {
                self.line += 1;
                self.col = 1;
            } else {
                self.col += 1;
            }
            self.pos += ch.len_utf8();
        }
        c
    }

    pub(super) fn peek(&self, offset: usize) -> Option<char> {
        if self.pos + offset >= self.bytes.len() {
            return None;
        }
        let byte_pos = self.pos + offset;
        let byte = self.bytes[byte_pos];
        if byte < 128 {
            Some(byte as char)
        } else {
            self.input[byte_pos..].chars().next()
        }
    }

    /// Get a slice of the original input from start to current position
    fn slice(&self, start: usize, end: usize) -> &'a str {
        &self.input[start..end]
    }

    fn skip_whitespace(&mut self) {
        while let Some(c) = self.current() {
            if c.is_whitespace() {
                self.advance();
            } else {
                break;
            }
        }
    }

    /// Read a comment starting at the current comment character.
    /// Returns the full comment text including its prefix character.
    /// Leaves the lexer positioned after the newline (or at EOF).
    fn read_comment(&mut self) -> String {
        let mut text = String::new();
        // The caller guarantees current() == Some(self.lexicon.comment_char)
        while let Some(c) = self.advance() {
            text.push(c);
            if c == '\n' {
                break;
            }
        }
        text
    }

    /// Read the string literal that opens at `start`.
    fn read_string(&mut self, start: &SourceLoc) -> LResult<String> {
        self.advance(); // skip opening quote
        let mut s = String::new();
        loop {
            match self.current() {
                None => return Err(LError::syntax_error_at(start, "Unterminated string")),
                Some('"') => {
                    self.advance();
                    return Ok(s);
                }
                Some('\\') => {
                    let loc = self.get_loc();
                    self.advance();
                    let input = self.input;
                    let after = &input[self.pos..];
                    let escape = self
                        .lexicon
                        .string_escapes
                        .decode(after)
                        .map_err(|e| self.escape_error(e, &loc, after))?;
                    s.push(escape.ch);
                    // Step a char at a time, so an escaped line break still
                    // counts a line.
                    let end = self.pos + escape.len;
                    while self.pos < end {
                        self.advance();
                    }
                }
                Some(c) => {
                    s.push(c);
                    self.advance();
                }
            }
        }
    }

    /// The error for a string escape at `loc` that the lexicon refused, where
    /// `after` is the text after its backslash. When an older epoch reads the
    /// escape, the message names the declaration that restores that reading
    /// (docs/impl/lexicon.md).
    fn escape_error(&self, error: String, loc: &SourceLoc, after: &str) -> LError {
        self.unread(loc, &error, |older| {
            older.string_escapes.decode(after).is_ok()
        })
    }

    /// Whether the lexicon's spelling of the splice starts at the cursor.
    fn at_splice(&self) -> bool {
        self.input[self.pos..].starts_with(self.lexicon.splice.spelling())
    }

    /// Step over the lexicon's spelling of the splice.
    fn skip_splice(&mut self) {
        for _ in 0..self.lexicon.splice.spelling().len() {
            self.advance();
        }
    }

    /// The error for text at `loc` that starts no token under this lexicon.
    /// When an older epoch `reads` it, the message names the declaration
    /// that restores that reading (docs/impl/lexicon.md).
    fn unread(&self, loc: &SourceLoc, what: &str, reads: impl Fn(&Lexicon) -> bool) -> LError {
        let hint = self.lexicon.older_reading_hint(reads);
        LError::syntax_error_at(loc, format!("{what}{}", hint.unwrap_or_default()))
    }

    /// Read a symbol and return a slice of the original input.
    /// Handles qualified names like `module:name` as a single symbol.
    fn read_symbol(&mut self) -> (usize, usize) {
        let start = self.pos;
        while let Some(c) = self.current() {
            if c.is_whitespace() || is_delimiter(c) {
                // Check for qualified name: if we hit ':' and next char can start a symbol,
                // continue reading as a qualified name
                if c == ':' {
                    if let Some(next) = self.peek(1) {
                        if is_symbol_start(next) {
                            // Include the colon and continue reading
                            self.advance(); // consume ':'
                            continue;
                        }
                    }
                }
                break;
            }
            self.advance();
        }
        (start, self.pos)
    }

    pub fn next_token_with_loc(&mut self) -> LResult<Option<TokenWithLoc<'a>>> {
        self.skip_whitespace();
        let loc = self.get_loc();
        let start_pos = self.pos;

        match self.current() {
            None => Ok(None),
            // Checked before every other arm, so the comment character
            // shadows every other reading of it.
            Some(c) if c == self.lexicon.comment_char => {
                let text = self.read_comment();
                Ok(Some(self.spanned(Token::Comment(text), loc, start_pos)))
            }
            Some(_) if self.at_splice() => {
                self.skip_splice();
                Ok(Some(self.spanned(Token::Splice, loc, start_pos)))
            }
            Some('(') => {
                self.advance();
                Ok(Some(self.spanned(Token::LeftParen, loc, start_pos)))
            }
            Some(')') => {
                self.advance();
                Ok(Some(self.spanned(Token::RightParen, loc, start_pos)))
            }
            Some('[') => {
                self.advance();
                Ok(Some(self.spanned(Token::LeftBracket, loc, start_pos)))
            }
            Some(']') => {
                self.advance();
                Ok(Some(self.spanned(Token::RightBracket, loc, start_pos)))
            }
            Some('{') => {
                self.advance();
                Ok(Some(self.spanned(Token::LeftBrace, loc, start_pos)))
            }
            Some('}') => {
                self.advance();
                Ok(Some(self.spanned(Token::RightBrace, loc, start_pos)))
            }
            Some('\'') => {
                self.advance();
                Ok(Some(self.spanned(Token::Quote, loc, start_pos)))
            }
            Some('`') => {
                self.advance();
                Ok(Some(self.spanned(Token::Quasiquote, loc, start_pos)))
            }
            Some(',') => {
                self.advance();
                if self.at_splice() {
                    self.skip_splice();
                    Ok(Some(self.spanned(Token::UnquoteSplicing, loc, start_pos)))
                } else {
                    Ok(Some(self.spanned(Token::Unquote, loc, start_pos)))
                }
            }
            // Refuse rather than fall through: the symbol reader stops at
            // `;` (a delimiter) without advancing, so falling through would
            // loop forever on empty symbols.
            Some(';') => Err(self.unread(&loc, "unexpected ';'", |older| {
                older.splice == Splice::Semicolon
            })),
            Some('#') => Err(self.unread(&loc, "'#' is reserved for dispatch", |older| {
                older.comment_char == '#'
            })),
            Some('|') => {
                self.advance();
                Ok(Some(self.spanned(Token::Pipe, loc, start_pos)))
            }
            Some('@') => {
                self.advance();
                match self.current() {
                    // @| → mutable set literal delimiter
                    Some('|') => {
                        self.advance();
                        Ok(Some(self.spanned(Token::AtPipe, loc, start_pos)))
                    }
                    // @b[ → mutable bytes literal
                    Some('b') if self.peek(1) == Some('[') => {
                        self.advance(); // consume 'b'
                        self.advance(); // consume '['
                        Ok(Some(self.spanned(Token::AtBytesBracket, loc, start_pos)))
                    }
                    // @symbol → symbol with @ prefix (e.g. @set, @array)
                    Some(c) if is_symbol_start(c) => {
                        let (_, end) = self.read_symbol();
                        let name = self.slice(start_pos, end);
                        Ok(Some(self.spanned(Token::Symbol(name), loc, start_pos)))
                    }
                    // @[, @{, @" → collection sugar
                    _ => Ok(Some(self.spanned(Token::ListSugar, loc, start_pos))),
                }
            }
            Some(':') => {
                self.advance();
                // Allow :@name for mutable type keywords (e.g. :@set, :@array)
                let at_prefix = if self.current() == Some('@') {
                    self.advance();
                    true
                } else {
                    false
                };
                // Read keyword - must be followed by symbol characters
                let (start, end) = self.read_symbol();
                if start == end {
                    Err(LError::syntax_error_at(
                        &loc,
                        "Invalid keyword: expected symbol after :",
                    ))
                } else {
                    let keyword = if at_prefix {
                        // The @ was already consumed, so we need to include it in the keyword name.
                        // Since @ is at position (start - 1) in the source, we can slice from there.
                        self.slice(start - 1, end)
                    } else {
                        self.slice(start, end)
                    };
                    Ok(Some(self.spanned(Token::Keyword(keyword), loc, start_pos)))
                }
            }
            Some('"') => {
                let token = Token::String(self.read_string(&loc)?);
                Ok(Some(self.spanned(token, loc, start_pos)))
            }
            Some(c) if c.is_ascii_digit() || c == '-' || c == '+' => {
                // Check if it's a number or symbol
                if let Some(next) = self.peek(1) {
                    if (c == '-' || c == '+') && !next.is_ascii_digit() {
                        let (start, end) = self.read_symbol();
                        let sym = self.slice(start, end);
                        Ok(Some(self.spanned(Token::Symbol(sym), loc, start_pos)))
                    } else {
                        let token = self
                            .read_number()
                            .map_err(|e| LError::syntax_error_at(&loc, e))?;
                        Ok(Some(self.spanned(token, loc, start_pos)))
                    }
                } else if c == '-' || c == '+' {
                    let (start, end) = self.read_symbol();
                    let sym = self.slice(start, end);
                    Ok(Some(self.spanned(Token::Symbol(sym), loc, start_pos)))
                } else {
                    let token = self
                        .read_number()
                        .map_err(|e| LError::syntax_error_at(&loc, e))?;
                    Ok(Some(self.spanned(token, loc, start_pos)))
                }
            }

            // b[ → bytes literal
            Some('b') if self.peek(1) == Some('[') => {
                self.advance(); // consume 'b'
                self.advance(); // consume '['
                Ok(Some(self.spanned(Token::BytesBracket, loc, start_pos)))
            }

            Some(_) => {
                let (start, end) = self.read_symbol();
                let sym = self.slice(start, end);
                if sym == "nil" {
                    Ok(Some(self.spanned(Token::Nil, loc, start_pos)))
                } else if sym == "true" {
                    Ok(Some(self.spanned(Token::Bool(true), loc, start_pos)))
                } else if sym == "false" {
                    Ok(Some(self.spanned(Token::Bool(false), loc, start_pos)))
                } else {
                    Ok(Some(self.spanned(Token::Symbol(sym), loc, start_pos)))
                }
            }
        }
    }

    pub fn next_token(&mut self) -> LResult<Option<Token<'a>>> {
        self.next_token_with_loc()
            .map(|opt| opt.map(|twl| twl.token))
    }
}

#[cfg(test)]
mod tests;
