# The language specification

<!-- audited: 2026-12-23 -->

What the specification of Elle holds, what it leaves to an implementation, and
how a test says which of the two it checks.

The specification is not complete. This document owns its design, names the
parts that are written, and decides where every test lives. It replaces the
design in
[#1272](https://github.com/elle-lisp/elle/issues/1272).

## Language tests and implementation tests

One corpus used to hold two kinds of test. A file that pinned a calling
convention ran beside a file that pinned what `+` returns, and both passed. When
an optimization removed the call, the first file still passed and tested
nothing. Each proposed repair added a second language: a parameter that changes
nothing, a form that keeps a call a call, a declaration, a flag. A green result
under a second language is evidence about a runtime that no user runs.

So each test is a language test or an implementation test.

**A language test** asserts what the specification promises: values, errors,
signals, fiber states, and whether a program compiles. The claim holds for
every correct implementation, so no optimization can make the test vacuous. The
language suite lives in [tests/lang](../tests/lang/overview.md). It runs the
build as shipped, with no flag. The runtime chooses its tier, and a language
test neither chooses a tier nor observes one.

**An implementation test** checks one implementation: its constants, its
crashes and its mechanisms. Heap growth, region counts, page claims,
use-after-free, JIT promotion and the shape of a call all belong here. A
self-hosted Elle, or an Elle over LLVM, would pass the same language suite with
a different footprint and keep an implementation suite of its own. The
implementation suite is [tests/impl](../tests/impl/overview.md) and the Rust
suite under [tests](../tests/AGENTS.md).

An implementation test enters at the layer it tests. A Rust test builds its
call as LIR or bytecode, beneath every optimization. An Elle file runs on
[the rig](../rig/overview.md), which hosts the same compiler as `elle` and can
configure it in ways `elle` cannot: the graft off, a diagnostic mode on. The
file names that configuration in a sidecar beside it. Nothing in the language
keeps a shape alive through the optimizer, and no language test needs it to.

## A build is an implementation

A user runs no test matrix. Each build carries one optimizing tier, and a
program cannot choose another. The JIT is the tier of the default build; an
`mlir` build carries MLIR instead, and a `wasm` build carries WebAssembly
([config](config.md) owns the rules).

CI builds several implementations and runs the language suite on each. They
are the default build, a build with no JIT, a build on the thread-pool I/O
backend, an MLIR build, a build with no features, and the default build on
AArch64 and macOS. Every build must give the same verdict on every language
test. A disagreement is a defect in the build that disagrees
([ci](analysis/ci.md) lists the jobs).

## Categories of surface

| Category | Documented | Portable | Example |
|---|---|---|---|
| Language | in the specification | yes | `fiber/new`, `%add`, `(silent!)` |
| Implementation extension | by the implementation | no | `jit?`, `fn/bytecode-size`, `compile/run-on`, `arena/count` |
| Implementation test surface | no | no | a rig sidecar that turns the graft off |

An implementation extension is part of the user build, and its documentation
says that it belongs to this implementation. A language test does not call
one. The specification may define a symbol and leave its value open: it can say
that `arena/count` exists and returns a non-negative integer. No language test
then asserts the value, or any relation between two readings.

The implementation test surface is what the rig adds: configuration that no
program and no user can reach. It never reaches user documentation, because
nothing in a user build accepts it.

## What the specification holds

| Layer | In the specification as | Lowering into it |
|---|---|---|
| Source | Syntax, versioned by epochs; library surface, versioned by `elle/version` and `.surface` | — |
| Core | The expanded forms, with the static semantics that decide acceptance and the dynamic semantics that decide behavior | Expansion, by the macro rules |
| Code | A validated IR with region semantics and binary compatibility rules | Each implementation's own |

**A program observes the core through source only.** Acceptance depends on
inference: an unproven `%`-intrinsic and a loud `(silent!)` body are compile
errors. So the specification defines the inference over the core, and no
language test reads an implementation's HIR.

**The code layer enters the specification when these conditions hold.** Each
instruction means something in the specification's own terms, with region
operations defined against its region model. A validator the specification
defines decides whether code is valid, so a proof such as `OperandProof::Int`
becomes a checkable typing fact. Versioning states which changes to compiled
code keep loading. Until then the code format belongs to the implementation.
Conformance tests for the code layer are written in the IR, and they test its
consumers: loaders, VMs, the JIT and the region-snapshot hydrator.

**A features list names the optional parts,** such as proper tail calls or
unbounded non-tail recursion. An epoch versions the required core. A feature
names an optional part that an implementation declares.

**The specification carries commitments that the language suite cannot
test.** The fiber-sympathetic memory model is one. Stated in the
specification, it rules out language features that need a tracing collector,
and it would have marked a reference-counting implementation non-conforming
from its first commit. A program the model refuses is a language test, and a
test of when memory is released lives in the implementation suite.

## The parts that are written

| Part | Document |
|---|---|
| The principles every memory rule follows | [principles](spec/principles.md) |
| The memory model | [memory](spec/memory.md) |
| The ownership rules | [ownership](spec/ownership.md) |
| Signatures and calls | [signature](spec/signature.md) |
| How a program is accepted | [judgment](spec/judgment.md) |
| The code layer, as a design | [the region IR](spec/ir.md) |
| The IR as Elle data | [form](spec/form.md) |
| The points of the IR | [points](spec/points.md) |
| The facts of the IR | [facts](spec/facts.md) |
| Moves in the IR | [moves](spec/moves.md) |
| The callees of the IR | [callees](spec/callees.md) |
| What the verifier refuses | [refused](spec/refused.md) |
| The verifier's checks, in Datalog | [verifier](spec/verifier.md) |
| Units the verifier accepts | [accepted](spec/accepted.md) |
| Faults the verifier refuses | [faults](spec/faults.md) |
| Units the ownership rules refuse | [refusals](spec/refusals.md) |
| Values the fiber comes to hold, in the verifier | [taken](spec/taken.md) |
| The rules in Datalog | [datalog](spec/datalog.md) |
| Liveness in Datalog | [liveness](spec/liveness.md) |
| Waits that follow a value | [follow](spec/follow.md) |
| Release in Datalog | [release](spec/release.md) |
| Split per state, in Datalog | [split](spec/split.md) |
| Steps run once per state | [copies](spec/copies.md) |
| An unused parameter, in Datalog | [unused](spec/unused.md) |
| Made again while live, in Datalog | [again](spec/again.md) |
| Reads out of a kept container | [kept](spec/kept.md) |
| Removal in Datalog | [removal](spec/removal.md) |
| Back reference, in Datalog | [back](spec/back.md) |
| Removed reference, in Datalog | [reference](spec/reference.md) |
| A removal inside a call, in Datalog | [removing](spec/removing.md) |
| Calls to a function that removes | [removers](spec/removers.md) |
| Made anew, in Datalog | [anew](spec/anew.md) |
| Borrowing containers, in Datalog | [borrowing](spec/borrowing.md) |
| Borrowing in view, in Datalog | [view](spec/view.md) |
| A borrowing container handed on | [carried](spec/carried.md) |
| Captures in Datalog | [capture](spec/capture.md) |
| A closure handed over, in Datalog | [closure](spec/closure.md) |
| Recur, Break and Eval in Datalog | [recur](spec/recur.md) |
| Hand-over at last use, in Datalog | [handover](spec/handover.md) |
| Calls in Datalog | [call](spec/call.md) |
| Stored parameters, in Datalog | [stored](spec/stored.md) |
| The callee of a stored parameter, in Datalog | [place](spec/place.md) |
| Free-name stores, in Datalog | [free](spec/free.md) |
| Free-name borrows, in Datalog | [through](spec/through.md) |
| Return in Datalog | [return](spec/return.md) |
| Nothing stranded, in Datalog | [stranded](spec/stranded.md) |
| A result in two states, in Datalog | [states](spec/states.md) |
| Returned itself, in Datalog | [itself](spec/itself.md) |
| Recursion, in Datalog | [recursion](spec/recursion.md) |
| Group borrows, in Datalog | [group](spec/group.md) |
| Group stores, in Datalog | [steps](spec/steps.md) |
| Mutual groups, in Datalog | [mutual](spec/mutual.md) |
| Results that borrow, in Datalog | [borrows](spec/borrows.md) |
| Borrowing across a call, in Datalog | [owning](spec/owning.md) |
| Sink in Datalog | [sink](spec/sink.md) |
| Aliased arguments, in Datalog | [aliased](spec/aliased.md) |
| Owner not passed, in Datalog | [owner](spec/owner.md) |
| A call to a parameter, in Datalog | [indirect](spec/indirect.md) |
| A linked call, in Datalog | [linked](spec/linked.md) |
| Crossing a fiber, in Datalog | [crossing](spec/crossing.md) |
| A fiber's payload, in Datalog | [payload](spec/payload.md) |
| Resume replaces, in Datalog | [replace](spec/replace.md) |

## How a written part runs

Each document under [spec](spec/AGENTS.md) holds one `lisp` fence, a module
whose value is a struct of its rule functions and its `:fences`, and it imports
each document whose functions it calls. A document that states no rule as code
holds no fence, and no test checks it. The prose states the rules,
and the module runs them on [proof](stdlib/proof.md). A fence is a struct:

| Key | Holds |
|---|---|
| `:name` | the fence's name, a symbol |
| `:doc` | the claim the fence checks, in one sentence |
| `:source` | the program the facts describe, as a string, which defines a function that bears the fence's name; nil for a fence built from another fence |
| `:facts` | the facts the fence judges, written by hand |
| `:check` | a function of no arguments that asserts the fence's claims |

A fence that builds on another document's fence reads it by name from that
document's `:fences`. A fence that judges no facts, as an example that runs a
program does, holds empty `:facts` and a nil `:source`. A fence's `:source`
compiles as written. The spec tests of the language suite import every document
that holds a fence, run each `:check` and compile each `:source`, so every build
runs the fences. `make doctest` runs each document too, which only builds its
module.

The documents are divided over several test files, so that each file fits the
runner's default budget. [fences.lisp](../tests/lang/spec/fences.lisp) names the
documents of each group, and the group `NAME` has the file `spec-NAME.lisp`.
[spec.lisp](../tests/lang/spec.lisp) checks every document that no group names,
so a new document is checked with no edit to a test.

Each document imports the module below. `fence` builds a fence whose `:check`
asserts that its check function answers true for the facts, with the `:doc` as
the message. `fence-of` reads a fence out of a document's `:fences`,
`fence-from` builds a fence from it, and `example` builds a fence that judges no
facts. `deferred` answers a function that calls a thunk at its own first call,
under the loader in force where `deferred` ran, and keeps the value. A document
whose checks alone call another imports it inside `deferred`, so an import that
runs no check never loads it. `calling` writes a source that calls functions another fence defines:
the source of each such fence, then the caller's own text, so it compiles as
written:

```lisp
(fn []
  (defn fence [name &named doc source facts check]
    "The fence NAME: the claim DOC, the program SOURCE or nil, the FACTS, and CHECK, a
     function of the facts that answers whether the claim holds."
    {:name name :doc doc :source source :facts facts
     :check (fn [] (assert (check facts) doc))})

  (defn fence-of [module name]
    "The fence NAME among the :fences of MODULE, the struct a document answers."
    (def found (filter (fn [f] (= (get f :name) name)) (get module :fences)))
    (assert (= 1 (length found)) (string "one fence is named " name))
    (first found))

  (defn fence-from [module name &named doc check]
    "A fence of the same NAME, the claim DOC and CHECK, on the facts of that fence in MODULE."
    (fence name :doc doc :facts ((fence-of module name) :facts) :check check))

  (defn example [name &named doc check]
    "The fence NAME, the claim DOC, that judges no facts: CHECK takes no arguments."
    (fence name :doc doc :facts {} :check (fn [_] (check))))

  (defn deferred [thunk]
    "A function that answers THUNK's value, calling THUNK at its own first call alone, under
     the loader in force where deferred ran."
    (def loader (*loader*))
    (def @called false)
    (def @value nil)
    (fn []
      (unless called
        (assign value (parameterize ((*loader* loader)) (thunk)))
        (assign called true))
      value))

  (defn calling [callees text]
    "TEXT after the :source of each fence of CALLEES, which define the functions it calls."
    (string/join (concat (map (fn [f] (get f :source)) callees) [text]) "\n"))

  {:fence fence :fence-of fence-of :fence-from fence-from :example example
   :deferred deferred :calling calling})
```


## Images

An image is a region snapshot. Regions are in the specification, so a
specified snapshot layout belongs to it too. The fingerprint that locks an
image to one binary solves one implementation's portability problem, and it is
the current configuration rather than a rule ([image](impl/image.md)). A
snapshot becomes portable once the code layer is in the specification. HIR
fragments in a snapshot are optional data: an implementation that ignores them
grafts no function from another unit, and each call to one stays a call.

## What is not written yet

The features list is not written. Of the static semantics of the core, the
ownership rules are written in words. Their Datalog form is begun in
[datalog](spec/datalog.md) and the documents it names, and every other
inference is not written. The code layer has a design and waits on its
conditions. The language documents and the language suite move to a
repository of their own once an implementation other than this one needs
them.

## Alternatives this rejects

- **A form or a declaration that keeps a call a call.** The fiber is the unit a
  program controls, not the closure. A language form that fixes a frame, a fuel
  charge or a backtrace entry at a call gives programs control over the
  closure.
- **An unused `&opt _` parameter, or `(def g f)`.** Each relies on a current
  limit of an optimization, not on a rule of the language. The day the
  optimization lifts that limit, the test is vacuous again.
- **A command-line flag or a harness profile for language tests.** Each is a
  second runtime, so the language suite runs every build with no flag.
- **Language tests against this implementation's HIR.** They make this
  implementation's HIR the specification.
