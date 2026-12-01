# Macro expansion — a closed allocation scope

<!-- audited: 2026-12-01 -->

What a macro expansion frees once it has copied the transformer's result, and the reference the expander gives back.

A macro transformer runs at compile time and builds its expansion as a tree of
runtime `Value`s. The quasiquote template lowers to `list` and `array`
constructor calls that spread each unquote-splice (`quasiquote_to_code`), and
the transformer body runs them to build the output. The expander then
**deep-copies that result into owned `Syntax`** (`Syntax::from_value`). Its
contract forbids any surviving arena pointer, and the `contains_syntax_literal`
debug assert checks that. After the copy, the scratch the transformer built is
dead: the returned tree, its interior nodes, and the scratch a call discards
internally, such as the argument array a spread builds.

The transformer body is ordinary compiled code, so the region solver gives it
the ordinary tail-return treatment. The result region's decref is
**suppressed**, because it is in the return frontier: a function's caller
releases its result through the return convention (Rule 5, `ReturnValue`, in
[rules.md](rules.md)). Tail-flowing native call results take the same
suppression. For an ordinary call that is correct: the caller's
`DecrefValueRegion` consumes the one returned reference, and the cascade
reclaims the rest.

## The expander gives back the result's reference

The expander is the transformer's caller, so after the copy it gives back the
one reference the call handed over with the result, as a compiled caller's
`DecrefValueRegion` does. The result need not live in a region the expansion
minted. A constant the hoist moved into the transformer's unit lives in a
region the transformer's compile minted ([hoist.md](../hoist.md)), and the
transformer returns it from its captures. Left unreleased, that region outlives
every expansion, one per compile of the macro.

## The scope reclaims the scratch

The macro caller is Rust code that keeps only a deep copy. Releasing only the
result-root region would leave every other suppressed or escaped scratch region
holding one unbalanced owner reference. At stdlib scale, thousands of
expansions with several scratch `Pair`s each, that residue would dominate
teardown.

So macro expansion is a **closed allocation scope**. The expander opens it with
`begin_macro_scope`, which starts a per-call log of `(id, generation)` mints on
the heap. The generation stamp makes a recycled id name the right incarnation.
After the copy, `reclaim_macro_scope` balances each surviving region's
**unexplained** references: its RC less the stored references its incoming edge
table records, from any live region ([ownership.md](ownership.md)), and less
the references Rust holds. Those are the owner references the transformer never
released, and balancing them lets the ordinary cascade (Rule 7) reclaim the
scratch DAG.

The balance is RC-driven, not a blanket free. A region whose count its recorded
edges explain is left untouched. The close reads only the survivors' own
tables, which keeps it proportional to the scratch. An edge from a region
outside the scope explains a reference as an edge between two survivors does,
so scratch a transformer stores into a persistent structure stays live.

A holder in Rust records no edge. A handle that holds a region in Rust records
its reference as a Rust hold, which the close counts as explained: a macro's
handle does ([values.md](../../macros/values.md)). Three other owners live in
Rust: the process-root registry, the pinned root region, and the code-hold
registry. A transformer can reach each of them mid-scope, so the close
excludes their regions, and each answers to its own owner
([macroscope.rs](../../../src/value/arena/macroscope.rs)).

The teardown sweep forbids a force-free, because it must reclaim the whole heap
by RC so that leaks stay visible ([rules.md](rules.md)). A closed scope is the
inverse case: it balances its own unreleased references and nothing else.

## A scope nests

A transformer that runs `eval` compiles the datum, and the compile expands
each macro the datum calls. That expansion opens a scope while the
transformer's own scope is still open. Each open pushes a log, and a mint
records into the innermost one. The close reclaims the innermost log, as
above. A region the inner close leaves live joins the enclosing log, so the
enclosing close balances it again with the rest of its scratch.

The `eval` also compiles the transformer of each macro it expands, so that
closure's region is minted inside the enclosing scope. Its one owner is the
macro's transformer slot, an edge from the macro's region, which can lie
outside the scope. The closure region's incoming table records that edge, so
the close balances `rc − incoming − held` to zero and leaves the region live.
A macro the `eval` defines is minted inside the scope too, and its handles
record their references as held.
