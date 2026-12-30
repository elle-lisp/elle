# Bodies across epochs 17 and 18

<!-- audited: 2026-12-30 -->

Epoch 17 moves no `def` that stands outside a body, and epoch 18 refuses a function that reads a later `def`.

[epochs.md](../epochs.md) states how migration runs and lists every rule.
[bindings](../bindings.md) states the scope each epoch gives a `def`.

## Epoch 17 carries no rule

From epoch 17 a `def` or `var` binds only where it stands directly in a body
([bindings](../bindings.md)). Up to epoch 16 one in a branch, a loop body or an
operand bound its name in the body around it. Migration runs before expansion,
and a macro may put a `def` anywhere in its expansion, so no rule can tell where
a `def` stands. The epoch carries no rule. The compiler refuses each such `def`
after expansion, at every epoch, and the author moves it into a `let` or a
`block`:

```lisp
(defn migrated [source]
  "The forms SOURCE holds, migrated from the epoch it declares, as data."
  (map syntax/->datum (compile/read-forms source "<doc>")))

(def old-def "(elle/epoch 16)
              (defn f [c] (when c (def x 1) (+ x 1)))")
(assert (= (migrated old-def)
           '((defn f [c] (when c (def x 1) (+ x 1)))))
        "no rule moves the def")
(let [[ok? err] (protect (compile/whole-module old-def "<doc>"))]
  (assert (not ok?) "the compiler refuses the file")
  (assert (string/contains? (get err :message) "a def binds only directly in a body")))
```

A loop body is a body at every epoch, so a `def` there compiles and binds on
each pass. In a file of epoch 16 or earlier, a read before that `def` in the
loop, or after the loop, finds the binding outside the loop, or none:

```lisp
(def old-loop "(elle/epoch 16)
               (defn f [] (while false (def x 1)) x)")
(let [[ok? err] (protect (compile/whole-module old-loop "<doc>"))]
  (assert (not ok?) "the read after the loop finds no x")
  (assert (string/contains? (get err :message) "undefined variable: x")))
```

## DefsBeforeReads

Refuses a body whose meaning epoch 18 changes. Epoch 18 binds a name from its
`def` onward ([bindings](../bindings.md)). Up to epoch 17 a body bound every
name before any form ran, so a function could read a `def` after it. At epoch
18 that read finds a binding outside the body, or none. The rule changes no
form. The compiler refuses the file at the first such read. `elle rewrite` names
each one and leaves the file as it stands ([epochs](../epochs.md)). The rule
carries no data, and runs after every other rule.

```lisp
(defn refusal [source]
  "The message the migration of SOURCE signals."
  (let [[ok? err] (protect (compile/read-forms source "<doc>"))]
    (assert (not ok?) "the migration refuses the file")
    (get err :message)))

(assert (string/contains? (refusal "(elle/epoch 17)
                                    (def f (fn [] n))
                                    (println 1)
                                    (def n 1)")
                          "'n' is read before its def")
        "a function that reads a later def is refused")
```

A forward read is a read of a name inside a `fn` form, in a form that stands
before the body's first `def` or `var` of that name. The rule reads the file's
forms, and the body of each `fn`, `let`, `letrec`, `block` and `parameterize`
it reaches. A `begin` that stands directly in a body passes its forms to that
body.

Migration runs before expansion, so the rule reads only the special forms the
analyzer knows. A list whose head names a `def` or `var` of the body is a call
of that binding, and the rule reads it. Any other list whose head names no
special form may be a macro call, and a macro may put a `def` or a read
anywhere in its expansion. The rule reads no part of such a list, a prelude
macro such as `defn` and a user's macro alike. A read the rule does not see
compiles at epoch 18 as written:

```lisp
(assert (= (migrated "(elle/epoch 17)
                      (def f (fn [] (with-temp-dir d (def n 1) (fn [] n))))
                      (def n 2)")
           '((def f (fn [] (with-temp-dir d (def n 1) (fn [] n))))
             (def n 2)))
        "the rule reads no part of a macro call")
```

Up to epoch 17 a direct read of a name in its own `def`'s value read the
binding before that `def`. From epoch 18 that read is a compile error
([bindings](../bindings.md)), so the rule leaves it to the compiler.

