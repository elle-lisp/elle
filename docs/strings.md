# Strings

<!-- audited: 2026-12-05 -->

Strings are immutable sequences of grapheme clusters. All string operations
use the `string/` prefix. `@"..."` creates a mutable string.

An operation takes a string or an `@string` wherever it reads text: the
subject, a needle, a delimiter, a separator, a template, or a value to `put`.

```lisp
(assert (string/contains? "hello" @"ell") "an @string needle")
(assert (= (string/split "a,b" @",") ["a" "b"]) "an @string delimiter")
(assert (= (string/join [@"a" "b"] @"-") "a-b") "@string parts and separator")
(assert (= (put "abc" 1 @"x") "axc") "an @string value to put")
```

## Access and length

```lisp
(length "hello")                   ; => 5 (grapheme count)
(string/size-of "hello")           ; => 5 (byte count)
(get "hello" 0)                    ; => "h" (grapheme cluster)
(get "hello" -1)                   ; => "o" (negative indexes)
(slice "hello" 1 4)                ; => "ell"
(first "hello")                    ; => "h"
(rest "hello")                     ; => "ello"
```

`slice` counts graphemes, and on an immutable string it answers a string over
the source's own bytes: no byte is copied, and the source stays alive as long
as the slice does ([bytes](bytes.md)). `rest` of an immutable string is a view
in the same way, over the bytes after the first grapheme. A slice or a rest of
an `@string` is a copy.

`get`, `length` and `slice` count graphemes from the first byte on every call,
so a loop that reads `(get s i)` for each `i` costs the square of the length.
`first` and `rest` read one grapheme each, so a walk that steps by `rest` over
an immutable string reads each grapheme once. `each` walks a string that way
([loops](loops.md)).

```lisp
(def @left "a👋🏽b")
(def seen @[])
(while (not (empty? left))
  (push seen (first left))
  (assign left (rest left)))
(assert (= (freeze seen) ["a" "👋🏽" "b"]) "rest steps one grapheme at a time")
```

`string/grapheme-at` and `string/grapheme-end` walk a string or an `@string` by
byte offset. `string/grapheme-at` answers the grapheme that holds the byte at
the offset, or nil at or past the end. `string/grapheme-end` answers the offset
where that grapheme ends, or the size at or past the end. Each segments one
grapheme, so a walk that steps by `string/grapheme-end` reads each grapheme
once. `each` walks an `@string` that way.

```lisp
(def word @"a👋🏽b")
(def @offset 0)
(def walked @[])
(while (< offset (string/size-of word))
  (push walked (string/grapheme-at word offset))
  (assign offset (string/grapheme-end word offset)))
(assert (= (freeze walked) ["a" "👋🏽" "b"]) "the offset steps one grapheme at a time")
(assert (= (string/grapheme-at "a👋🏽b" 3) "👋🏽")
        "an offset inside a grapheme reads that whole grapheme")
(assert (= (string/grapheme-end "a👋🏽b" 3) 9) "the grapheme ends at byte 9")
(assert (nil? (string/grapheme-at "ab" 2)) "no grapheme starts at the end")
(assert (= (string/grapheme-end "ab" 5) 2) "past the end, the end is the size")
```

Grapheme count and byte count differ for multi-byte characters:

```lisp
(length "👋🏽")                      ; => 1 (one grapheme cluster)
(string/size-of "👋🏽")              ; => 8 (4+4 bytes UTF-8)
```

## Concatenation

```lisp
; string converts all args to strings and concatenates
(string "hello " "world")          ; => "hello world"
(string "count: " 42)              ; => "count: 42"

; join a collection with a separator
(string/join ["a" "b" "c"] ",")    ; => "a,b,c"
```

## Formatting

`string/format` fills the placeholders of a template. A template takes its
arguments in order or by keyword, and one template cannot do both.

```lisp
(assert (= (string/format "{} + {} = {}" 1 2 3) "1 + 2 = 3")
        "a positional template takes its arguments in order")
(assert (= (string/format "{name} is {age}" :name "Alice" :age 30)
           "Alice is 30")
        "a named template takes a keyword and a value per name")
(assert (= (string/format "literal {{braces}}") "literal {braces}")
        "a doubled brace outside a placeholder stands for one brace")
(assert (= (string/format "{} at {}" :io [:a 1]) "io at [a 1]")
        "a value that is not a number or a string renders as string renders it")
```

A positional template takes one argument per placeholder, so a template with
no placeholder takes none. In a named template, every placeholder's name needs
a key, and every key needs a placeholder.

A placeholder is `{name:spec}`, and either half may be absent. A spec is
`[[fill]align][width][.precision][type]`:

| Part | Meaning |
|------|---------|
| align | `<` left, `>` right, `^` center. A number aligns right by default, and any other value left |
| fill | The character before the align character. The default is a space |
| width | The least number of characters. A `0` before the width fills with zeros after the sign, and aligns right |
| precision | The decimal places of a number under `f` or `e`, or of a float with no type. The most characters of a value that is not a number |
| type | `d` decimal, `x` and `X` hex, `o` octal, `b` binary, `f` fixed point, `e` scientific, `s` string |

A float under `d`, `x`, `X`, `o` or `b` loses its fraction. A string, or any
value that is not a number, takes no type but `s`, and a number takes every
type but `s`. The `0` before a width keeps a minus sign in front of the zeros.
A fill with an align character pads the whole number, sign and all.

```lisp
(assert (= (string/format "{:.2f}" 3.14159) "3.14") "two decimal places")
(assert (= (string/format "{:>4}|{:<4}|{:^6}|" "ab" 1 "ab") "  ab|1   |  ab  |")
        "align right, left and center")
(assert (= (string/format "{:*^10}" "hi") "****hi****") "a fill character")
(assert (= (string/format "{:05d} {:08.2f}" -3 -3.14159) "-0003 -0003.14")
        "a zero fill goes after the sign")
(assert (= (string/format "{:0>5}" -3) "000-3") "a fill pads in front of the sign")
(assert (= (string/format "{:05d}" 42) "00042") "a zero fill")
(assert (= (string/format "{:x} {:X} {:o} {:b}" 255 255 8 5) "ff FF 10 101")
        "the integer bases")
(assert (= (string/format "{:e} {:f} {:d}" 1234.5 3 3.7) "1.2345e3 3.0 3")
        "a type converts between an integer and a float")
(assert (= (string/format "{:.2}" "hello") "he") "a string's precision")
```

Every failure emits a `format-error`, but for two `type-error`s: a template
that is not a string, and a key that is not a keyword.

```lisp
(defn format-failure [& args]
  (get (last (protect (string/format ...args))) :error))
(assert (= (format-failure 1) :type-error) "the template is not a string")
(assert (= (format-failure "{a}" "a" 1) :type-error) "a key is not a keyword")
(assert (= (format-failure "{} {a}" 1 :a 2) :format-error)
        "the template mixes the two kinds of placeholder")
(assert (= (format-failure "{} {}" 1) :format-error)
        "too few positional arguments")
(assert (= (format-failure "hi" 1) :format-error)
        "an argument for a template with no placeholder")
(assert (= (format-failure "{a}" :a 1 :b 2) :format-error)
        "a key no placeholder names")
(assert (= (format-failure "{" ) :format-error) "an unmatched brace")
(assert (= (format-failure "{:*10}" 1) :format-error)
        "a fill with no align character")
(assert (= (format-failure "{:d}" "s") :format-error) "a string under d")
```

## Search and test

```lisp
(string/find "hello" "ll")        ; => 2 (grapheme index, or nil if not found)
(string/find "hello" "xx")        ; => nil
(string/find "hello" "lo" 3)      ; => 3 (with optional start offset)
(string/index-of "hello" "ll")    ; => 2 (alias for string/find)
(string/contains? "hello" "ell")   ; => true
(string/starts-with? "hello" "he") ; => true
(string/ends-with? "hello" "lo")   ; => true
```

`string/find` returns the grapheme index of the first occurrence, or `nil`
if the substring is not found. An optional third argument sets the start
offset. `string/index-of` is an alias. `bytes/find` answers a byte index
instead, and takes a string on either side ([bytes](bytes.md)).

## Transformation

```lisp
(string/upcase "hello")            ; => "HELLO"
(string/downcase "HELLO")          ; => "hello"
(string/trim "  hi  ")             ; => "hi"
(string/replace "foo-bar" "-" "_") ; => "foo_bar"
(string/repeat "-" 20)             ; => "--------------------"
```

## Splitting

```lisp
(string/split "a,b,c" ",")        ; => ["a" "b" "c"] (returns array)
(string/split "one two three" " ") ; => ["one" "two" "three"]
(string/split "a,,b" ",")         ; => ["a" "" "b"] (empty strings between consecutive delimiters)
```

`string/split` returns an array of substrings. Consecutive delimiters
produce empty strings in the result. The delimiter cannot be empty.

## Mutable @strings

`@"..."` creates a mutable string. `get`, `put`, `length`, `push`, and
`pop` count graphemes. `put` and `push` mutate an @string in place and return
it. On a string, each returns a new string.

```lisp
(def s @"hello")
(get s 0)                          ; => "h"
(put s 0 "H")                     ; mutates and returns s; s is now @"Hello"
(push s "!")                       ; mutates and returns s; s is now @"Hello!"
(pop s)                            ; => "!" (removes and returns last)
```

## Writes keep the graphemes

A write changes no grapheme it does not name. `put` takes one grapheme, and
that grapheme stays one grapheme at its index, so the length does not change.
`push` appends a string, and the first grapheme of that string must not join
the last grapheme of the target. A write whose value breaks either rule emits
an `argument-error`, and an @string stays as it was.

`(string/joins? s value)` is true when the first grapheme of `value` joins the
last grapheme of `s`. `concat` and `string` join text as it comes, so a
combining mark that either appends joins the grapheme before it.

```lisp
(defn write-error [f]
  (let [[ok? result] (protect (f))]
    (if ok? :no-error (get result :error))))
(assert (= (put "abc" 1 "👋🏽") "a👋🏽c") "put replaces one grapheme with one")
(assert (= (write-error (fn [] (put "abc" 1 "xy"))) :argument-error)
        "put refuses two graphemes")
(assert (= (write-error (fn [] (put "abc" 1 ""))) :argument-error)
        "put refuses an empty string")
(assert (= (write-error (fn [] (put "abc" 1 "\u{301}"))) :argument-error)
        "put refuses a combining mark, which joins the grapheme before it")
(assert (= (write-error (fn [] (put "x🇸🇫" 0 "🇺"))) :argument-error)
        "put refuses half a flag, which pairs with the indicator after it")
(def word @"abc")
(assert (= (write-error (fn [] (put word 1 "xy"))) :argument-error)
        "put refuses two graphemes in an @string")
(assert (= (push "ab" "cd") "abcd") "push appends a string of any length")
(assert (= (write-error (fn [] (push word "\u{301}"))) :argument-error)
        "push refuses a combining mark, which joins the last grapheme")
(assert (= (freeze word) "abc") "a refused write leaves the @string unchanged")
(assert (string/joins? "e" "\u{301}") "a combining mark joins its base")
(assert (not (string/joins? "e" "x")) "a letter starts a grapheme")
(assert (string/joins? @"🇺" "🇸") "an indicator pairs with a lone indicator")
(assert (not (string/joins? "🇺🇸" "🇫")) "a whole flag takes no indicator")
(assert (not (string/joins? "" "\u{301}")) "nothing joins an empty string")
(assert (= (length (concat "e" "\u{301}")) 1) "concat joins text as it comes")
```

## Conversion

```lisp
(thaw "hello")                     ; => @"hello"
(freeze @"hello")                  ; => "hello"
(string 42)                        ; => "42"
(string :foo)                      ; => "foo" (no colon)
```

`string` of a string is a copy. `string` of immutable bytes checks the bytes
as UTF-8 and answers a string over the same bytes, without a copy
([bytes](bytes.md)).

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

The generation is selected before the VM exists, by three agreeing
surfaces: the `(unicode! …)` declaration in the main file, the
`--unicode=MAJ[.MIN[.PATCH]]` CLI flag, and the embedding constructor
`Runtime::with_unicode`. Absent all three, the newest vendored generation
is used. The surfaces must agree; a conflict is a startup error. After
selection, every `(unicode! …)` anywhere in the program — imports, `eval`,
the REPL — is an assertion against the locked generation, so a program
cannot mix cluster semantics.

Requesting a generation the build does not vendor is a compile error that
lists the vendored versions. Declaring a vendored generation actually
selects it: under `--unicode=16.0` (or a `(unicode! 16)` main file),
`length`, `get`, and `slice` follow the Unicode 16.0 tables, so source
keeps its cluster semantics when newer builds change the default.

---

## See also

- [bytes.md](bytes.md) — binary data
- [types.md](types.md) — type system and mutability
- [arrays.md](arrays.md) — array operations (string/split returns arrays)
