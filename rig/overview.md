# The rig

<!-- audited: 2026-12-02 -->

`elle-rig` hosts the same compiler and runtime as `elle`, and configures them
in ways a user build cannot.

The implementation suite runs on the rig ([spec](../docs/spec.md)). A user
build has one runtime per build: no flag chooses a tier, and no flag turns the
JIT off. An implementation test sometimes needs exactly that: the interpreter
alone, every function compiled on its first call, every call kept a call, or
the use-after-free oracle armed. The rig is where those settings live, and it
runs Cranelift's verifier on every function the JIT compiles
([verifier](../docs/impl/verifier.md)). The rig is a second executable over the
`elle` library, so a program that runs under `elle` runs under the rig
unchanged. Nothing in a user build accepts a rig setting, so none reaches user
documentation.

## Running a file

```sh
elle-rig tests/impl/region-tail-move-toplevel-uaf.lisp
elle-rig --profile tests/impl/profiles/jit-eager.toml tests/lang/closures.lisp
elle-rig --print-config tests/impl/region-tail-move-toplevel-uaf.lisp
```

The rig takes every flag `elle` takes, then the rig's own two:

- `--profile PATH` applies one configuration to the file, over its sidecar.
- `--print-config` prints the configuration the file would run under, and exits
  without running it.

The first argument that is not a flag names the program, and every argument
after it belongs to the program, exactly as under `elle`. The rig runs a file,
the `-e` expressions or stdin, and has no REPL: given none of them, it refuses
and runs nothing.

The printed configuration is itself a sidecar the same build accepts, so a
failing file's configuration reproduces its run. It has one line per setting:

```toml
jit = 10
graft = true
trace = ["guardfree", "scrub"]
```

`jit` prints a threshold, `"eager"` or `"off"`. `graft` prints `true` or
`false`. `trace` prints the keywords sorted, each once. `mlir` prints only in a
build that carries the MLIR tier, and `wasm` only in a build that carries the
WebAssembly backend. A file with no sidecar prints the build's defaults:
`jit = 10`, `graft = true` and `trace = []` in the default build.

The rig also answers `elle`'s subcommands — `elle-rig test`, `elle-rig semver`,
`elle-rig fmt` — through the same library code `elle` calls. A program that runs
`(elle/executable)` with a subcommand, as the semver tool's tests do, therefore
runs under the rig unchanged. A subcommand reads no sidecar and no profile, so
`elle-rig test` without `--isolate` refuses a file that has a sidecar, and
records the refusal as that file's failure ([test-runner](../docs/test-runner.md)).

## The build

The rig builds its own runtimes: the one a program runs on, and the one
`elle-rig test` runs the test runner on. It registers `(elle/build)` as a
primitive of each. A worker that either runtime spawns inherits the rig's
primitives ([threads](../docs/threads.md)), so a file the runner compiles in a
worker calls them too. The primitive answers the build's key as a string:

| Part | Values | Read from |
|------|--------|-----------|
| tier | `wasm`, `mlir`, `jit`, `interp` | the first of the rig's tier features in that order, else `interp` |
| I/O backend | `uring`, `pool` | `uring` on Linux with the rig's `uring` feature, else `pool` |
| operating system | `linux`, `macos`, … | `std::env::consts::OS` |
| architecture | `x86_64`, `aarch64`, … | `std::env::consts::ARCH` |

The parts are joined by `-`, so the default build on Linux x86_64 answers
`jit-uring-linux-x86_64`. Each rig feature turns on the `elle` feature of the
same name. Every recipe that builds a rig builds it with the features of the
`elle` beside it, so the rig's features are its build's. `elle` has no such
primitive. A run gets a build by running as `elle-rig test`, and the ratchet
judges a reading against the rows of that build alone
([ratchet](../docs/ratchet.md)).

```sh
elle-rig -e '(println (elle/build))'
```

## The token count

The rig registers `(elle/tokens text)` beside `(elle/build)`, on the same two
runtimes. It answers how many tokens `text` costs a reader in the `o200k_base`
encoding. The text is read as ordinary text, so the spelling of a special token
counts as the text it is. The size producer prices each source and each
document with it
([the tool producers](../tests/ratchet/overview.md)). `elle` has no such
primitive. A program that runs under `elle` gets the same count from
`tokens/count` in the `tokens` plugin ([plugins](../docs/plugins.md)).

```sh
elle-rig -e '(println (elle/tokens "hello world"))'
```

## The JIT counters

The rig registers `(jit/stats)` beside `(elle/build)`, on the same two
runtimes. It answers the compiles the calling VM has taken as
`{:compiles :rejected :wall-us :cpu-us}`: how many, how many of them produced
no code, and their wall and CPU time in microseconds
([jit](../docs/impl/jit.md)). A build without the JIT answers four zeros.

The call takes every result the VM's compile worker has finished, and waits
for none, so a compile still in flight counts in no answer. That makes it a
poll, and a user build carries no poll, so `elle` has no such primitive. The
test runner records the counts of each result under `elle-rig test` alone
([test-cost](../docs/test-cost.md)).

```sh
elle-rig -e '(println (jit/stats))'
```

## The MLIR counters

The rig registers `(mlir/stats)` beside `(jit/stats)`, on the same two
runtimes. It answers the compiles the calling VM's MLIR tier has run as
`{:compiles :rejected}`: how many, and how many of them produced no engine
([mlir](../docs/impl/mlir.md)). A build without the MLIR tier answers two
zeros. The tier compiles on the calling thread, so no compile is in flight
when the call reads the counts. A user build carries no tier counters, so
`elle` has no such primitive.

```sh
elle-rig -e '(println (mlir/stats))'
```

## The sidecar

A file configures the rig through a TOML file beside it with the same stem:
`region-tail-move-toplevel-uaf.lisp` reads `region-tail-move-toplevel-uaf.toml`.
A file with no sidecar runs under the defaults of the build, which is the
runtime `elle` ships.

```toml
# Arm the use-after-free oracle, and keep every function in the interpreter.
jit = "off"
trace = ["guardfree"]
```

| Key | Value | Effect |
|---|---|---|
| `jit` | `"off"`, `"eager"`, or a positive integer | The interpreter alone; compile on the first call; or compile after that many calls |
| `mlir` | the same | The MLIR tier's policy, in a build that carries it |
| `wasm` | `"off"`, `"full"`, or a positive integer | The WebAssembly backend's policy, in a build that carries it, read as `--wasm=` reads it: off; the whole program as one module; or each closure from that call on |
| `graft` | `true` or `false` | `false` keeps every call a call in each unit the program compiles; the stdlib keeps the grafts its boot made ([grafting a call](../docs/impl/graft.md)) |
| `trace` | an array of trace keywords | The build's trace keywords (`TRACE_KEYWORDS`), `guardfree` and `scrub` among them |

The rig refuses a sidecar and runs nothing when the sidecar breaks a rule. A
key the rig does not know breaks one, and so does a value of the wrong type, a
threshold below one, or a trace keyword the build does not know
(`TRACE_KEYWORDS`). It refuses an `mlir` key in
a build with no MLIR tier, and a `wasm` key in a build with no WebAssembly
backend. It refuses a file that is not TOML the same way. The refusal names the
key, the value, or the sidecar's file. A misspelled key that the rig ignored
would run the file under the defaults and report a pass, which is the vacuous
result this suite exists to prevent.

## Profiles

A profile is a sidecar the rig applies to every file of a pass, read with the
same rules. The implementation suite uses three, under
[tests/impl/profiles](../tests/impl/profiles/):

- [jit-eager.toml](../tests/impl/profiles/jit-eager.toml) runs both suites with every
  function compiled on its first call.
- [scrub.toml](../tests/impl/profiles/scrub.toml) runs the language suite
  with each released page zeroed. The macOS job runs it.
- [wasm-full.toml](../tests/impl/profiles/wasm-full.toml) runs both suites on
  the rig of a `wasm` build, with each file compiled whole to one
  WebAssembly module ([wasm](../docs/impl/wasm.md)).

A profile's `jit`, `mlir`, `wasm` and `graft` replace the sidecar's, and its
`trace` keywords join the sidecar's.

## How the suite drives it

`elle-rig test --isolate FLAGS` runs each file as its own child, and the child
is `(elle/executable)`: this rig, run as `elle-rig FLAGS PATH`
([test-runner](../docs/test-runner.md)). So every verdict lands in the session
store, and the run has the rig's build. The `Makefile` target `smoke-impl`
runs the implementation suite that way, and `smoke-eager` and `smoke-scrub`
run under their profiles. `smoke-producers` and `smoke-charge` run their files
in-process under `elle-rig test`, and so does `tree-producers`, on the release
rig whatever `ELLE_RIG` names. The thread-pool and MLIR builds repeat
`smoke-impl` and `smoke-producers` on the rig of their own build, as
`smoke-pool-impl`, `smoke-pool-producers`, `smoke-mlir-impl` and
`smoke-mlir-producers`. `smoke-wasm-impl` runs it as
`elle-wasm test --host elle-rig-wasm`, under each file's sidecar, and
`smoke-wasm-full` runs both suites there under `wasm-full.toml`, less the files
`WASM_SKIP` names. A run with `--host` has no build.

## Building it

`make elle-rig` builds the rig beside `elle`, against the same features.
`cargo build --release -p elle-rig` does the same by hand. `make elle-wasm` and
`make elle-mlir` build a variant and its rig as binaries of their own
([bins](../bins/overview.md)). The rig reads the sidecar, names the build, and
builds the runtime; the library's `elle::program` drives that runtime, as it
drives the one `elle` builds.
