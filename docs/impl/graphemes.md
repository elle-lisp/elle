# Grapheme lookup

<!-- audited: 2026-12-24 -->

How a string finds grapheme *i* without segmenting its text from the first byte on every read.

A string holds UTF-8 and nothing else ([values](values.md)), and its reads count
graphemes ([strings](../strings.md)). The shell of a heap string or an `@string`
therefore carries a **grapheme cache**, which holds what earlier reads learned:

| Field | Holds |
|-------|-------|
| count | the number of graphemes, or 0 when it is unknown |
| walked | the bytes that reads have segmented since the text last changed |
| map | the grapheme map, or null when there is none |

Equality, the order and the hash read the bytes and never the cache. An inline
string has no shell, so a read of one segments its 8 bytes or fewer
([inline strings](inline.md)).

## Plain text

Text is **plain** when each grapheme is one byte: ASCII, with no CR before an
LF. Grapheme *i* of plain text is byte *i*. A count equal to the byte length
proves that text is plain, so no flag records it.

Each constructor that copies or checks text also scans it, and writes the count
when the text is plain. The scan compares bytes and segments nothing.

A `slice` or a `rest` cuts its source between graphemes, so every grapheme in
the view keeps its ends. The view of a `slice` takes its count from the two
indices, and the view of a `rest` holds one grapheme fewer than its source. A
`rest` of a source whose count is unknown starts unknown, and scans nothing. A
scan there would read the whole tail at each step of a walk by `rest`.

## The grapheme map

Text that is not plain finds a grapheme through its map:

| Part | Holds |
|------|-------|
| bits | one bit for each byte of the text, set where a grapheme starts |
| ranks | for each 512 bytes, a `u32` count of the graphemes that start before them |

The map takes about 13% of the bytes it describes. Index to byte is a binary
search of the ranks, then a count over the bits of one block. Byte to index
reads one rank and counts the bits before the byte, which is how `string/find`
answers a grapheme index. A grapheme's end comes from segmenting that grapheme
alone.

## Reads pay for the map before one is built

A read that finds no map segments from the first byte, and adds the bytes it
read to `walked`. A read that would take `walked` past the byte length builds
the map instead. All the reads of one text therefore cost a fixed number of
passes over it, however many there are. A program that reads only near the start
of a long text builds no map, and neither does a walk by `rest` that reads near
the start of each view.

`length` segments the whole text once and keeps the count. It builds no map, but
it spends the allowance, so the next read that has to segment builds one.

A text shorter than 64 bytes never gets a map, because a walk over so few
graphemes is cheap to repeat and an extent for each short string is not.

## The map lies in the shell's region

A map is an extent of the region that holds the shell, claimed as a mutable
store claims its growth ([mutable stores](mutable.md)). A read may claim it
there. The map holds no `Value`, so it adds no edge, and it dies with the shell.
What the read answers is still born in the call's own region, so the read keeps
the effect it declares ([effects](region/effects.md)). A view's map lies in the
view's region and never in its source's.

A shell that no region of the reading heap holds gets no map, and its reads
segment.

## A write forgets

Every write to an `@string` goes through one splice, which clears `walked` and
drops the map. The count survives only when the text stays plain: it was plain,
the new piece is plain, and no CR meets an LF at either seam.

A dropped map keeps its extent. The next map reuses the extent when it fits, and
otherwise claims at least twice its size. The dead extents of one `@string` thus
stay smaller than its live one.

## Crossing to another heap

The count of plain text is the same under every Unicode generation. Any other
count, and every map, belongs to the generation of the VM that made it
([unicode](../unicode.md)).

A sealed copy is built by a constructor, so it carries the count of plain text
and nothing else. Two dumps of one graph are then the same bytes, whatever the
program read before each. The image file stores the count, and zeros for the
other fields. A detach moves the shells as they lie
([detach in place](send/detach.md)), so it forgets every count that does not
prove plain text, and every map.

## Files

| File | Holds |
|------|-------|
| [segment/map.rs](../../src/segment/map.rs) | the map's layout, its build and its two lookups |
| [store/graphemes.rs](../../src/value/store/graphemes.rs) | the cache in the shell, and the plain scan |
| [arena/graphemes.rs](../../src/value/arena/graphemes.rs) | the reads every tier calls: count, start, span and rank |
