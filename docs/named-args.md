# Named Arguments

<!-- audited: 2026-11-30 -->

Elle supports optional positional parameters, named keyword parameters,
and collected keyword arguments.

## &opt — optional positional

Parameters after `&opt` are `nil` if not provided.

```lisp
(defn greet [name &opt greeting]
  (string (or greeting "Hello") ", " name "!"))

(assert (= (greet "Alice") "Hello, Alice!"))
(assert (= (greet "Bob" "Hey") "Hey, Bob!"))
```

## &named — named keyword parameters

Parameters after `&named` are passed by keyword at call sites. A keyword
the function does not name is an error.

```lisp
(defn connect [host port &named timeout]
  [host port timeout])

(assert (= (connect "localhost" 8080 :timeout 30) ["localhost" 8080 30]))
(assert (= (connect "localhost" 8080) ["localhost" 8080 nil]))

(let [[ok? err] (protect (connect "localhost" 8080 :retries 3))]
  (assert (not ok?))
  (assert (string/contains? (get err :message) "unknown named parameter :retries")))
```

### default

`default` is a macro that sets a named parameter's value only when it is
`nil`. Values like `0`, `false`, and `""` are kept — only `nil` triggers
the default. `default` assigns, so the parameter must be mutable: declare
it with `@`.

```lisp
(defn open-window [&named @title @width @height]
  (default title "Elle")
  (default width 800)
  (default height 600)
  {:title title :width width :height height})

(assert (= (open-window) {:title "Elle" :width 800 :height 600}))
(assert (= (open-window :title "Demo" :width 1024)
           {:title "Demo" :width 1024 :height 600}))

# false and 0 are NOT replaced by default:
(defn f [&named @flag] (default flag true) flag)
(assert (= (f :flag false) false))
```

## &keys — keyword args collected as struct

`&keys` collects all keyword arguments into a struct, which is empty when
the caller passes none.

```lisp
(defn request [method path &keys opts]
  [method path opts])

(assert (= (request "GET" "/" :timeout 30 :headers {:accept "text/html"})
           ["GET" "/" {:timeout 30 :headers {:accept "text/html"}}]))
(assert (= (request "GET" "/") ["GET" "/" {}]))
```

---

## See also

- [functions.md](functions.md) — fn, defn, closures
- [structs.md](structs.md) — keyword args are structs
- [bindings.md](bindings.md) — `@` mutability, and why a `def` cannot copy a
  parameter of its own name
