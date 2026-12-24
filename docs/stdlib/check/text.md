# Generators of text

<!-- audited: 2026-12-23 -->

Generators of strings, grapheme clusters, code points and keywords: a string drawn by cluster, or by code points that join as they fall.

[check](../check.md) says what a generator is, [strings](../../strings.md)
what a grapheme cluster is, and [unicode](../../unicode.md) what a break class
is.

| Generator | Value | Simplest |
|-----------|-------|----------|
| `(check:string max :min n)` | a string of `n` to `max` grapheme clusters; `n` is 0 by default | the shortest, each cluster `"a"` |
| `(check:unicode max :min n)` | a string of `n` to `max` code points, drawn so that neighbors often join; `n` is 0 by default | the shortest, each code point `"a"` |
| `(check:grapheme)` | a string of one grapheme cluster | `"a"` |
| `(check:codepoint class ...)` | an integer: a scalar value of one of the break classes named, or of any class when none is named | U+0061 with no class, else the lowest of the first class |
| `(check:keyword max :min n)` | a keyword of `n` to `max` letters from a to z; `n` is 1 by default | the shortest, each letter `a` |

## Kinds of code point

A cluster draws each code point from a kind. The kinds, in the order of their
choices:

| Kind | Code points | Weight |
|------|-------------|--------|
| `:ascii` | U+0020 to U+007E, in the order a to z, A to Z, 0 to 9, then the rest by code point | 126 |
| `:other` | the class of that name, which also holds the code points of `:ascii` | 8 |
| `:extended-pictographic`, `:incb-consonant` | the class of that name | 4 each |
| `:lv`, `:lvt`, `:l`, `:v`, `:t` | the class of that name | 2 each |
| `:regional-indicator` | the class of that name | 4 |
| `:prepend`, `:lf`, `:cr`, `:control` | the class of that name | 2 each |
| `:extend`, `:incb-linker`, `:zwj`, `:spacing-mark` | the class of that name | 1 each |

`:ascii` draws one choice. Each other kind draws a range of its class, each
range as often as any other, then a place in the range. The edges of the place
are both ends of the range. A class of one range still draws its range, and
a range of one code point its place, so each code point past `:ascii` costs
as many draws as any other.

`(check:codepoint)` draws a kind by the weights, then a code point of the
kind. Given classes, it draws one of them, each as often as any other, then a
code point of that class as a kind draws it. One class draws no class. A class
is any keyword `string/break-ranges` takes.

```lisp
(def check ((import "std/check")))
(assert (= [0x61 0x62 0x20] (check:enumerate (check:codepoint) 1))
        "a, b, then the first code point of :other")
(assert (= [0x0D 0x200D] (check:enumerate (check:codepoint :cr :zwj) 1)))
(assert (= [0x1100 0x1101 0xA960] (check:enumerate (check:codepoint :l) 1))
        "two places of the first range, then the second range")
(def marks (check:sample (check:codepoint :extend :spacing-mark) :count 50))
(assert (all? (fn [cp] (= 1 (length (string/from-codepoints [0x61 cp])))) marks)
        "each joins the letter before it")
```

## Clusters

A cluster is a head and the code points that join it. UAX #29 decides whether
a code point joins from the code points before it. A state holds what the
rules need of them:

| State | The code points so far end in | Joins, beside the marks | Favors |
|-------|-------------------------------|-------------------------|--------|
| `:break` | LF or a control, or there is none | no kind, and no mark | |
| `:cr` | CR | `:lf`, and no mark | `:lf` |
| `:prepend` | a Prepend | each kind but `:cr`, `:lf` and `:control` | `:ascii` |
| `:l` | an L | `:l`, `:v`, `:lv`, `:lvt` | `:v`, `:lv`, `:lvt` |
| `:v` | a V or an LV | `:v`, `:t` | `:t` |
| `:t` | a T or an LVT | `:t` | |
| `:ri` | a regional indicator with no partner | `:regional-indicator` | `:regional-indicator` |
| `:pict` | an emoji, then any count of Extend | | `:zwj` |
| `:pict-zwj` | an emoji, any count of Extend, then a ZWJ | `:extended-pictographic` | `:extended-pictographic` |
| `:consonant` | an InCB consonant, then any count of InCB Extend and ZWJ | | `:incb-linker` |
| `:linked` | an InCB consonant, then InCB Extend, ZWJ and linkers, a linker among them | `:incb-consonant` | `:incb-consonant` |
| `:any` | anything else | | |

The marks are `:extend`, `:incb-linker`, `:zwj` and `:spacing-mark`. A code
point of `:extend` counts as a linker or as an InCB Extend when
`string/break-ranges` holds it in `:incb-linker` or `:incb-extend`.

A cluster draws its head among the kinds that do not join the state before
it, by their weights. The first cluster of a text follows `:break`. After
each code point the cluster draws again: a stop, or a kind that joins its
state. That draw weighs 32 for the stop, 16 for a kind the state favors, and 1
for each other kind that joins. Choice 0 is the stop, and the kinds follow in
their order. So the generators reach every sequence of code points, and break
it as UAX #29 does.

A cluster of one `:ascii` code point draws its head, its code point and its
stop, and every other cluster draws more. The shrinker holds a case of fewer
choices simpler ([shrinking a case](shrink.md)), so a string shrinks toward
printable ASCII.

`check:grapheme` draws one cluster after `:break`.

```lisp
(def check ((import "std/check")))
(defn made [g choices]
  (get (check:run g (fn [_] false) :choices choices :shrinks 0) :value))
(def grave (string/from-codepoints [0x61 0x300]))
(assert (= ["a" grave "b" " "] (check:enumerate (check:grapheme) 1))
        "a stop, a mark in its place, the next letter, the next kind")
(def flag (made (check:grapheme) [9 0 0 1 0 1]))
(assert (= [[0x1F1E6 0x1F1E7] 1] [(string/codepoints flag) (length flag)])
        "a regional indicator, then the one that joins it")
(def conjunct (made (check:grapheme) [3 0 0 2 0 0 1]))
(assert (= [[0x915 0x94D 0x915] 1]
           [(string/codepoints conjunct) (length conjunct)])
        "a consonant, a linker, then the consonant that joins them")
```

## Strings

`check:string` draws its clusters as `check:array-of` draws an array: the
count, then each cluster. Each head follows the state the cluster before it
left, so no two clusters join and no case skips. The `length` of the string
is the count drawn, and cluster `i` is `(get s i)`.

The shrinker deletes a cluster. The cluster after it then reads its head's
choice against the state of its new neighbor, and the same choice can name
another kind there.

```lisp
(def check ((import "std/check")))
(defn made [g choices]
  (get (check:run g (fn [_] false) :choices choices :shrinks 0) :value))
(def text (check:string 2))
(def grave (string/from-codepoints [0x61 0x300]))
(assert (= ["" "a" grave "b" " " "aa"] (check:enumerate text 2)))
(def crlf (made text [1 12 0 0 1]))
(assert (= ["\r\n" 1] [crlf (length crlf)])
        "a CR and the LF that joins it are one cluster")
(assert (= "\n" (made text [1 11])) "choice 11 is LF at the start of a text")
(assert (= "\r\r" (made text [2 12 0 0 0 11]))
        "and CR after a CR, where no head is LF")
(assert (check:assert (check:string 6 :min 2) (fn [s] (<= 2 (length s) 6))))
(def r (check:run (check:string 8) (fn [s] (< (length s) 3))))
(assert (= ["aaa" [3 0 0 0 0 0 0 0 0 0]] [(r :value) (r :choices)]))
```

## Code points that meet

Most clusters of `check:string` are one letter, so two clusters of a case that
would join in another order are rare. Use `check:unicode` for a property of
code that moves, cuts or joins text.

`check:unicode` draws the count of code points, then each code point on its
own: a kind, then a code point of the kind. Each kind above comes as often as
any other, and U+2060 WORD JOINER comes one time in four, because `reverse`
keeps two graphemes apart with it ([strings](../../strings.md)). The joiner is
the last choice, and draws a range and a place of one, so a case shrinks to a
letter before a joiner. Code points join as they fall, so a string can hold
fewer clusters than `n`.

```lisp
(def check ((import "std/check")))
(assert (= ["" "a" "b" " " "aa"] (check:enumerate (check:unicode 2) 2)))
(defn trades-places? [s]
  "Whether two neighbors in S would join the other way round."
  (let [gs (->array s)]
    (any? (fn [i] (string/joins? (get gs (+ i 1)) (get gs i)))
          (range (max 0 (- (length gs) 1))))))
(defn hits [g]
  (length (filter trades-places? (check:sample g :count 500))))
(assert (< (* 5 (hits (check:string 8))) (hits (check:unicode 8)))
        "more than five times as many cases as check:string")
(def r (check:run (check:unicode 8) (fn [s] (not (trades-places? s)))))
(assert (= 2 (length (string/codepoints (r :value))))
        "and one shrinks to the two code points that meet")
```

## Keywords

`check:keyword` draws the count of letters, then each letter as one choice
of 26.

```lisp
(def check ((import "std/check")))
(assert (= [:a :b :c :aa :ab :ba :aaa] (check:enumerate (check:keyword 3) 2)))
(def r (check:run (check:keyword 8) (fn [k] (< (length (string k)) 3))))
(assert (= :aaa (r :value)))
```
