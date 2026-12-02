# Reader

<!-- audited: 2026-12-01 -->

The reader transforms s-expression source, or the code fences of a literate document, into syntax trees.

## Pipeline

```text
Source text → [epoch prescan] → Lexer(Lexicon) → Tokens
            → Parser(SyntaxArena) → Vec<Syntax>
```

The parser takes the arena its nodes are born in: a `Syntax` is region data
(see [impl/syntax.md](syntax.md)), so every `read_syntax*` entry point names
the arena the tree lives in and the caller owns that region's lifetime.

The entry points in [mod.rs](../../src/reader/mod.rs) prescan the source for
its `(elle/epoch N)` declaration and lex under the lexicon that epoch selects
(see [impl/lexicon.md](lexicon.md)). A declaration naming an epoch this
compiler does not know is a read error: no lexicon exists to tokenize it.
`read_syntax_all_current` skips the prescan and lexes under the current
epoch; the REPL is its one caller.

## Lexer

`Lexer` ([lexer.rs](../../src/reader/lexer.rs)) produces `TokenWithLoc`
values, each bundling a `Token`, its `SourceLoc`, its byte length and its
byte offset.

### Token types

```text
Symbol             names, including & and _ and @name
Keyword            :foo — self-evaluating
Integer            42, 0xFF, 0b1010
Float              3.14
String             "hello"
Bool, Nil          true, false, nil
LeftParen/RightParen      ( )
LeftBracket/RightBracket  [ ]
LeftBrace/RightBrace      { }
Pipe               | (set delimiter)
AtPipe             @| (mutable set)
ListSugar          @ before [ { or " (the mutable form)
BytesBracket       b[
AtBytesBracket     @b[
Quote              '
Quasiquote         `
Unquote            ,
UnquoteSplicing    , before the splice's spelling: ,...
Splice             ... (; before epoch 21)
Comment            ; to the end of the line (# before epoch 22), or #! at byte 0
```

The parser skips `Comment` tokens, and the formatter reads them.

## Source locations

`SourceLoc` tracks `file`, `line`, and `col` for every token. A read error
is an `LError` that carries the position of the token at fault, and the
position matches the original source even for `.md` files, where blank-line
padding preserves line numbers.

The lexer reads the whole source, a shebang line included, so a line, a
column and a byte offset name the same place in the file and in the token
stream ([syntax](../syntax.md)).

```lisp
(assert (= (get (protect (read "#!/usr/bin/env elle\n(a (b")) 1)
           {:error :read-error :code "E003" :file "<read>" :line 2 :col 1
            :message "unterminated list (2 closing parens needed)"}))
```

## Parser

`SyntaxReader` ([syntax.rs](../../src/reader/syntax.rs)) builds `Syntax`
trees from tokens. A `Syntax` node carries a `SyntaxKind` (symbol, keyword,
integer, list, array, struct, set, etc.) plus a `Span` for error
reporting. A list that spells out a quoting form reads as the node its prefix
builds ([impl/syntax.md](syntax.md)).

At end of input inside an unfinished collection, the error points to the
outermost unclosed collection, names its type, and counts every collection
still open. The `read` primitive raises it with the fields of a compile error
([errors](../errors.md)):

```lisp
(defn read-error [text] (get (protect (read text)) 1))
(assert (= (read-error "(a (b (c")
           {:error :read-error :code "E003" :file "<read>" :line 1 :col 1
            :message "unterminated list (3 closing parens needed)"}))
(assert (= (read-error "[1 2")
           {:error :read-error :code "E003" :file "<read>" :line 1 :col 1
            :message "unterminated array (missing closing bracket)"}))
(assert (= (read-error "(a [b")
           {:error :read-error :code "E003" :file "<read>" :line 1 :col 1
            :message "unterminated list (2 closing delimiters needed)"}))
```

## Dispatch

`read_syntax_all_for` reads every source as s-expressions. A source whose name
ends in `.md` passes through `strip_markdown` first, which keeps the code of its
`lisp` and `elle` fences. No other extension changes how a source reads.

---

## See also

- [impl/hir.md](hir.md) — analysis phase after reading
- [impl/lexicon.md](lexicon.md) — epoch-aware lexing: the prescan and the `Lexicon`
- [syntax.md](../syntax.md) — user-facing syntax reference
