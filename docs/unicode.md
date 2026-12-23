# Unicode

<!-- audited: 2026-12-21 -->

The code points of a string, the Unicode version that decides its grapheme clusters, and the classes the cluster rules read.

A string is a sequence of grapheme clusters ([strings](strings.md)). This
document covers the code points beneath a cluster, and the Unicode rules that
group code points into clusters.

## Code points

`string/codepoints` answers the Unicode scalar values of a string or an
`@string`, in order, as an array of integers. `string/from-codepoints` answers
the string of such an array, so each of the two undoes the other. One grapheme
cluster can hold several code points, so the array can be longer than the
string.

```lisp
(assert (= (string/codepoints "aé") [0x61 0xe9])
        "one integer for each scalar value")
(assert (= (string/codepoints "") []) "the empty string holds none")
(assert (= (string/from-codepoints [0x68 0x69]) "hi"))
(def family [0x1F468 0x200D 0x1F469 0x200D 0x1F467])
(assert (= (length (string/from-codepoints family)) 1)
        "five code points that make one grapheme cluster")
(assert (= (string/codepoints (string/from-codepoints family)) family)
        "the array comes back from its string")
```

`string/from-codepoints` takes an array or an `@array`. An integer that is no
scalar value raises `:argument-error`: a surrogate, from 0xD800 to 0xDFFF, a
negative integer, or an integer above 0x10FFFF. An element that is not an
integer raises `:type-error`, and so does an argument of the wrong type to
either primitive.

```lisp
(defn refusal [f x]
  (get (last (protect (f x))) :error))
(assert (= (refusal string/from-codepoints [0xD800]) :argument-error)
        "a surrogate")
(assert (= (refusal string/from-codepoints [0x110000]) :argument-error)
        "above the last scalar value")
(assert (= (refusal string/from-codepoints [-1]) :argument-error))
(assert (= (refusal string/from-codepoints [0x61 "b"]) :type-error)
        "an element that is not an integer")
(assert (= (refusal string/from-codepoints "ab") :type-error)
        "a string is not an array")
(assert (= (refusal string/codepoints :ab) :type-error)
        "a keyword is not a string")
```

## Unicode version

Grapheme cluster boundaries come from UAX #29. The Unicode Consortium
revises those rules between Unicode versions. Each elle build vendors one
or more table *generations*; every VM selects one generation at
construction and keeps it for its whole life. Mid-run switching does not
exist: text ports buffer bytes split at cluster boundaries, and changing
tables mid-stream would corrupt that framing.

`unicode!` is the compile-time surface. With no arguments, it is a query
that folds to the selected generation's version. With arguments, it is a
declaration checked by the compiler; like the other `!` forms, it emits
no runtime code and evaluates to `nil`.

```lisp
(unicode!)                         ; => [17 0 0]
(unicode! 17)                      ; accepts any 17.x.x, evaluates to nil
(unicode! 17 0)                    ; accepts any 17.0.x
(vm/config :unicode)               ; => [17 0 0] (runtime introspection)
```

Put the declaration at the top of a file whose logic depends on exact
cluster boundaries: emoji ZWJ sequences, Indic conjuncts, or line framing
over text ports.

Each of these surfaces selects the generation before the VM exists: the
`(unicode! …)` declaration in the main file, the `--unicode=MAJ[.MIN[.PATCH]]`
CLI flag, and the embedding constructor `Runtime::with_unicode`. Absent each
of them, the VM takes the newest vendored generation. The surfaces must agree;
a conflict is a startup error. After selection, every `(unicode! …)` anywhere
in the program — imports, `eval`, the REPL — is an assertion against the
locked generation, so a program cannot mix cluster semantics.

Requesting a generation the build does not vendor is a compile error that
lists the vendored versions. Declaring a vendored generation actually
selects it: under `--unicode=16.0` (or a `(unicode! 16)` main file),
`length`, `get`, and `slice` follow the Unicode 16.0 tables, so source
keeps its cluster semantics when newer builds change the default.

## Break classes

UAX #29 states its cluster rules over classes of code points.
`string/break-ranges` answers the code points of one class under the VM's
Unicode generation, as an array of `[lo hi]` pairs. A pair is a range of scalar
values with both ends in the class. The pairs ascend, and no two touch.

| Class | Holds |
|-------|-------|
| `:cr`, `:lf`, `:control` | U+000D, U+000A, and each other code point that is a cluster alone |
| `:extend`, `:zwj`, `:spacing-mark` | the code points that join the cluster before them |
| `:prepend` | the code points that join the cluster after them |
| `:regional-indicator` | the halves of a flag |
| `:l`, `:v`, `:t`, `:lv`, `:lvt` | the Hangul jamo and syllables |
| `:extended-pictographic` | the emoji that a ZWJ joins |
| `:incb-consonant` | the consonants of an Indic conjunct |
| `:other` | each scalar value in no class above |
| `:incb-linker`, `:incb-extend` | the viramas that link two consonants, and the marks that may stand beside one |

The classes down to `:other` share no code point, and together they hold every
scalar value. `:incb-linker` and `:incb-extend` lie over those classes, so
U+094D is in `:extend` and in `:incb-linker`. A surrogate is no scalar value,
and no class holds one.

```lisp
(assert (= (string/break-ranges :cr) [[0x0D 0x0D]]))
(assert (= (string/break-ranges :regional-indicator) [[0x1F1E6 0x1F1FF]]))
(assert (= (string/break-ranges :l) [[0x1100 0x115F] [0xA960 0xA97C]]))

(defn in-class? [class cp]
  (any? (fn [[lo hi]] (<= lo cp hi)) (string/break-ranges class)))
(assert (in-class? :extend 0x301) "the combining acute accent")
(assert (in-class? :extend 0x94D) "the Devanagari virama is an Extend")
(assert (in-class? :incb-linker 0x94D) "and a linker")
(assert (in-class? :other 0x61) "the letter a")
(assert (in-class? :extend 0x10EFA) "an Extend since Unicode 17")
```

Under `--unicode=16`, U+10EFA is in `:other`. A class that is not a keyword
raises `:type-error`, and a keyword that names no class raises
`:argument-error`.

```lisp
(assert (= (refusal string/break-ranges "cr") :type-error))
(assert (= (refusal string/break-ranges :vowel) :argument-error))
```

---

## See also

- [strings.md](strings.md) — grapheme clusters and the string operations
- [bytes.md](bytes.md) — the UTF-8 bytes of a string
