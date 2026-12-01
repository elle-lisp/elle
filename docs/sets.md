# Sets

<!-- audited: 2026-11-30 -->

Sets are unordered collections of unique values. `|...|` is immutable;
`@|...|` is mutable.

## Literals

```lisp
|1 2 3|              ; immutable set
@|1 2 3|             ; mutable @set
|:a :b :c|           ; keywords work too
```

## Membership and size

```lisp
(def s |1 2 3|)
(contains? s 2)      ; => true
(contains? s 9)      ; => false
(length s)           ; => 3
(empty? ||)          ; => true

; callable set syntax — sets are functions of their elements
(|:a :b :c| :c)     ; => true
(|:a :b :c| :d)     ; => false
(s 2)                ; => true
```

## Set operations

```lisp
(def a |1 2 3|)
(def b |2 3 4|)

(union a b)          ; => |1 2 3 4|
(intersection a b)   ; => |2 3|
(difference a b)     ; => |1|
```

## Mutable @sets

```lisp
(def ms @|1 2 3|)
(add ms 4)           ; mutates in place, returns ms; ms is now @|1 2 3 4|
(del ms 1)           ; mutates in place, returns ms; ms is now @|2 3 4|
```

`add` and `del` on mutable sets mutate in place and return the set.
On immutable sets they return a new set.

## Members are immutable

A set holds a mutable value as its immutable copy, so a later write to the
value cannot change a member's hash or its place in the set:

```lisp
(def items @[1 2])
(def held (set items))
(push items 3)
(each member in held
  (assert (= (type-of member) :array) "the set holds an immutable copy"))
(assert (contains? held [1 2]) "the member keeps the contents it had")
(assert (not (contains? held [1 2 3])) "a later push does not reach it")
```

## As signal masks

Set literals are the preferred syntax for fiber signal masks:

```lisp
; fiber that catches yield and io signals
(fiber/new (fn [] (yield 42)) |:yield :io|)
```

---

## See also

- [arrays.md](arrays.md) — array operations
- [structs.md](structs.md) — struct operations
- [types.md](types.md) — type predicates and mutability
- [signals](signals/index.md) — signal masks use set literals
