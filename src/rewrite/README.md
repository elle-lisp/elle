# Source Rewriting

<!-- audited: 2026-12-30 -->

This module edits Elle source by byte span, so a rewritten file keeps its
comments, whitespace and layout.

Three callers use it:

| Caller | What it rewrites |
|--------|------------------|
| `elle rewrite` | a file, from the epoch it declares, or the one `--from` names, to the current one |
| `elle fmt` | the same migration, before it formats the result |
| `compile/apply-rules` | a text, by rename, replace and report rules a program supplies |

[Epochs](../../docs/epochs.md) owns the migration rules, `elle rewrite`'s
command line, and the order the rules run in.

## What it does

- Lex source to tokens with byte offsets, under the file's own epoch
- Apply rewrite rules to tokens, producing edits
- Respell tokens whose lexical rules changed since the file's epoch
- Fold a file of several forms into its last `fn` form (`fold_module`). This
  pass reads the tree that `crate::epoch::fold` plans over
- Name each forward read the epoch 18 rule refuses (`forward_notes`), at the
  place it stands in the file as written. This pass migrates the file's tree as
  the compiler does. One such read refuses the file, and no edit applies
- Rewrite the fence code of a `.md` file alone. The prose is masked with
  spaces, keeping its newlines, so each offset in the masked text is the same
  offset in the original, and the edits apply to the original
- Apply edits back-to-front to preserve byte offsets

The module does not format code; [the formatter](../formatter/AGENTS.md)
calls `rewrite_file` first. It reads no scope or binding, except the reads the
epoch 18 rule checks.

## Interface

| Type / Function | Purpose |
|-----------------|---------|
| `Edit` | Byte-range replacement: offset, length, new text; `Edit::replace` and `Edit::insert` build one |
| `apply_edits` | Apply edits to source (sorts back-to-front, errors on overlap) |
| `SourceText` | Source text, its name, and the lexicon that tokenizes it |
| `RewriteRule` | Trait: examine a token, optionally produce an Edit |
| `RenameSymbol` | Data-driven symbol rename from HashMap |
| `collect_edits` | Lex a `SourceText` and collect the edits a set of rules makes |
| `collect_lexical_edits` | Respell tokens between two lexicons, by byte span |
| `fold_module` | The epoch 16 fold over rewritten text: new text, and one rewrite or none |
| `forward_notes` | The epoch 18 notes over the text as written: `LINE:COL: why` for each forward read |
| `rewrite_file_with_notes` | Every migration rule over one file; answers `Rewritten` |
| `Rewritten` | The new text and edit count, or `None`, and the notes; a file with notes has no new text |
| `rewrite_file` | The new text and edit count, or `None` for a file that stays as it stands (`elle fmt`) |
| `apply_library_rules` | Rename/replace/report rules as data, applied to a fixpoint (`compile/apply-rules`) |
| `run` | CLI entry point for `elle rewrite` |

## Data flow

```
Source string
    │
    ├─► detect_epoch_in_source() → the epoch the file declares, or the fallback
    │
    ▼
SourceText { text, name, Lexicon::for_epoch(epoch) }
    │
    ├─► tokens() / code_tokens() → TokenWithLoc (with byte_offset)
    │
    ▼
For each token, apply rules and respell → collect Vec<Edit>
    │
    ├─► forward_notes(source) → read and migrate the tree → notes, and stop
    │
    ▼
apply_edits(source, edits) → new source string
    │
    ▼
fold_module(new source) → read the tree, plan, edit → final text
```

Every token pass reads its tokens through `SourceText`, never through a bare
`Lexer`. A file written before a token-level change tokenizes under its own
epoch's rules, and one pass reaching for the current epoch's would silently
disagree with the others ([lexicon](../../docs/impl/lexicon.md)). The fold
reads text that is already in the current epoch's spelling.
