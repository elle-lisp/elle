# Inline strings

<!-- audited: 2026-12-14 -->

A string of 8 bytes or fewer lives in its `Value`, so it allocates nothing and belongs to no region.

## The encoding

An inline string's tag is the string kind, 26, with `TAG_HEAP` clear and the
byte length in bits 10–13. The payload holds the bytes in memory order, and
every byte past the length is zero, so two equal inline strings are the same
16 bytes. [Values](values.md) owns the bit layout.

`Value::as_str` and `Value::with_text` borrow an inline string's bytes from
the value itself. A borrow therefore lives as long as the value it was read
from, never longer, and nothing may keep a pointer to those bytes past it.

A string walk makes one string per grapheme, so a walk over inline graphemes
claims no page and maps no memory.

## Which constructors make one

| Constructor | A result of 8 bytes or fewer |
|---|---|
| `build::string`, a primitive's `ctx.string` | inline |
| a string literal | a constant: the analyzer makes it a quoted immediate (`HirKind::string_literal`), so no region is assigned to it |
| a string view: `slice`, `rest`, `string` over bytes | inline |
| a bytes view | bytes copied into the call's region, because the source may be an inline string, whose bytes have no address in a region |
| `with-traits` | a heap string, because the table needs a field to live in |
| a port read | a heap string, because the completion fills its buffer in place |
| an image or a parcel | the form the walk met |

## Two forms, one value

A string of 8 bytes or fewer can therefore take either form. Equality,
`identical?`, the order and the hash read the bytes and never the form, a
struct key included. An interned key is inline whenever its text fits.

```lisp
(def tbl {:Tag {}})
(def held (with-traits "ab" tbl))
(assert (= held "ab"))
(assert (identical? held "ab"))
(assert (= (hash held) (hash "ab")))
(assert (= (compare held "ab") 0))
(assert (= (get (put {} held 1) "ab") 1) "a key of either form finds the other")
```

An inline string has no `traits` field. `traits` answers the string's default
table, which it reads from the heap ([traits](../traits.md)).

## Crossing a boundary

An inline string crosses wherever an integer crosses, as its two words. The
region funnel answers no region for it, so no incref or release ever names it.
Compiled code and WASM linear memory carry it unread, and an image or a parcel
stores it in the slot that holds it.

A port write hands the kernel its bytes by address, so `port/write` copies an
inline string at submission, as it copies an `@string`. A gathered write
hands the kernel the address of an inline part's slot in its immutable array
or list, which lies in that container's region pages
([a write's bytes](io/bytes.md)).

The plugin ABI's `as_string` answers a pointer that outlives the call. An
inline string's bytes have no address beyond the copy of the value the call
received, so `as_string` answers an interned copy instead, which lives as long
as the process ([the accessors](../../src/plugin_api/capi/accessors.rs)). A C
string for the FFI is copied already.
