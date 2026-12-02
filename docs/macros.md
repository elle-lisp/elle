# Macros

<!-- audited: 2026-12-01 -->

Elle's macros run as ordinary Elle code at expansion time, and are hygienic by
sets of scopes; `syntax/<-datum` breaks hygiene on purpose.

This document states what a macro does today.
[The design](macros/overview.md) states what the macro system becomes.

## Defining a macro

A macro is a name, a parameter list and a body. At expansion time the arguments
arrive unevaluated, each as a syntax object ([syntax.md](macros/syntax.md)).
The body runs in the VM with the whole language, and the syntax it returns
replaces the call. The body usually builds its result with quasiquote.

```lisp
(defmacro my-when (test & body)
  `(if ,test (begin ,...body) nil))

(assert (= (my-when true 1 2) 2))
(assert (= (expand-macro '(my-when ok (f))) '(if ok (begin (f)) nil)))

(defmacro args [a &opt b & more] (list 'quote [a b more]))
(assert (= [(args 1) (args 1 2 3)] [[1 nil ()] [1 2 '(3)]]))
```

- **`define-macro`** is an alias for `defmacro`.
- **The parameter list** is a function's ([functions.md](functions.md)), so a
  parameter may be a pattern. `defmacro` refuses `&keys` and `&named`, because
  each argument is a syntax object. A list that `fn` refuses fails the first
  call.
- **A wrong argument count** is a compile error.
- **Expansion recurses**, so a macro may expand to another macro call. The depth
  is limited to 200, which stops an expansion that never ends.
- **`(macro? name)`** answers whether `name` names a macro, at expansion time.
- **`(expand-macro 'form)`** expands a quoted form and returns the result as
  data. Any argument that is not a quoted form is a compile error that names
  `expand-macro`.
- **A `defmacro` form expands to `nil`**, so a definition inside a `begin`
  produces no code.

```lisp
(let [[ok? err] (protect (compile/whole-module "(expand-macro (f 1))" "<doc>"))]
  (assert (not ok?))
  (assert (string/contains? (get err :message) "expand-macro")))
```

## A template builds code

A quasiquote in a macro body, or in a `begin-for-syntax` definition, builds
code. Each symbol of its template is a syntax object, which carries the scopes
of the place the template was written, as the hygiene section below states. A
quasiquote anywhere else builds data, and its symbols are symbols
([syntax.md](syntax.md)).

In such a template, `,...` spreads a syntax object's children, so an argument
written as a list or an array spreads as its forms:

```lisp
(defmacro let-all [bindings & body] `(let [,...bindings] ,...body))
(assert (= (let-all [a 1 b 2] (+ a b)) 3))
```

A macro may return a template that holds another template, so a macro can
define a macro. The inner level reaches the defined macro as a quasiquote.

```lisp
(defmacro def-adder [name n]
  `(defmacro ,name [x] `(+ ,x ,,n)))
(def-adder add5 5)
(assert (= (add5 1) 6))

(eval '(defmacro inc1 [x] `(+ ,x 1)))
(assert (= (eval '(inc1 2)) 3))

(defmacro quoted-when [] (list 'quote '(when true 1)))
(assert (= (quoted-when) '(when true 1)) "a quote a macro returns stays data")
```

Two limits, both listed in [warts.md](warts.md): a macro cannot return an
improper list such as `(pair 1 2)`, and a macro cannot be exported from a
module.

## A template places each argument once

A template that puts one argument at two positions compiles the argument twice,
and evaluates it twice when both positions run. A nested call of such a macro
multiplies its body at every level ([types.md](macros/types.md)). So the
expander checks each expansion, and the linter warns with `W006`
`argument-placed-twice` at an argument the expansion holds more than once:

- **A compound argument counts**: a list, an array, a struct or a set form. A
  name or a literal may appear at any number of positions, because a copy of
  one costs nothing.
- **A position inside a quote does not count**, because a quote does not run.
  `assert` quotes its predicate beside the one position that evaluates it.
- **A position inside another macro call counts**, because that call may place
  the argument in turn.

The warning names the macro. Bind the argument once with `let`, or join the
arms that compute one value with `block` and `break` ([types.md](macros/types.md)).
No macro in the prelude places an argument twice.

```lisp
(defn placed-twice [src]
  (filter (fn [d] (= (get d :rule) "argument-placed-twice"))
          (compile/diagnostics (compile/analyze src))))

(def twice "(defmacro twice [x] `(begin ,x ,x))\n")
(let [found (placed-twice (string twice "(twice (println 1))"))]
  (assert (= (length found) 1) "a call placed twice")
  (assert (= (get (first found) :code) "W006"))
  (assert (string/contains? (get (first found) :message) "twice") "naming the macro"))
(assert (empty? (placed-twice (string twice "(def y 1) (twice y)")))
        "a name copies freely")
(assert (empty? (placed-twice "(defmacro show [x] `(begin (quote ,x) ,x))\n(show (println 1))"))
        "a quote does not run")
(assert (empty? (placed-twice "(each x in [1 2] (println x))")))
(assert (empty? (placed-twice "(if-let [a 1 b 2] (println a b) (list))")))
```

## What a macro body may do

A macro body runs while a compile waits for it, and what it returns becomes
part of the unit. So the unit's own inputs decide what the body does. It may
signal an error, but it reads no state outside the unit and changes none:

- **A macro call runs under a fuel budget** ([runtime.md](runtime.md)). The
  budget counts silent code, the fibers the body resumes and the expansions it
  starts. A body that exhausts it fails the compile, and the error names the
  macro.
- **A body spends no effect capability and reads no ambient state.** Every
  expansion withholds `|:ffi :io :exec :gpu :os-signal :fs :net :ambient
  :import :inspect|`, beside what the fiber whose code started the compile
  withholds. A primitive that needs one is denied, and the compile fails naming
  the macro and the primitive ([capabilities.md](signals/capabilities.md)). So
  a body cannot print, read a file, open a socket, load a library or import a
  module. Nor can it read the environment, the arguments, the pid, the clocks,
  `vm/config`, the signal registry, `hash`, the standard ports, or the VM's
  caches and gauges. It cannot read what a closure captured with `fn/captures`
  either. `(doc name)` names the bits an expansion withholds that a primitive
  needs.
- **No parent mediates the denial.** An expansion cannot pause, so a denial
  that leaves the body fails the compile, whatever the compiling fiber's mask
  names. A fiber inside the body whose mask names the bit catches the denial,
  as any parent does. The denied call never runs, so the body goes on with a
  value its own code chose. Code the compile produces runs with the fiber's own
  capabilities.
- **The primitives the compile binds are an input.** `vm/list-primitives`,
  `doc` and `vm/primitive-meta` answer for each in a body as they do at run
  time, a primitive the host registers included ([embedding.md](embedding.md)).
- **A plugin's primitive runs** unless it declares a capability the expansion
  withholds.
- **A macro defined at the REPL reaches later REPL lines only.** A file that a
  line imports expands against the prelude, its own macros and the macros of
  the files it includes.

An `include-file` reads its file as an input of the compile, not as an effect
of a macro, so every compile reads it. The fiber that started the compile still
needs `:fs` for it.

```lisp
(defn compile-error [form]
  (let [[ok? err] (protect (eval form))]
    (assert (not ok?) "the compile fails")
    (get err :message)))

(def spin '(begin (defmacro spin [] (forever nil)) (spin)))
(assert (string/contains? (compile-error spin) "macro 'spin'") "naming the macro")

(def home '(begin (defmacro home [] (protect (sys/env "HOME"))) (home)))
(let [msg (compile-error home)]
  (assert (string/contains? msg "macro 'home'") "naming the macro")
  (assert (string/contains? msg "sys/env") "and the primitive, past the protect"))

(def pid '(begin (defmacro pid []
                   (fiber/resume (fiber/new (fn [] (sys/pid)) |:halt :error|)))
                 (pid)))
(assert (string/contains? (compile-error pid) "sys/pid") "a mask without :ambient")

(defmacro mediated []
  (let [f (fiber/new (fn [] (sys/pid)) |:ambient|)]
    (get (fiber/resume f) :denied)))
(assert (= (mediated) |:ambient|) "a fiber in the body catches the denial")

(def shout '(begin (defmacro shout [] (println "expanding")) (shout)))
(assert (string/contains? (compile-error shout) "macro 'shout'") "printing is an effect")

(def peek '(begin (defmacro peek [] (file/read "/etc/hostname")) (peek)))
; file/read is a standard library function, and the primitive it calls first
; is port/open, so the denial names port/open.
(assert (string/contains? (compile-error peek) "port/open") "a fiber that withholds nothing")
(let [f (fiber/new (fn [] (eval peek)) |:fs :error| :deny |:fs|)]
  (assert (= (get (fiber/resume f) :error) :compile-error) "no denial escapes the compile"))

(def peer '(begin (defmacro peer [] (fn/captures (fn [] 1))) (peer)))
(assert (string/contains? (compile-error peer) "fn/captures") "a closure's captures stay closed")

(assert (string/contains? (doc sys/env) ":ambient"))
(assert (string/contains? (doc fn/captures) ":inspect"))
(assert (not (string/contains? (doc string/join) ":ambient")))
```

The check at run time does not reach two reads. Under `eval`, a macro body
runs on the caller's fiber, so a parameter it calls answers the caller's
dynamic binding. A closure, a syntax object and a parameter order by their
address, so a macro that sorts them may expand differently in two processes
(#1387).

## Hygiene: sets of scopes

A name a macro introduces cannot capture a name at its call site, and a call
site cannot capture a name the macro's template uses. Elle implements Racket's
sets-of-scopes model (Matthew Flatt, 2016): every identifier carries a set of
scopes, and each expansion mints a fresh *intro* scope.

```lisp
(defmacro my-swap (a b)
  `(let [tmp ,a] (assign ,a ,b) (assign ,b tmp)))

(def @tmp 100)
(def @x 1)
(def @y 2)
(my-swap x y)
(assert (= [x y tmp] [2 1 100]))   ; the macro's tmp is not the caller's
```

The expansion stamps the intro scope on the arguments, then flips it on the
result. Identifiers that came from the template gain the scope; identifiers that
came from the arguments lose it again, and so keep their call-site scope sets.

A binding is visible to a reference when the binding's scope set is a subset of
the reference's. When several bindings match, the one with the largest set
wins. In the swap above, with call-site scope `{0}` and intro scope `3`:

| Reference | Candidate binding | Subset? |
|-----------|-------------------|---------|
| template `tmp`, scopes `{0, 3}` | caller's `tmp`, `{0}` | yes |
| template `tmp`, scopes `{0, 3}` | macro's `tmp`, `{0, 3}` | yes, and larger, so it wins |
| caller's `tmp`, scopes `{0}` | macro's `tmp`, `{0, 3}` | no, so it is invisible |

**Referential transparency.** A free name in a template resolves where the macro
was defined, not where it is called. Inside a local frame, a binding is visible
to a template reference only if it carries that reference's intro scope. A
call-site `let` therefore cannot shadow a name the template uses:

```lisp
(defn helper [x] (* x 10))
(defmacro scaled (e) `(helper ,e))

(let [helper (fn [x] :shadowed)]
  (assert (= (scaled 2) 20)))   ; the template's helper is the top-level one
```

`gensym` is still available for a unique name that has nothing to do with
hygiene, such as a generated global.

### An expansion depends on its unit alone

A unit is what one compile expands: a file, a REPL line, or the datum one
`eval` compiles. The scopes an expansion mints, and the names `gensym` answers
while it runs, carry the unit's tag and a count that starts at zero in the unit
([impl/syntax.md](impl/syntax.md)). A unit therefore expands to the same tree in
every process, whatever the process expanded before it, and two units mint
different names. Outside an expansion, `gensym` counts across the process, so
two calls at run time answer two symbols. A `begin-for-syntax` definition
belongs to the unit that makes it, so a later `eval` does not see one an
earlier `eval` made.

```lisp
(def fresh-name '(begin (defmacro fresh [] (list 'quote (gensym "t"))) (fresh)))
(def other-unit '(begin (defmacro other [] (list 'quote (gensym "t"))) (other)))
(assert (= (eval fresh-name) (eval fresh-name)) "one unit expands to one name")
(assert (not (= (eval fresh-name) (eval other-unit))) "two units, two names")
(assert (not (= (gensym "t") (gensym "t"))) "two calls at run time, two symbols")

(eval '(begin-for-syntax (def helper (fn [] 42))))
(eval '(defmacro uses-helper [] (helper)))
(let [[ok? _] (protect (eval '(uses-helper)))]
  (assert (not ok?) "a later eval does not see the helper"))
```

## Breaking hygiene on purpose: `syntax/<-datum`

`(syntax/<-datum context datum)` builds a syntax object that carries
`context`'s scopes, and the intro scope is never stamped on it. It therefore
binds and resolves at the call site, which is what an anaphoric macro needs:

```lisp
(defmacro aif (test then else)
  `(let [,(syntax/<-datum test 'it) ,test]
     (if ,(syntax/<-datum test 'it) ,then ,else)))

(assert (= (aif (+ 1 2) (+ it 10) 0) 13))
```

When `context` is a plain value rather than a syntax object, the result gets
empty scopes, and ordinary lexical scoping applies. `(syntax/->datum stx)`
strips the scopes and returns the plain value.

## Syntax objects

[syntax.md](macros/syntax.md) states what a transformer receives, and the
`syntax/` operations that read and rebuild a node.
[syntax-case.md](macros/syntax-case.md) states `syntax-case`.

## Macros in the prelude

[src/prelude.lisp](../src/prelude.lisp) defines the everyday forms as ordinary macros:

| Macro | Purpose |
|-------|---------|
| `defn`, `let*` | Function definition; sequential `let` alias |
| `when`, `unless`, `case` | Conditionals |
| `if-let`, `when-let`, `when-ok` | Conditional binding |
| `try`/`catch`, `protect`, `defer`, `with` | Errors and cleanup |
| `each`, `forever`, `repeat` | Loops |
| `->`, `->>`, `as->`, `some->` | Threading |
| `apply` | Spread the final argument |
| `yield*` | Delegate to a sub-fiber, yielding its values |
| `ffi/defbind`, `ffi/with-stack` | FFI convenience |

`match`, `cond`, `if` and `while` are special forms, not macros.

## Implementation

[The expander's design](../src/syntax/expand/overview.md) documents its
dispatch, argument wrapping, the transformer cache, and its invariants. [impl/syntax.md](impl/syntax.md) documents the syntax tree the
expander rewrites.
