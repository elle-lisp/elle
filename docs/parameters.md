# Dynamic Parameters

<!-- audited: 2026-12-30 -->

Dynamic parameters are fiber-local variables with scoped rebinding.
They provide dynamic scope without breaking lexical scope rules.

## Creating parameters

```lisp
(def *verbose* (make-parameter false))
(*verbose*)                ; => false
(parameter? *verbose*)     ; => true
```

## Scoped rebinding

`parameterize` temporarily overrides a parameter's value for the
dynamic extent of its body.

```lisp
(def *indent* (make-parameter 0))

(defn show-level []
  (println (string/repeat "  " (*indent*)) "level " (*indent*)))

(show-level)               ; "level 0"

(parameterize ((*indent* 1))
  (show-level)             ; "  level 1"
  (parameterize ((*indent* 2))
    (show-level)))         ; "    level 2"

(show-level)               ; "level 0" (restored)
```

## Built-in parameters

`*stdout*` and `*stderr*` are dynamic parameters. Rebinding them
redirects output:

```lisp
; (parameterize ((*stdout* my-port))
;   (println "goes to my-port, not terminal"))
```

`*io-keepalive*` is how long an idle I/O worker thread waits for another
operation before it retires, in seconds. `nil` takes the runtime's own
default, and `0` turns worker reuse off. A scheduler reads it when it makes
its backend, so bind it around the `ev/run` whose I/O it should govern:

```lisp
(assert (= :done (parameterize ((*io-keepalive* 0))
                    (ev/run (fn [] (ev/sleep 0) :done))))
        "bind *io-keepalive* around the ev/run whose backend it governs")
```

### The program's arguments

`*arguments*` holds the program's command-line arguments, a list of strings
([config](config.md) says which arguments are the program's). The runtime binds
it when it starts a program, and the list is empty when none follow. A program
reads it as any parameter, and `parameterize` gives other arguments to the code
it calls:

```lisp
(assert (list? (*arguments*)))

(defn verbose? []
  (any? (fn [arg] (= arg "-v")) (*arguments*)))

(assert (parameterize ((*arguments* (list "-v" "in.txt"))) (verbose?)))
```

A read of a parameter is not `:ambient`, so a fiber denied `:ambient` reads the
arguments that its creator bound. A worker that `sys/spawn` starts is a new
instance, whose arguments are the empty list.

```lisp
(def sandboxed
  (parameterize ((*arguments* (list "a" "b")))
    (fiber/new (fn [] (*arguments*)) |:error| :deny |:ambient|)))
(assert (= (list "a" "b") (fiber/resume sandboxed)))
```

Up to epoch 22 the primitive `sys/args` answered this list. In a file of an
older epoch, `sys/args` reads as `*arguments*` ([epochs](epochs.md)).

---

## See also

- [io.md](io.md) — ports and output
- [bindings.md](bindings.md) — lexical bindings
