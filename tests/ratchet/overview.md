# The tool producers

<!-- audited: 2026-11-29 -->

Producers that read the counts a tool takes over the tree, and report each
count as a reading.

Each file here is a producer ([ratchet](../../docs/ratchet.md)). A ledger
under [tests/ledger](../ledger) names it, and it runs in-process under
`elle-rig test`. What it checks is a tool's report, so neither suite directory
holds it.

The index, citation and size producers read the tree alone, so `make
tree-producers` runs them on the release rig, and `make qa` runs that target
([ci](../../docs/analysis/ci.md)). The valgrind producer runs in each build's
producer pass beside the implementation suite.

## The generated index

[agents.lisp](agents.lisp) reads the two counts of
[the generated index](../../tools/agents/overview.md), which owns them: the
hand-written indexes, and the rows in them that name a file. It imports the
generator's own module, so it starts no process.

## Section citations

[citations.lisp](citations.lisp) counts the lines of source that cite a
section of a document: a path ending `.md`, a space, then `§`. A citation in
source names a file and nothing inside it ([the policy](../../DOCUMENTATION.md)),
and the tree held these lines before the rule. A source is every file git
tracks whose name does not end `.md`. The count is a pin, so a new citation
fails as a regression. A citation removed reads as stale until `elle-rig test
--repin tests/ratchet/citations.lisp` moves the row. The producer gates itself
out on every build but the reference build, as the size producer does.

## valgrind

[valgrind.lisp](valgrind.lisp) runs four programs on the rig under memcheck,
and runs each one on both paths a boot takes to the standard library:

| Subject | The program |
|---------|-------------|
| `boot and exit` | `(+ 1 2)`: the boot, the standard library and the teardown |
| `a fiber yields and resumes` | one fiber, resumed to its yield and then to its end |
| `a file read through the I/O backend` | a `slurp` of `Cargo.toml` |
| `a function the JIT compiles` | a recursive function called 100 times, under `--trace=syncjit`, which the program asserts is compiled. It is recursive so the graft keeps its call: a function the graft unrolls is never called, and never compiled |

| Path | The flag | What the boot does |
|------|----------|--------------------|
| `stdlib compiled` | `--cache= --boot-image=off` | compiles the standard library, because no image is read |
| `stdlib hydrated` | `--boot-image=DIR`, a fresh directory | hydrates the boot image that one unmeasured run stored in `DIR` |

A reading's subject joins the program and the path with a comma, for example
`boot and exit, stdlib hydrated`. A hydrated run traces its boot, and the
producer refuses one that prints no `image-hydrate` mark, which would read the
compiled path's sites under the hydrated path's subjects. It reads two numbers
from each run's report:

| Axis | Unit | What memcheck counted |
|------|------|-----------------------|
| `definitely-lost` | bytes | memory the program still held no pointer to at exit |
| `error-contexts` | contexts | the distinct sites of an error, a definite leak included |

The two paths run different code, so each reads error sites the other does
not. A run with no flag hydrates the rig's blob, or the shared warm cache
where the rig carries none, and that directory holds the image of one binary
at a time ([boot.md](../../docs/impl/image/boot.md)). Its path, and so its
reading, would turn on which binary ran last. The producer therefore names the
path of every run, and its readings do not depend on what ran before it.

The producer reads contexts, never the count of errors. One site can report
any number of times, and that number follows the work the run did: a boot
that compiles the standard library repeats its sites more often than one that
hydrates it. A new error site raises the count of contexts, and a known site
repeated leaves it alone. `--trace=syncjit` compiles on the VM thread, so the
JIT program's report does not depend on when a background compile lands.

The producer gates itself out when the rig is not a release build, and then
when `valgrind` is not on the path. A ledger row's build names no profile, so a
debug rig would read its own counts against the release rows. The profile is
checked first, so a debug rig gives the same reason on every box, whether or
not `valgrind` is installed. The eight measured
runs start together, because the producer runs once per JIT policy, and
memcheck runs a program at a fraction of its native speed.

## The size ledger

[size.lisp](size.lisp) reads every source and every document over the cap
[the documentation policy](../../DOCUMENTATION.md) states for its kind. Its
subject is the file's path, its axis `tokens`, and its value the file's tokens
rounded up to the next multiple of 500. It reads no total. The excess, each
row's bound less its file's cap summed over the files that are not tables, is
a total, and `scripts/rise` holds it to the base
([the ratchet](../../docs/ratchet.md)).

A source is a line of `scripts/audit --sources`, and a document a line of
`scripts/audit --documents`, so the size ledger and the audit queue agree on
what is exempt ([the audit queue](../../docs/impl/audit.md)). A file's tokens
are `(elle/tokens text)` over its whole text ([the rig](../../rig/overview.md)).
A file at its cap or under it reads nothing.

The rows are in the `size-*.lisp` files under [tests/ledger](../ledger), split
so that each file stays under the cap. A row's subject is a path rather than a
literal in the producer, so [ledgers.rs](../integration/ledgers.rs) holds each
one to a file the tree tracks.

The `tables` list in [count.lisp](size/count.lisp) admits a table, each entry a
path and the rows it holds, and a table's row adds nothing to the excess. The
list is empty.

The producer gates itself out on every build but the reference build,
`jit-uring-linux-x86_64`. A text reads the same on every build, and the rows
belong to that one.
