# The data form

<!-- audited: 2026-12-20 -->

How Elle code reads the IR as data: one struct per function of a unit, one per block, and one per instruction.

[The region IR](ir.md) says what the IR holds, and [the judgment](judgment.md)
names the verifier and leek, which read it in this form. The rules of
[datalog](datalog.md) read facts, and an extractor written in Elle derives
those facts from this form. `compile/lir` answers this implementation's
[LIR](../impl/lir.md) in it, read from a closure or compiled from source text.

## A unit

A unit is an array of function structs. A unit read from a closure starts with
that closure's function, then each function it makes at any depth, in the order
of its closure id. A unit compiled from source starts with the entry function,
then each closure in the order of its closure id.

| Key | Value |
|-----|-------|
| `:id` | the closure id, or nil for the entry function |
| `:name` | the symbol the binder gave the lambda, or nil |
| `:doc` | the lambda's docstring, or nil |
| `:arity` | `[min max]`, where `max` is nil for a function that takes any number past `min` |
| `:params` | the number of parameters |
| `:captures` | the symbol of each captured binding, or `:synthetic`, in environment order |
| `:slots` | one entry per local slot: the symbol of the binding the slot holds, `:synthetic`, or nil |
| `:entry` | the label of the entry block |
| `:blocks` | the blocks, in the order the lowerer appended them |

Each parameter holds the local slot of its index. The environment holds the
captures, then one position per local slot. So an environment index below the
capture count names a capture, and any other index `i` names the slot `i` less
that count. A slot that no binding holds, such as a temporary or a
block's result, has a nil entry.

The form names a binding in a slot, a capture or a cell's name. There a
compiler-made binding reads the name the compiler gave it, such as
`__scrutinee`, or `:synthetic` where the binding has no name.

## A block

| Key | Value |
|-----|-------|
| `:label` | the block's label |
| `:instrs` | the block's instructions, in order |
| `:term` | the block's terminator |

## An instruction

An instruction is a struct. Its `:kind` is the name of its variant in kebab
case, so `LoadLocal` is `:load-local`. Each field of the variant is a key, its
name in kebab case, so `closure_id` is `:closure-id` and the operator of a
`BinOp` is `:op`. `:at` holds the source position as `[line col]`, or nil where
the instruction has none.

| A field holds | Its value |
|---------------|-----------|
| a register, a label, a slot, an index, a static region, a closure id | an integer |
| a list of registers, of slots or of static regions | an array of integers |
| an immediate constant | the constant: nil, the empty list, a boolean, a number, a symbol or a keyword |
| a compile-time value | the value, a native function included |
| a heap literal's template | the literal, as a value |
| an offer | `[position slot]` |
| an operator or an operand proof | a keyword, as `:add`, `:int-to-float` or `:unproven` |
| signal bits | a set of keywords, one for each bit's signal |
| a symbol | the symbol |
| a flag | a boolean |

A terminator is a struct of the same shape. `Return` and `Jump` carry one
field each, named `:value` and `:target`. The fields of `Branch` are `:cond`,
`:then-label` and `:else-label`, and those of `Emit` are `:signal`, `:value`
and `:resume-label`.

`compile/kinds` answers each kind `compile/lir` can give, as keywords: every
instruction kind of this implementation's LIR, then every terminator kind.

## The region IR's additions

[The region IR](ir.md) adds the Release, Param and Move instructions, block
parameters and the out register. A hand-built unit holds them, and
`compile/lir` answers none of them yet.

| Where | Key | Value |
|-------|-----|-------|
| a block | `:params` | the register each parameter defines, in order |
| a Jump | `:args` | the register of each argument, in the order of the target's parameters |
| a Branch | `:then-args`, `:else-args` | the register of each argument to that target |
| a Release | `:kind :release`, `:value` | the register of the value it releases |
| a Param | `:kind :param`, `:dst`, `:index` | the register it writes, and the parameter's index |
| a Move | `:kind :move`, `:value`, `:into` | the register of the value it moves, and the register of its container |
| a StoreCaptureCell, a call at a resumed parameter, a call to a native that takes a value out and does not return it | `:out` | the register of the value it takes out |

A block without `:params` takes no parameter, and a Jump or a Branch without
an arguments key hands none. A Move without `:into` gives its value to the
fiber ([moves](moves.md)).

## Natives

A call names its callee by a register, and a `:value-const` may load a native
function into it. A native function carries no name of its own, so
`compile/primitives` gives each native's function as `:fn` beside its name. It
also gives the region declaration this implementation reads for the native.
`:effect` names its variant in kebab case, as `:pass-through`, and
`:effect-args` lists the argument indexes the variant names. `:embeds` lists
the arguments a fresh result embeds, and `:moves-out` says whether the result
is an element taken out of an argument.

`:spec` holds the native's signature ([signatures](signature.md)), or nil for a
native that declares none. It is a struct: `:params` holds one mode per fixed
parameter, `:rest` the mode of each argument past them or nil, and `:result`
the kind. `:mutable` is true where the native declares its fresh result
mutable, and false otherwise. `:takes` holds the index of the parameter the
native takes a value out of, or nil. For a native that declares by type,
`:spec` is nil, and `:by-type` holds a struct from each type keyword that
`type-of` answers to a signature in the same layout. It is nil for any other
native.

| Mode | Written |
|------|---------|
| borrowed, returned, copied, crosses, resumed | `:borrowed`, `:returned`, `:copied`, `:crosses`, `:resumed` |
| stored into another parameter or into the fresh result | `[:stored [:param j]]`, `[:stored :result]` |

| Kind | Written |
|------|---------|
| immediate, fresh, alias, taken | `:immediate`, `:fresh`, `:alias`, `:taken` |
| itself, the payload of a parameter | `[:itself i]`, `[:payload i]` |

```lisp
(fn []
  (def {:example example} ((import "../spec.md")))

  (defn native [name]
    "The struct compile/primitives gives for the native NAME."
    (first (filter (fn [p] (= (get p :name) name)) (compile/primitives))))

  {:native native
   :fences [(example 'insert :doc "insert stores its value into its array, and returns the array itself."
              :check (fn []
                       (def ins (get (native "insert") :spec))
                       (and (= [:returned :borrowed [:stored [:param 0]]] (get ins :params))
                            (= [:itself 0] (get ins :result)))))
            (example 'fiber/resume :doc "fiber/resume passes its value to the fiber."
              :check (fn [] (= :crosses (get (get (native "fiber/resume") :spec) :rest))))
            (example 'first :doc "first declares by type: a list's element is an alias, and a string's grapheme fresh."
              :check (fn []
                       (def by (get (native "first") :by-type))
                       (and (nil? (get (native "first") :spec))
                            (= [:returned] (get (get by :list) :params))
                            (= :alias (get (get by :list) :result))
                            (= :fresh (get (get by :string) :result)))))]})
```
