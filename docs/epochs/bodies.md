# Bodies across epochs 17 and 18

<!-- audited: 2026-11-30 -->

The epoch 17 and 18 rules: a `def` outside a body moves into a `let`, and a function that reads a later `def` is refused.

[epochs.md](../epochs.md) states how migration runs and lists every rule. The
two rules here read each body of the tree, so they run after every other rule,
epoch 17's first. [bindings](../bindings.md) states the scope each epoch gives a
`def`.

## DefIntoLet

Moves a `def`, `var` or `defn` that stands outside a body into a `let`
([bindings](../bindings.md)). The rule carries no data, and runs after every rule
in the range but `DefsBeforeReads`.

Migration runs before expansion, so the rule reads only the forms whose shape
it knows without expanding them:

| Where the `def` stands | What takes its place |
|------------------------|----------------------|
| a form after the first operand of `when`, `unless`, `while` or `repeat`, or any form of `forever` | a `let` from the `def` to the end of the form |
| any other operand of a form the rule knows: a branch of `if`, a clause of `cond`, an operand of `and` or `or`, a test, a binding's value | `(let [x v] x)` |
| a `begin` or `do` anywhere but directly in a body the rule knows | a `let` in its place |

Each `def` in a run of them becomes one binding of the same `let`. A `var`
binds its name with `@`, and a `defn` binds its name to a `fn`. The forms after
the run are the body of the `let`, so a `def` among them already stands in a
body. When no form follows the run, the body reads the last name, so the form
keeps its value. The top of a quasiquote template may land in a body, so a
`begin` there stays.

The rule leaves a `def` as written where a `let` could change what a read
finds. That is a read of its name in the body around it, outside the new `let`
and before that body binds the name again. A read before the `let` counts,
because a loop or an earlier function can reach the `def`. So does a read in
the `def`'s own value or in an earlier binding of the same `let`.

A read does not count when another `def` of the name stands before it in one
sequence with it: a body, a `begin`, or the forms of a `when`, `unless`,
`while`, `repeat` or `forever` after the test. Up to epoch 16 that `def` binds
the name again, so the read finds that `def`, never the one that moves. Two
forms that each define and then read one name therefore move apart:

```lisp
(defn migrated [source]
  "The forms SOURCE holds, migrated from the epoch it declares, as data."
  (map syntax/->datum (compile/read-forms source "<doc>")))

(assert (= (migrated "(elle/epoch 16)
                      (g (begin (def a 1) a))
                      (g (begin (def a 1) a))")
           '((g (let [a 1] a))
             (g (let [a 1] a))))
        "each def moves into a let of its own")
```

A read inside a form that binds the name again finds that binding, so it does
not count either. Such a form is a `fn`, a `let` form, an `each`, or one of the
prelude's `if-let`, `when-let`, `when-ok`, `with` and `with-temp-dir`. The
`else` of an `if-let` stands inside the binding of its first name.

A `def` that may not run, and that a read after its form reaches, becomes an
`assign` instead. Up to epoch 16 that read finds the `def` when it ran, and
otherwise the binding before it. The rule therefore binds the name mutably,
directly in the body and just before the form that holds the `def`, and the
`def` assigns it. The new binding holds the binding before it, or `nil` when
nothing in the file binds the name there: an earlier `def` in a body around
it, a parameter, or a binding of a `let` form or an `each`. A `defn` assigns
its `fn`.

```lisp
(assert (= (migrated "(elle/epoch 16)
                      (defn f [c]
                        (when c (def x 1))
                        x)")
           '((defn f [c]
               (def @x nil)
               (when c (assign x 1))
               x)))
        "a def that may not run assigns a binding the body makes")
```

The rule does this only when the `def` binds one name, and no read before the
form, or in the form outside the `def`'s sequence, reaches it. Each form
between the body and the `def` must also pass the `def` to the body, as `if`,
`cond`, `when`, `unless`, `and`, `or`, `while`, `forever` and `begin` do. So
do the value of a `def`, an `assign`, a `match` and a `parameterize` binding.
Up to epoch 16 a `let` binding's value, an `each` collection, `repeat`, a
`match` guard and a form the rule does not know keep the `def` inside them, so
the rule leaves a `def` there. From epoch 18 a new binding that reads its own
name, such as `(def @x x)`, reads itself before its initialization, which is a
compile error ([bindings](../bindings.md)). A skipped `def` of a name that only
a global binds now reads `nil`, where it read the global before.

The rule also leaves three kinds of `def` it cannot read. One stands directly
in a form the rule does not know, such as a call or a user's macro. One has a
name that a template fills in. One binds a pattern, and no form follows it to
give the value. The compiler then reports each `def` the rule leaves, and `elle
rewrite` names it.

## DefsBeforeReads

Refuses a body whose meaning epoch 18 changes. Epoch 18 binds a name from its
`def` onward ([bindings](../bindings.md)). Up to epoch 17 a body bound every
name before any form ran, so a function could read a `def` after it. At epoch
18 that read finds a binding outside the body, or none. The rule changes no
form. The compiler refuses the file at each such read, and `elle rewrite`
names each one. The rule carries no data, and runs after `DefIntoLet`.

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

