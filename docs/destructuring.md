# Destructuring

<!-- audited: 2026-11-29 -->

Destructuring unpacks collections into bindings. It works in `def`, `var`,
`let`, `letrec`, `fn`, `defn`, `defmacro` and `match`.

Destructuring is strict: a missing element or key signals an error. Extra
elements are ignored. A pattern reads a syntax object through its view
([syntax objects](macros/syntax.md)).

## List patterns

```lisp
(def (a b c) (list 1 2 3))
(assert (= [a c] [1 3]))

# & collects the remaining elements into a list.
# &rest is a synonym for & in every rest-collector position.
(def (head & tail) (list 1 2 3 4))
(assert (= [head tail] [1 '(2 3 4)]))

# A rest that collects nothing is the empty list, not nil (empty-list.md).
(def (p q & none) (list 10 20))
(assert (empty? none))
(assert (not (nil? none)))
```

## Array patterns

```lisp
(def [x y] [10 20])
(assert (= [x y] [10 20]))

# & collects into an array, not a list.
(def [lead & more] [10 20 30])
(assert (= lead 10))
(assert (= more [20 30]))
```

## Struct patterns

```lisp
(def {:name n :age age} {:name "Alice" :age 30})
(assert (= [n age] ["Alice" 30]))

# & collects the keys the pattern does not name into a struct.
(def {:a va & others} {:a 1 :b 2 :c 3})
(assert (= va 1))
(assert (= others {:b 2 :c 3}))
```

## Wildcard

`_` discards the matched value, and binds no name.

```lisp
(def (_ mid _) (list 10 20 30))
(assert (= mid 20))

(def [_ second _ fourth] [100 200 300 400])
(assert (= [second fourth] [200 400]))
```

## Nested patterns

Patterns compose to any depth, mixing list, array and struct patterns.

```lisp
(def ((inner-a inner-b) outer-c) (list (list 1 2) 3))
(assert (= [inner-a inner-b outer-c] [1 2 3]))

(def {:config {:db {:host h}}} {:config {:db {:host "localhost"}}})
(assert (= h "localhost"))

(def {:point [_ target]} {:point [:skip :target]})
(assert (= target :target))
```

## In function parameters

```lisp
(defn magnitude [{:x x :y y}] (+ x y))
(assert (= (magnitude {:x 3 :y 4}) 7))
```

## In let

`let` binds in order, so a later binding reads an earlier one.

```lisp
(assert (= (let [(a b) (list 10 20)] (+ a b)) 30))
(assert (= (let [(a b) (list 3 4) total (+ a b)] total) 7))
```

## Mutable destructuring

`var` with a pattern makes every name it binds mutable.

```lisp
(var [mx my] [10 20])
(assign mx (+ mx my))
(assert (= mx 30))
```

## A pattern is not expanded

No macro expands inside a binding pattern or a parameter list, so a list
pattern whose head names a macro binds that name, as in `match`
([match.md](match.md)). Each value and each body expand as code.

```lisp
(assert (= (let [(when w) (list 1 2)] [when w]) [1 2]))
(assert (= ((fn (unless u) [unless u]) 1 2) [1 2]))
(assert (= (let [v (when true 5)] (unless false v)) 5))
```

Epoch 20 makes this change, and no rule can find a pattern whose head names a
macro. A file of epoch 19 or older therefore reads each pattern the same way:

```lisp
(def old-file "(elle/epoch 19)\n(let [(when w) (list 1 2)] [when w])")
(assert (= ((get (get (compile/whole-module old-file "<doc>") 0) 1)) [1 2]))
```

## Error semantics

A missing element or key signals an error. Use `match` for a pattern that may
not fit, or `protect` to catch the error.

```lisp
(assert (not (first (protect (let [(a b c) (list 1)] a)))) "too few elements")
(assert (not (first (protect (let [{:missing m} {:other 1}] m)))) "no such key")

(def (s t) (list 1 2 3 4 5))
(assert (= t 2) "extra elements are ignored")
```

---

## See also

- [destructuring-advanced.md](destructuring-advanced.md) — guards, match patterns
- [bindings.md](bindings.md) — def, var, let, letrec, scope rules
- [match.md](match.md) — pattern matching with dispatch
- [functions.md](functions.md) — destructuring in function params
