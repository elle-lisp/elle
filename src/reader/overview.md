# reader

<!-- audited: 2026-12-01 -->

The reader's entry points: source text becomes `Syntax` trees for the compiler, or a `Value` tree for an embedder.

[The reader](../../docs/impl/reader.md) holds the design, the tokens and the
error positions, and [the lexicon](../../docs/impl/lexicon.md) holds the
epoch-gated lexing rules. The reader expands no macro, resolves no binding,
and interns symbols only into the `SymbolTable` its caller passes.

| Type | Purpose |
|------|---------|
| `Lexer` | Tokenizes a string under a `Lexicon` |
| `Token`, `OwnedToken` | The borrowed and owned token sets, generated from one declaration in [token.rs](token.rs) |
| `SourceLoc` | A file, a line and a column, each counted from 1 |
| `SyntaxReader` | Parses tokens to `Syntax` |
| `Reader` | Parses tokens to `Value`, behind `read_str` alone |

## Entry points

```rust
// One form as a Value, born in a fresh region on the caller's heap.
let value = read_str(source, runtime.heap(), &mut symbols)?;

// One form as Syntax, born in `arena`.
let syntax = read_syntax(arena, source, source_name)?;

// Every form.
let forms = read_syntax_all(arena, source, source_name)?;

// Every form; a source named *.md gives the code of its fences alone.
let forms = read_syntax_all_for(arena, source, source_name)?;

// Every form under the current epoch, whatever the text declares.
let forms = read_syntax_all_current(arena, source, source_name)?;
```

Each entry point prescans the source for its `(elle/epoch N)` declaration and
lexes under `Lexicon::for_epoch(N)`. `prescanned_epoch_for` reports that
choice without reading, so the pipeline can check it against the declaration
in the tree. `read_syntax_all_current` skips the prescan, and the REPL is its
one caller: a declaration pasted at the prompt is a form in the session, not
a choice of lexer for the next prompt.

`shebang_len` gives the byte length of a leading `#!` line. The prescan skips
that many bytes, the rewriter writes an epoch tag after them, and the formatter
sets them aside before it lexes.

## Invariants

1. The lexer reads the whole source. A `#!` at its first byte opens a
   `Token::Comment` under every lexicon, so a span after a shebang line
   indexes the file as it stands.
2. Empty input to a one-form entry point is an error, `"No input"`, and the
   `_all` entry points answer an empty `Vec`.
3. `SyntaxReader::check_exhausted` reports any token after the form, and
   `read_syntax` returns it as an error.
4. `module:name` is one token. The analyzer turns it into nested `get` calls.
5. `|` delimits a set literal and cannot appear in a symbol. `|1 2|` lexes as
   `Pipe`, the elements, `Pipe`, and `@|1 2|` as `AtPipe`, the elements,
   `Pipe`.
6. In `:@name`, the lexer consumes the `@` and prepends it to the keyword's
   name, so `:@set` and `:@array` name the mutable types.
7. The epoch declaration selects the lexicon before any token is made. An
   epoch this compiler has no lexicon for is a read error.
8. A comment is a `Token::Comment`, whichever character the lexicon gives it.
   Both parsers skip it, and the formatter reads it through `lex_for_format`
   in [comments.rs](../formatter/comments.rs).
9. A collection that fails leaves no open form behind. The reader keeps each
   open collection on `open_forms` and truncates the list on every exit, so
   an unterminated-input error names the outermost collection still open, and
   a read after an error does not count the failed one.
