# Macros: the design

<!-- audited: 2026-12-06 -->

Where macros are going: a macro is a lexical binding and a sealed value, the analyzer expands it, and the fold answers questions of type.

[macros.md](../macros.md) states how a macro expands today. The documents
beside this one state the design it becomes. [plan.md](plan.md) states the
order it lands in, the parts that are built, and the decisions still open.

## Where the macro system stands

[macros.md](../macros.md) states how the expander finds a macro today. Each
claim below runs as written:

```lisp
; A definition in a function body reaches the code after that function.
(assert (= 1 (eval '(begin (defn f [] (defmacro inner [] 1) (inner)) (inner)))))

; A symbol argument is not its datum.
(defmacro is-foo? (x) (= x 'foo))
(assert (not (is-foo? foo)))

; A user macro replaces one that a prelude template uses.
(assert (= :hijacked
           (eval '(begin (defmacro if-let (& xs) :hijacked) (when-let [x 1] x)))))
```

An expansion reclaims every heap value it built when it ends. A value it
stored in a `begin-for-syntax` table goes too, and a later expansion reads
that value (#1557).

## The rule

A macro reads what is settled before it runs, and it checks what settles after
it. An expansion happens at one point of one pass over the unit, so the rule
sorts every fact a macro could want:

| Fact | Settled | What a macro does |
|------|---------|-------------------|
| The binding an identifier resolves to | before | reads it ([binding.md](binding.md), [syntax.md](syntax.md)) |
| The value of a static binding | before | reads it ([static.md](static.md)) |
| The special forms a subform expands to | before | reads them ([walks.md](walks.md)) |
| An inferred type or signal | after, over the whole unit | writes the question into the program ([types.md](types.md)) |

## Terms

| Term | Meaning |
|------|---------|
| Head | The first element of a list form |
| Static | A binding is static when the compile holds its value |
| Sealed | Immutable all the way down, as [sealing.md](../impl/image/sealing.md) defines it for an image |
| Place | A template places an argument where it puts the argument in a position that runs |

## Expansion stays pure

A transformer stays deterministic and contained, as
[compile.md](../modules/compile.md) states. This design depends on that rule
more than the module system does. A static value becomes a constant of the
unit, so the unit's inputs must fix it. A body walk expands a subform that the
analyzer expands again, so both expansions must agree.
