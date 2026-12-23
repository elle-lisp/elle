.PHONY: all elle release elle-rig boot-blob docs docgen smoke test qa crosscheck clean space help \
       smoke-lang smoke-impl smoke-eager smoke-producers smoke-charge smoke-scrub \
       tree-producers rise \
       smoke-source-boot smoke-nojit smoke-pool smoke-pool-impl smoke-pool-producers \
       smoke-mlir smoke-mlir-impl smoke-mlir-producers smoke-noffi \
       smoke-wasm smoke-wasm-impl smoke-wasm-full \
       elle-nojit elle-pool elle-mlir elle-noffi elle-wasm check-wasm \
       doctest doctest-list myplugin suite-plugins suite-plugins-verify \
       plugins plugins-all \
       plugins-verify smoke-plugins mcp embedding semver-check \
       fmt fmt-check audit agents agents-check land prose budget checkbench page-claims perf hotspot census witness \
       leek-cases \
       bytecode-golden bytecode-golden-check bytecode-parity

.DEFAULT_GOAL := all

# The processors the box will schedule on.
#
# `nproc` first because it is the only one of the three that honours a CPU
# affinity mask: a run pinned to a subset of the box gets the subset, not the
# box. It is GNU coreutils, so it is absent on a stock macOS runner — and the
# `brew install coreutils` the macOS job runs installs it as `gnproc`, not on
# PATH under this name. `getconf` is the portable answer both platforms give.
# The literal is reached only if a box has neither.
CORES := $(shell nproc 2>/dev/null || getconf _NPROCESSORS_ONLN 2>/dev/null || echo 4)

# `ELLE` names the binary every suite recipe runs, and `?=` takes it from the
# environment or the make command line. It stays a variable: one assignment
# points every recipe, and every `make` a recipe starts, at the build under
# test. A flag threaded through each recipe would be messier.
ifdef GITHUB_ACTIONS
  # One runner process per processor. GitHub gives the Linux runners four and
  # the macOS runner three, and re-sizes them without notice, so this is read
  # from the runner rather than written down — a constant fits the runner it was
  # chosen on and over-subscribes the others. See docs/analysis/ci.md;
  # tests/integration/capacity.rs is the standing check.
  JOBS          ?= $(CORES)
  # Not $(CORES): the wasm passes are bounded by memory, not by processors. Each
  # `--wasm=full` run compiles a whole module before it runs anything.
  WASM_JOBS     ?= 2
  ELLE          ?= ./target/release/elle
  CARGO_PROFILE := --release
else
  # Deliberately a constant, and deliberately not $(CORES): a development box
  # shares its cores with everything else its owner is running, and its owner
  # can pass JOBS= when that is wrong.
  JOBS          ?= 16
  WASM_JOBS     ?= 4
  ELLE          ?= ./target/debug/elle
  CARGO_PROFILE :=
endif

# The flag a recipe gives `elle` when it runs a file as a test: Cranelift
# verifies the code the JIT compiles. `elle test` and the rig verify without it
# (docs/impl/verifier.md).
VERIFY := --jit-verify=on

# Where cargo leaves what this Makefile builds, for the profile it builds.
CARGO_OUT = target/$(if $(findstring --release,$(CARGO_PROFILE)),release,debug)

# The rig sits beside the `elle` it is built with (rig/overview.md), so it
# follows `ELLE` unless named.
ELLE_RIG ?= $(dir $(ELLE))elle-rig

# The release rig whatever `ELLE` names: a debug rig takes minutes to price
# every source (tools/overview.md).
RELEASE_RIG := ./target/release/elle-rig

# The WASM and MLIR builds, each with its rig: binaries of their own beside
# `elle`, which stays the default build (bins/overview.md).
ELLE_WASM     ?= $(CARGO_OUT)/elle-wasm
ELLE_RIG_WASM ?= $(CARGO_OUT)/elle-rig-wasm
ELLE_MLIR     ?= $(CARGO_OUT)/elle-mlir
ELLE_RIG_MLIR ?= $(CARGO_OUT)/elle-rig-mlir

# `find` is told to be quiet about a missing root, so a root that moves drops
# silently out of the format gate rather than failing it. The pin that every
# Elle source in the tree stays reachable from this list is
# tests/integration/paths.rs.
LISP_FILES := $(shell find src/ lib/ tests/ demos/ tools/ docs/ -name '*.lisp' 2>/dev/null)

all: elle docs  ## Build everything

# ── Build ───────────────────────────────────────────────────────────

# A release build carries its own boot image, the embedded blob
# (docs/impl/image/blob.md). Stage 1 builds a release `elle` in a target
# directory of its own, and its dump writes the blob. Stage 2 builds in the
# shared directory with ELLE_BOOT_BLOB naming the blob, and build.rs compiles
# it in. Cargo keeps one build of a library per profile and feature set, and a
# change to the variable rebuilds it, so the two stages share no directory.
#
# Every release cargo call that links the default-feature library passes
# $(EMBED); one that left it out would rebuild that library without the blob.
# The variant builds pass nothing, since a blob is what one build dumped. A
# debug build embeds nothing, and every name below expands empty for it.
STAGE1_DIR := target/stage1
BOOT_BLOB  := $(STAGE1_DIR)/boot.image
ifneq ($(findstring --release,$(CARGO_PROFILE)),)
  BLOB_STAGE := boot-blob
  EMBED      := ELLE_BOOT_BLOB=$(abspath $(BOOT_BLOB))
  CHECK_BLOB  = $(CHECK_BLOB_RECIPE)
else
  BLOB_STAGE :=
  EMBED      :=
  CHECK_BLOB  =
endif

# Stage 1. The dump replaces the blob only when its bytes differ: cargo
# rebuilds the library when the blob is newer than the last build, so a fresh
# copy of the same bytes would rebuild it at every `make elle`.
boot-blob:  ## Stage 1 of a release build: write the boot image stage 2 embeds
	cargo build $(CARGO_PROFILE) -p elle --target-dir $(STAGE1_DIR)
	@tmp=$$(mktemp "$(BOOT_BLOB).XXXXXX") || exit 1; \
	if ! $(STAGE1_DIR)/release/elle image dump-boot "$$tmp" >/dev/null; then rm -f "$$tmp"; exit 1; fi; \
	if cmp -s "$$tmp" "$(BOOT_BLOB)"; then rm -f "$$tmp"; else mv "$$tmp" "$(BOOT_BLOB)"; fi

# Stage 2's checks. Its own dump must write the blob it carries again, byte for
# byte: the dump is deterministic, and embedding changes none of the
# fingerprint's inputs, so a difference means the two stages compiled the
# library differently. A failure keeps the dump beside the blob to `cmp`. Then
# a start with no warm cache must map the blob from its own executable, and its
# worker must hydrate the same descriptor: a `blob-map` mark and two
# `image-hydrate` marks. A blob no start finds in its own file is copied at
# every start, and every suite still passes on the copy.
define CHECK_BLOB_RECIPE
	@tmp=$$(mktemp "$(BOOT_BLOB).check.XXXXXX") || exit 1; \
	if ! $(CARGO_OUT)/elle image dump-boot "$$tmp" >/dev/null; then rm -f "$$tmp"; exit 1; fi; \
	if ! cmp "$$tmp" "$(BOOT_BLOB)"; then \
		echo "FAILED: stage 2 dumps another image than the blob it carries; both are kept: $$tmp $(BOOT_BLOB)"; \
		exit 1; \
	fi; \
	rm -f "$$tmp"
	@out=$$($(CARGO_OUT)/elle --cache= --trace=boot -e '(sys/join (sys/spawn (fn [] 1)))' 2>&1 >/dev/null); \
	hydrations=$$(printf '%s\n' "$$out" | grep -c 'image-hydrate'); \
	if ! printf '%s\n' "$$out" | grep -q 'blob-map' || [ "$$hydrations" -ne 2 ]; then \
		printf '%s\n' "$$out"; \
		echo "FAILED: the start did not map its blob, or its worker did not hydrate it"; \
		exit 1; \
	fi
endef

elle: $(BLOB_STAGE)  ## Build the Elle binary; a release build carries its boot image
	$(EMBED) cargo build $(CARGO_PROFILE) -p elle
	$(CHECK_BLOB)

# The production binary, whatever CARGO_PROFILE says: the release `make elle`,
# boot image and checks included.
release:  ## Build the release elle with its boot image (target/release/elle)
	@$(MAKE) --no-print-directory elle CARGO_PROFILE=--release

elle-rig: $(BLOB_STAGE)  ## Build the rig: the Elle runtime a test configures (rig/overview.md)
	$(EMBED) cargo build $(CARGO_PROFILE) -p elle-rig

MCP_PATCH := --config 'patch."https://github.com/elle-lisp/elle".elle-plugin.path="elle-plugin"'

plugins:  ## Build all portable plugins (from plugins submodule)
	$(MAKE) -C plugins portable

plugins-all:  ## Build every plugin in the submodule's workspace
	$(MAKE) -C plugins all

mcp: elle  ## Build elle + MCP plugins (oxigraph, syn)
	$(MAKE) -C plugins mcp

# The portable plugin set has ONE home: `PORTABLE` in plugins/Makefile. This
# reads that variable back out of the submodule's own make instead of repeating
# the list, so a plugin added there is demanded here with no second edit, and a
# plugin dropped there stops being demanded. The submodule carries no `print-%`
# rule, so one is supplied for the read.
#
# Recursively expanded (`=`, not `:=`): the read runs `make -C plugins`, and
# every invocation of this Makefile would pay for it under `:=` — including the
# ones on a tree where the submodule was never checked out.
#
# A package's cdylib is `lib<package with - as _>.so`, because no plugin crate
# overrides `[lib] name`. tests/integration/plugins.rs pins that mapping against
# the crates the submodule actually contains.
PORTABLE_PKGS = $(filter-out -p,$(shell $(MAKE) -s -C plugins --eval='print-portable:; @echo $$(PORTABLE)' print-portable))
PORTABLE_SO   = $(foreach p,$(PORTABLE_PKGS),target/release/lib$(subst -,_,$(p)).so)

# Every portable plugin produced its artifact.
#
# This is what makes the plugin corpus's self-gating harmless. Most
# plugins/tests/*.lisp files import their `.so` under `protect` and exit 0 when
# the import fails, so a plugin that did not build makes its own test report
# success. Asserting the build output separately means the tests never have to
# be the thing that detects a missing plugin. See docs/analysis/plugins.md.
#
# The empty list is a failure, not a vacuous pass: it is what a tree whose
# `plugins/` submodule was never checked out looks like.
#
# No prerequisite on `plugins`: the assertion is about what is on disk, and
# keeping it free of a build is what lets tests/integration/plugins.rs drive it
# both ways in a second.
plugins-verify:  ## Assert every portable plugin built its artifact
	@[ -n "$(PORTABLE_SO)" ] || { \
		echo "FAILED: no portable plugins named — run: git submodule update --init plugins"; \
		exit 1; }
	@missing=""; for so in $(PORTABLE_SO); do \
		[ -f "$$so" ] || missing="$$missing $$so"; \
	done; \
	[ -z "$$missing" ] || { \
		echo "FAILED: the plugins build produced no artifact for:$$missing"; \
		echo "  Each plugins/tests/*.lisp exits 0 when its import fails, so the"; \
		echo "  corpus would report success without them. Run: make plugins"; \
		exit 1; }
	@echo "=== plugins: $(words $(PORTABLE_SO)) portable artifacts present ==="

# ── Docs ────────────────────────────────────────────────────────────

docs: docs/pipeline.svg  ## Generate documentation assets

docs/pipeline.svg: docs/pipeline.dot
	dot -Tsvg $< -o $@

docgen: elle  ## Generate documentation site (Rust docs + Elle site)
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items
	$(ELLE) demos/docgen/generate.lisp

audit:  ## What to audit next against DOCUMENTATION.md
	@./scripts/audit

# The index generator runs on the release rig, which `tree-producers` builds
# for QA anyway (tools/agents/overview.md).
agents:  ## Write each directory's AGENTS.md from its documents' call-outs
	cargo build --release -p elle-rig
	@$(RELEASE_RIG) tools/agents/main.lisp

# The landing tool runs on the release elle (tools/land/overview.md).
land:  ## Rebuild a pull request on main, run QA, push and queue it: make land PR=N [WATCH=1] [STACK=1]
	cargo build --release -p elle --bin elle
	@./target/release/elle tools/land/main.lisp $(if $(WATCH),--watch) $(if $(STACK),--stack) $(PR)

agents-check:  ## Fail when a committed AGENTS.md is stale
	cargo build --release -p elle-rig
	@$(RELEASE_RIG) tools/agents/main.lisp --check

prose:  ## Hold every stamped file to the checkable parts of DOCUMENTATION.md
	cargo test --test prose

budget:  ## Print the curve the source cap is read off (docs/analysis/budget.md)
	cargo build --release -p elle-rig
	@$(RELEASE_RIG) tools/budget.lisp

checkbench: release  ## Time std/check's replay, random cases, enumeration and shrink on a release elle
	@for m in replay random enumerate shrink; do ./target/release/elle tools/checkbench.lisp $$m || exit 1; done

census: release  ## Glean each spec fence's program and count where its facts and the hand facts disagree (tools/glean/census.md)
	@./target/release/elle tools/glean/census.lisp

witness: release  ## Run each fence the witness table names, to confirm its release diff readings at run time (tools/glean/witness.md)
	@./target/release/elle tools/glean/witnesses.lisp

# FILE is a leek test file, and LIMIT the seconds its run may take
# (tools/cases/overview.md).
LIMIT ?= 60
leek-cases: release  ## Run a leek test file case by case: FILE=tests/lang/leek-NAME.lisp [LIMIT=60]
	$(if $(FILE),,$(error make leek-cases: name the test file, FILE=tests/lang/leek-NAME.lisp))
	@./target/release/elle tools/cases/main.lisp $(FILE) $(LIMIT)

# ARGS is what the profiled elle runs; DEPTH and TOP shape the ranking
# (tools/pageclaims/overview.md). Needs valgrind. The elle that runs the tool
# takes `--cache=`, so it reads and writes no cache directory.
DEPTH ?= 3
TOP   ?= 20
page-claims:  ## Rank the code paths that claim region pages: ARGS="FILE" [DEPTH=3] [TOP=20]
	cargo build --profile profiling -p elle
	./target/profiling/elle --cache= tools/pageclaims/run.lisp -- --depth $(DEPTH) --top $(TOP) \
		--elle ./target/profiling/elle $(ARGS)

# Frame pointers in the Rust code let perf walk whole stacks through the JIT's
# frames (docs/impl/jit-map.md). FILE is the program, ARGS its arguments. The
# perf build carries no blob, so one start before the record stores the
# warm-cache image the recorded start hydrates.
PERF_DATA = target/perf-$(basename $(notdir $(FILE))).data
perf:  ## Record a whole-stack perf profile: FILE=prog.lisp [ARGS="..."]
	$(if $(FILE),,$(error make perf: name the program, FILE=prog.lisp))
	cargo build --profile perf -p elle --config 'build.rustflags=["-Cforce-frame-pointers=yes"]'
	./target/perf/elle -e nil >/dev/null
	perf record --call-graph fp -o $(PERF_DATA) ./target/perf/elle --jit-verify=off $(FILE) $(ARGS)

hotspot: perf  ## Record FILE as make perf does, then open it in hotspot
	hotspot $(PERF_DATA)

# ── Format ─────────────────────────────────────────────────────────

fmt: elle  ## Format all Elle source in-place
	@echo "=== elle fmt ==="
	@printf '%s\n' $(LISP_FILES) | parallel -j $(JOBS) '$(ELLE) fmt {}'

fmt-check: elle  ## Check Elle formatting (exit 1 on diff)
	@echo "=== elle fmt --check --no-epoch ==="
	@# --no-epoch: the gate checks FORMATTING only. Epoch migration is
	@# `elle rewrite`'s job (forward-compat, run explicitly) — not a gate,
	@# so bumping CURRENT_EPOCH must not flag every older-epoch file here.
	@printf '%s\n' $(LISP_FILES) | parallel -j $(JOBS) '$(ELLE) fmt --check --no-epoch {}'

semver-check: elle  ## Verify every versioned library surface against its committed .surface
	$(ELLE) semver


# ── Test ────────────────────────────────────────────────────────────

# `make test` exists to predict the PR gate, so it runs what the gate runs. A
# target the workflow requires and `make test` skips is a failure a branch can
# only discover in CI.
#
# `smoke-plugins` is the one exception, and it is deliberate. It needs the
# `plugins/` submodule checked out, and the submodule is optional for building
# elle (INSTALL.md), so folding it in here would fail every tree that never
# initialized it. Run it by hand after `make plugins` when a change touches
# `elle_api!`; the `Plugin Tests` job runs it on every pull request.
#
# Two suites (docs/spec.md). The language suite, tests/lang, asserts what every
# correct Elle does, and every build runs it with no flag. The implementation
# suite, tests/impl, checks this implementation, and runs on the rig, which
# reads the mode each file's sidecar names (rig/overview.md). Each build is an
# implementation, and each runs the language suite: smoke-lang on the default
# build, smoke-nojit, smoke-pool, smoke-mlir and smoke-noffi on the others
# (docs/analysis/ci.md).

LANG_FILES := $(sort $(wildcard tests/lang/*.lisp))
IMPL_FILES := $(sort $(wildcard tests/impl/*.lisp))

# The producers, the files a ledger's `(producer "…")` header names, run
# in-process on the rig in a pass of their own, and the isolated passes run the
# rest (docs/test-runner.md). Read off the ledgers, so the ledger directory
# stays the one list. The runner's own producer, `elle test`, is no file.
PRODUCER_FILES      := $(sort $(shell sed -n 's/^(producer "\(.*\.lisp\)")$$/\1/p' tests/ledger/*.lisp))
ISOLATED_IMPL_FILES := $(filter-out $(PRODUCER_FILES),$(IMPL_FILES))

# The producers that read the tree and not the build. They read the same on
# every build, so `qa` judges them once, and no build's producer pass runs
# them again (docs/analysis/ci.md).
TREE_PRODUCERS  := tests/ratchet/agents.lisp tests/ratchet/citations.lisp tests/ratchet/size.lisp
BUILD_PRODUCERS := $(filter-out $(TREE_PRODUCERS),$(PRODUCER_FILES))

# The charge pass reads what each file's second run in-process costs the
# runner's heap (docs/test-gauges.md). It runs the language suite and the
# implementation files with no sidecar, since a sidecar names a mode an
# in-process run cannot give. It leaves out the producers, which have their
# own pass, and two files whose claim needs a process of its own: config.lisp
# asserts that a program cannot change the JIT policy the in-process runner
# sets, and compress-frees.lisp reads the resident set of its process.
CHARGE_SKIP       := tests/impl/config.lisp tests/impl/compress-frees.lisp
SIDECAR_FREE_IMPL := $(foreach f,$(IMPL_FILES),$(if $(wildcard $(f:.lisp=.toml)),,$(f)))
CHARGE_FILES      := $(filter-out $(PRODUCER_FILES) $(CHARGE_SKIP),$(LANG_FILES) $(SIDECAR_FREE_IMPL))

# The runner's own acceptance tests drive `elle test` themselves and read the
# store the pass records into, and the command line's tests start the binary
# themselves, so both ride the implementation suite's pass. Every file at the
# top of each directory is one; lib/ and fixtures/ hold none.
RUNNER_ACCEPTANCE := $(sort $(wildcard tests/runner/*.lisp))
CLI_TESTS         := $(sort $(wildcard tests/cli/*.lisp))

# The rig profiles (rig/overview.md). The eager profile runs both suites with
# every function compiled on its first call, and the scrub profile runs the
# language suite with each released page zeroed; the macOS job runs that one.
EAGER_PROFILE     := tests/impl/profiles/jit-eager.toml
SCRUB_PROFILE     := tests/impl/profiles/scrub.toml
WASM_FULL_PROFILE := tests/impl/profiles/wasm-full.toml

# The build with no features cannot compile a file that calls an `ffi/`
# primitive: some fail at run time with "requires `ffi` feature", and others
# name a primitive the build does not have, so the file never compiles and no
# gate inside it can run. The patterns are `grep -e` substrings of a path.
ELLE_SKIP_FFI := -e ffi.lisp -e prim-ffi.lisp -e compress.lisp -e sqlite.lisp \
                 -e zmq.lisp -e git.lisp -e http.lisp \
                 -e git-write.lisp -e semver-check.lisp \
                 -e ffi-bool.lisp -e ffi-string-field.lisp -e sdl3-pixfmt.lisp \
                 -e ffi-callback-fiber.lisp
NOFFI_FILES = $(shell printf '%s\n' $(LANG_FILES) | grep -v $(ELLE_SKIP_FFI))

# The no-features binary, beside the runner's build. That build cannot host the
# runner: the runner's store reaches SQLite and zstd through FFI. So the pass
# runs `elle test` on the default build and each child on this binary.
ELLE_NOFFI ?= $(CARGO_OUT)/elle-noffi

# The files a whole-module `--wasm=full` compile cannot host. `eval` needs
# dynamic compilation, which the WASM backend does not have. The tiered
# backend's file forces closures onto the tier with `compile/run-on :wasm`, which
# needs the bytecode VM underneath; the wasm rig's sidecar pass runs it.
WASM_SKIP := -e eval.lisp -e eval-env.lisp -e wasm-tier.lisp
WASM_FULL_FILES = $(shell printf '%s\n' $(LANG_FILES) $(IMPL_FILES) | grep -v $(WASM_SKIP))

# Some suite files spend most of the runner's default budget on work the case
# needs: the h2 families drive hundreds of requests or streams over one
# session, region-jit-io-suspend-uaf reads 20000 lines to drive one function
# hot, the two dashboards loop a shape under a heap gauge until each
# interval converges, and spec.lisp checks every fence of the memory model's
# Datalog documents on each tier. They fit the default on an idle box and have
# been killed at it on CI, where the runner is shared and slower. A killed file records
# `timeout` and nothing else, so it reads as a flaky runner rather than as a
# budget that was never wide enough.
#
# They get a wider budget, named here and nowhere else, so every other file
# still fails fast on a hang. The wider budget is a BACKSTOP, not the deadline:
# each h2 file carries its own `deadline` and reports which request stalled,
# and that report prints only if the runner's kill lands after it. So
# WIDE_TIMEOUT_MS stays above the largest in-file deadline, which is 120 s.
# Read both from a timed run rather than from a number written here.
#
# An h2 entry is a family prefix, not a file name: a deadline is a property of
# the family, so a new sibling arrives with the budget its neighbours have.
# One runner process takes a whole batch of files, so no shell sees a path in
# time to choose; the policy travels to the runner as flags instead.
# tests/runner/budget.lisp pins the list against the suites and the
# runner.
WIDE_TIMEOUT_MS ?= 150000
WIDE_FAMILIES   := h2-bidi- h2-load- h2-stream- h2-timeout- \
                   region-jit-io-suspend-uaf.lisp oracle.lisp plumb.lisp \
                   /spec.lisp
WIDE_FLAGS      := --wide-timeout $(WIDE_TIMEOUT_MS) \
                   $(patsubst %,--wide %,$(WIDE_FAMILIES))

# Files per `elle test` process, the same on every runner (docs/analysis/ci.md).
CORPUS_BATCH ?= 25

# The files are dealt to the batches in hash-of-name order, not alphabetically.
# Sibling files share a name prefix and a subject, and a subject's files cost
# about the same, so alphabetical order gathers the heaviest files into one or
# two batches and leaves the rest nearly empty. Ordering by a hash of the path
# spreads each subject across the run, which flattens the peak every batch has
# to fit. The hash is a plain djb2 over the path, so the order is the same on
# every box and every run: a batch that fits today fits tomorrow, and a batch
# that does not can be reproduced. Both stages run under LC_ALL=C so the byte
# table and the sort do not follow the caller's locale.
DEAL_CORPUS := LC_ALL=C awk 'BEGIN { for (i = 0; i < 256; i++) ord[sprintf("%c", i)] = i } { h = 5381; for (i = 1; i <= length($$0); i++) h = (h * 33 + ord[substr($$0, i, 1)]) % 1000003; printf "%07d\t%s\n", h, $$0 }' | LC_ALL=C sort | cut -f2-

# One suite pass: the files, dealt into batches, `$(JOBS)` runner processes side
# by side. A suite target calls this once, so a CI step that runs the target
# times one pass and its log holds one pass's batch summaries
# (docs/analysis/ci.md). A language pass runs its files inside the runner
# (docs/test-runner.md). A pass whose runner flags carry `--isolate FLAGS` runs
# each file as its own child — the runner itself, as `RUNNER FLAGS PATH`, or
# `PROGRAM FLAGS PATH` under `--host` — so it starts, runs as a whole program
# and exits, and a fault kills one child rather than the run. Every verdict
# lands in the session DB, the runner's default in the state directory
# (docs/testing.md). Concurrent runners share it: a connection waits on a busy
# database rather than raising.
#
# `xargs` runs every batch, and a batch that fails a file (exit 1–125) or dies
# on a signal drives a non-zero exit, so the gate fails loud. Every recipe
# reaches the runner through this and nowhere else:
# tests/integration/run_artifacts.rs reads the targets that call it to know
# which CI jobs record runs. The pass is one line, because
# tests/common/passes.rs reads its files and its flags off one line of
# `make --dry-run`.
#
# The runner is the build the target runs its suites on: `elle`, or a variant's
# own binary where its target sets `SUITE_ELLE`. A target-specific `ELLE` would
# lose to an `ELLE=` on the command line, which is what every CI job passes. A
# pass that names a rig as its third argument runs as that rig's `test`
# instead, so the run has the rig's build and its readings are judged
# (docs/ratchet.md). `SUITE_ELLE` reads the argument because it expands inside
# the `$(call)`.
#
# $(1) the files   $(2) the runner's flags, such as `--isolate 'FLAGS'`
# $(3) the rig the pass runs on, or nothing for the target's own build. No
# argument may contain a comma: `$(call)` splits on them.
SUITE_ELLE = $(or $(3),$(ELLE))

define RUN_SUITE
	@printf '%s\n' $(1) | $(DEAL_CORPUS) | xargs -P $(JOBS) -n $(CORPUS_BATCH) $(SUITE_ELLE) test $(2) $(WIDE_FLAGS) || { echo "FAILED: elle test — a batch failed or was killed; query the session DB (docs/testing.md)"; exit 1; }
endef

smoke-lang: elle  ## The language suite on this build
	@echo "=== the language suite ==="
	$(call RUN_SUITE,$(LANG_FILES),)

# The default build's rig runs five passes, each a target of its own: the
# implementation suite under each file's sidecar, both suites under the eager
# profile, the producers in-process, each file's charge, and on macOS the
# language suite under the scrub profile.
smoke-impl: elle elle-rig  ## The implementation suite, and the runner's and the command line's tests, on the rig
	@echo "=== the implementation suite, on the rig ==="
	$(call RUN_SUITE,$(ISOLATED_IMPL_FILES) $(RUNNER_ACCEPTANCE) $(CLI_TESTS),--isolate '',$(ELLE_RIG))

smoke-eager: elle elle-rig  ## Both suites on the rig, every function compiled on its first call
	@echo "=== both suites, every function compiled on its first call ==="
	$(call RUN_SUITE,$(LANG_FILES) $(ISOLATED_IMPL_FILES),--isolate '--profile $(EAGER_PROFILE)',$(ELLE_RIG))

smoke-producers: elle elle-rig  ## The build's producers, in-process on the rig
	@echo "=== the producers, in-process on the rig ==="
	$(call RUN_SUITE,$(BUILD_PRODUCERS),,$(ELLE_RIG))

tree-producers:  ## The index and size ledgers, in-process on the release rig
	cargo build --release -p elle-rig
	@echo "=== the tree's producers, in-process on the release rig ==="
	$(call RUN_SUITE,$(TREE_PRODUCERS),,$(RELEASE_RIG))

# A total is read against the commit a change lands on: BASE in CI, and the
# fork point from origin/main here (docs/ratchet.md).
rise:  ## Fail on a total the tree holds over its base: make rise BASE=<commit>
	cargo build --release -p elle-rig
	@$(RELEASE_RIG) scripts/rise $(or $(BASE),$$(git merge-base HEAD origin/main))

smoke-charge: elle elle-rig  ## Each file's charge on the runner's heap, in-process on the rig
	@echo "=== each file's charge on the runner's heap, in-process on the rig ==="
	$(call RUN_SUITE,$(CHARGE_FILES),--charge,$(ELLE_RIG))

smoke-scrub: elle elle-rig  ## The language suite on the rig, each released page scrubbed
	@echo "=== the language suite, each released page scrubbed ==="
	$(call RUN_SUITE,$(LANG_FILES),--isolate '--profile $(SCRUB_PROFILE)',$(ELLE_RIG))

# The language suite on a source boot, where every other pass hydrates an
# image. It is the boot `elle image dump-boot` writes the blob from
# (docs/impl/image/boot.md). The target runs `bytecode-parity` first: a corpus
# that answers alike under the two boots can still have compiled to other
# bytecode, and only the dumps show that. Parity also proves that the warm
# cache hydrates.
#
# The proof is a start, and the worker it spawns, whose `[trace:boot]` marks
# show a `prelude` compile and no `blob-map` or `image-hydrate`. A binary that
# ignored `--boot-image=off` would hydrate its blob, and the suite would pass
# on a boot that never happened. Same argument as `check-wasm`'s `[wasm]`
# marker.
smoke-source-boot: elle bytecode-parity  ## The language suite booted from source, after bytecode parity
	@echo "=== a start under --boot-image=off compiles its boot ==="
	@out=$$($(ELLE) --boot-image=off --trace=boot -e '(sys/join (sys/spawn (fn [] 1)))' 2>&1 >/dev/null); \
	if printf '%s\n' "$$out" | grep -q -e 'image-hydrate' -e 'blob-map' \
		|| ! printf '%s\n' "$$out" | grep -q '^\[trace:boot\] prelude '; then \
		printf '%s\n' "$$out"; \
		echo "FAILED: the start hydrated an image or compiled no prelude, so the suite would not boot from source"; \
		exit 1; \
	fi
	@echo "=== the language suite, booted from source ==="
	$(call RUN_SUITE,$(LANG_FILES),--boot-image=off)

# The bytecode golden (docs/config.md): every corpus file's and the standard
# library's `--dump=bytecode`, recorded under target/ by one binary and
# compared against by a later one. A change that must not move one emitted
# instruction records before it and checks after it.
BYTECODE_GOLDEN ?= target/bytecode-golden

bytecode-golden: elle  ## Record every corpus file's and stdlib's --dump=bytecode under target/bytecode-golden
	scripts/bytecode-golden record $(ELLE) $(BYTECODE_GOLDEN) $(JOBS)

bytecode-golden-check: elle  ## Compare this build's --dump=bytecode with the recorded golden
	scripts/bytecode-golden check $(ELLE) $(BYTECODE_GOLDEN) $(JOBS)

# The compile half of boot parity (docs/impl/image/boot.md): every corpus
# file's and stdlib's `--dump=bytecode` under a source boot and under an image
# boot, each run a process of its own, compared byte for byte. A failure keeps
# both sets of dumps here to diff.
BYTECODE_PARITY ?= target/bytecode-parity

bytecode-parity: elle  ## Compare every corpus file's --dump=bytecode under a source boot and an image boot
	scripts/bytecode-golden parity $(ELLE) $(BYTECODE_PARITY) $(JOBS)

# Each variant below is a build of its own, and runs the language suite as the
# default build does: every file, no flag. A build is its features
# (docs/config.md): the interpreter alone, the thread-pool I/O backend, the
# MLIR tier, or no features at all.

elle-nojit:  ## Build elle with no JIT tier (for smoke-nojit)
	@echo "=== build elle with no JIT tier ==="
	cargo build $(CARGO_PROFILE) -p elle --no-default-features --features ffi,uring -q

smoke-nojit: elle-nojit  ## The language suite on the interpreter alone
	@echo "=== the language suite, no JIT tier ==="
	$(call RUN_SUITE,$(LANG_FILES),)

# The thread-pool I/O backend, on a Linux box. The default build takes the ring
# on Linux and the pool on every other platform, so a Linux-only gate runs no
# suite against the pool. This is the runtime half of the argument `crosscheck`
# makes below for the macOS `cfg` arms: that one compiles the code a Linux build
# never compiles, this one runs the code a Linux build never runs. A pool-only
# defect hangs rather than fails, so on the macOS runner alone it reads as a
# flaky timeout rather than as the defect it is.
#
# The rig of the same build runs the implementation suite too: some of its files
# count the pool's worker threads, which exist on no other build.
elle-pool:  ## Build elle and its rig without io_uring (for smoke-pool)
	@echo "=== build elle and its rig without io_uring ==="
	cargo build $(CARGO_PROFILE) -p elle -p elle-rig --no-default-features --features jit,ffi -q

smoke-pool: elle-pool  ## The language suite on the thread-pool I/O backend (what every non-Linux build runs)
	@echo "=== the language suite, thread-pool I/O ==="
	$(call RUN_SUITE,$(LANG_FILES),)

smoke-pool-impl: elle-pool  ## The implementation suite on the thread-pool build's rig
	@echo "=== the implementation suite, on the thread-pool build's rig ==="
	$(call RUN_SUITE,$(ISOLATED_IMPL_FILES),--isolate '',$(ELLE_RIG))

smoke-pool-producers: elle-pool  ## The producers, in-process on the thread-pool build's rig
	@echo "=== the producers, in-process on the thread-pool build's rig ==="
	$(call RUN_SUITE,$(BUILD_PRODUCERS),,$(ELLE_RIG))

elle-mlir:  ## Build elle-mlir and elle-rig-mlir, the MLIR build (for smoke-mlir)
	@echo "=== build elle and its rig with MLIR ==="
	cargo build $(CARGO_PROFILE) --manifest-path bins/mlir/Cargo.toml --target-dir target -q

# The MLIR build's rig is the one rig that carries the MLIR tier, so the
# implementation suite's MLIR files run there.
smoke-mlir smoke-mlir-impl smoke-mlir-producers: SUITE_ELLE = $(or $(3),$(ELLE_MLIR))
smoke-mlir: elle-mlir  ## The language suite on the MLIR build
	@echo "=== the language suite, MLIR build ==="
	$(call RUN_SUITE,$(LANG_FILES),)

smoke-mlir-impl: elle-mlir  ## The implementation suite on the MLIR build's rig
	@echo "=== the implementation suite, on the MLIR build's rig ==="
	$(call RUN_SUITE,$(ISOLATED_IMPL_FILES),--isolate '',$(ELLE_RIG_MLIR))

smoke-mlir-producers: elle-mlir  ## The producers, in-process on the MLIR build's rig
	@echo "=== the producers, in-process on the MLIR build's rig ==="
	$(call RUN_SUITE,$(BUILD_PRODUCERS),,$(ELLE_RIG_MLIR))

# The no-features binary is copied beside the build, and the default build then
# rebuilt in its place, with its blob, so the runner is always a build that has
# FFI.
elle-noffi: $(BLOB_STAGE)  ## Build elle with no features beside the default build (for smoke-noffi)
	@echo "=== build elle with no features ==="
	cargo build $(CARGO_PROFILE) -p elle --no-default-features -q
	cp $(CARGO_OUT)/elle $(ELLE_NOFFI)
	$(EMBED) cargo build $(CARGO_PROFILE) -p elle -q

smoke-noffi: elle-noffi  ## The language suite on a build with no features, less the FFI files
	@echo "=== the language suite, no features ==="
	$(call RUN_SUITE,$(NOFFI_FILES),--host $(ELLE_NOFFI) --isolate '')

elle-wasm:  ## Build elle-wasm and elle-rig-wasm, the WASM build (for check-wasm/smoke-wasm)
	@echo "=== build elle and its rig with WASM ==="
	cargo build $(CARGO_PROFILE) --manifest-path bins/wasm/Cargo.toml --target-dir target -q

# The CI gate for the wasm backend while the tier carries no production
# workloads: the feature still compiles, and the full-module tier still boots —
# compiles a module to wasm, executes it, returns. The `[wasm]` marker is the
# proof the tier engaged: a binary that ran the VM instead would green a build
# gate that gated nothing. Suite coverage on this tier is smoke-wasm and the two
# targets named after it.
check-wasm: elle-wasm  ## Build the WASM backend and boot one module through it
	@echo "=== wasm boot check ==="
	@out=$$(timeout 300s $(ELLE_WASM) --wasm=full tests/lang/arithmetic.lisp 2>&1); code=$$?; \
	printf '%s\n' "$$out"; \
	[ $$code -eq 0 ] || { echo "FAILED: wasm boot (exit $$code)"; exit 1; }; \
	printf '%s\n' "$$out" | grep -q '\[wasm\]' \
		|| { echo "FAILED: wasm boot ran without engaging the wasm tier"; exit 1; }

# Both suites on the wasm build (docs/impl/wasm.md). `smoke-wasm` runs the
# language suite inside the runner of `elle-wasm`, as on every build.
# `smoke-wasm-impl` runs the implementation suite on the build's rig under each
# file's sidecar, where the tiered backend's files run. `smoke-wasm-full` runs
# both suites on the rig with each file compiled whole to one module.
smoke-wasm smoke-wasm-impl smoke-wasm-full: JOBS = $(WASM_JOBS)
smoke-wasm smoke-wasm-impl smoke-wasm-full: SUITE_ELLE = $(or $(3),$(ELLE_WASM))
smoke-wasm: elle-wasm  ## The language suite on the WASM build
	@echo "=== the language suite, WASM build ==="
	$(call RUN_SUITE,$(LANG_FILES),)

smoke-wasm-impl: elle-wasm  ## The implementation suite on the WASM build's rig
	@echo "=== the implementation suite, on the WASM build's rig ==="
	$(call RUN_SUITE,$(IMPL_FILES),--host $(ELLE_RIG_WASM) --isolate '')

smoke-wasm-full: elle-wasm  ## Both suites on the WASM build's rig, each file compiled whole to one module
	@echo "=== both suites, each file compiled whole to one module ==="
	$(call RUN_SUITE,$(WASM_FULL_FILES),--host $(ELLE_RIG_WASM) --isolate '--profile $(WASM_FULL_PROFILE)')

# A literate doc is one whole program: the scheduler docs (processes.md,
# threads.md) run a dozen process systems in sequence, which is minutes of
# debug-profile CPU. So a document gets a budget of its own, wider than a suite
# file's, and every other file still fails fast on a hang. Read the budget from
# a timed run.
DOCTEST_TIMEOUT ?= 180s

# The plugin two literate documents load. docs/cookbook/plugins.md is the
# authoring guide and demos/myplugin is the crate it walks through, so the
# document's own test imports it as `plugin/myplugin`; docs/testing.md gates its
# example on the same import. Nothing else in the tree builds it — the
# `plugins/` submodule is a separate workspace, checked out by one CI job that
# runs no doctest — so without this every form below either import is dead: the guide
# fails its import, the gating example gates itself out, and `doctest` reports
# both as passing. tests/integration/doctest.rs pins the agreement.
myplugin:  ## Build the plugin the literate documents load
	cargo build $(CARGO_PROFILE) -p elle-myplugin -q

# The plugins the language suite imports. A suite file gates itself when its
# import fails, so a build without them skips those files and stays green; every
# suite job therefore builds them before its first suite step
# (docs/analysis/plugins.md). They land in this build's own target directory,
# where `plugin/X` resolves, and the assertion after the build is what reports
# one that did not build. tests/integration/suite_plugins.rs pins the list
# against the suite's imports.
HOST_OS         ?= $(shell uname -s)
SUITE_PLUGINS   := hash random crypto regex tls
SUITE_PLUGIN_SO  =$(foreach p,$(SUITE_PLUGINS),$(CARGO_OUT)/libelle_$(p).$(if $(filter Darwin,$(HOST_OS)),dylib,so))

suite-plugins:  ## Build the plugins the language suite loads (needs the plugins submodule)
	@[ -f plugins/Cargo.toml ] || { \
		echo "FAILED: the plugins submodule is not checked out — run: git submodule update --init plugins"; \
		exit 1; }
	cargo build $(CARGO_PROFILE) --manifest-path plugins/Cargo.toml --target-dir target \
		$(foreach p,$(SUITE_PLUGINS),-p elle-$(p)) -q
	@$(MAKE) --no-print-directory suite-plugins-verify

suite-plugins-verify:  ## Assert every plugin the language suite loads built its artifact
	@[ -n "$(SUITE_PLUGIN_SO)" ] || { echo "FAILED: SUITE_PLUGINS names no plugin"; exit 1; }
	@missing=""; for so in $(SUITE_PLUGIN_SO); do \
		[ -f "$$so" ] || missing="$$missing $$so"; \
	done; \
	[ -z "$$missing" ] || { \
		echo "FAILED: the suite plugins build produced no artifact for:$$missing"; \
		exit 1; }
	@echo "=== suite plugins: $(SUITE_PLUGINS) present ==="


# The documents `doctest` runs: the three root guides, and every document under
# docs/ at any depth (docs/README.md). `find` walks the directory so a
# subdirectory added later is covered without an edit here, and `make` expands
# the list itself so tests/integration/doctest_scope.rs reads what runs.
DOCTEST_DOCS := README.md QUICKSTART.md INSTALL.md $(shell find docs -name '*.md' | sort)

doctest: myplugin  ## Test code examples in documentation (literate mode)
	@echo "=== doctest ==="
	@printf '%s\n' $(DOCTEST_DOCS) | \
		parallel -j $(JOBS) --tag \
			'timeout $(DOCTEST_TIMEOUT) $(ELLE) $(VERIFY) {}' \
		|| { echo "FAILED: doctest"; exit 1; }

doctest-list:  ## List the documents doctest runs
	@printf '%s\n' $(DOCTEST_DOCS)

# A plugin test drives a whole library through one long program — the oxigraph
# file loads an RDF store, the tree-sitter file parses a grammar — so it takes a
# budget of its own. Same shape as DOCTEST_TIMEOUT: a wider per-file budget, so
# every file still fails fast on a hang. Read the budget from a timed run, never
# from a number written here.
PLUGIN_TIMEOUT ?= 120s

# The plugin tests: one process per file, against the release binary and the
# artifacts `plugins-verify` just asserted. Each file names its plugin by a path
# relative to the repository root, and the run starts here, where `import`
# searches first.
#
# `plugins-verify` is a prerequisite rather than a step of the CI job, so that a
# `make smoke-plugins` on a tree where `make plugins` was never run fails loud
# instead of reporting a corpus that imported nothing.
smoke-plugins: elle plugins-verify  ## Run the plugin corpus (needs `make plugins` first)
	@echo "=== plugin tests ==="
	@printf '%s\n' plugins/tests/*.lisp | \
		parallel -j $(JOBS) --tag \
			'timeout $(PLUGIN_TIMEOUT) $(ELLE) $(VERIFY) {}' \
		|| { echo "FAILED: plugin tests"; exit 1; }

EMBED_TARGET_DIR = $(CURDIR)/$(CARGO_OUT)

embedding: elle  ## Build + run embedding demos (Rust + C hosts)
	$(EMBED) cargo build $(CARGO_PROFILE) -p elle-embed
	$(EMBED) cargo run $(CARGO_PROFILE) -p elle-embed --bin host
	$(MAKE) -C demos/embedding chost TARGET_DIR=$(EMBED_TARGET_DIR)
	LD_LIBRARY_PATH=$(EMBED_TARGET_DIR) demos/embedding/chost

# What a contributor runs before a push: `qa`, then both suites on this build, the documents, the embedding demo and the
# surface gate. `qa` costs a fraction of the passes, so a formatting or clippy
# failure stops the gate before the suites start.
#
# The passes run in a sub-make that starts only once `qa` has finished, whatever
# `-j` says; as prerequisites beside `qa`, `make -j` would start them together.
# A platform's Smoke job runs each pass as a step of its own, and no `qa`
# (docs/analysis/ci.md). The producer pass leads: it is short, and a stale
# ledger row fails it.
SMOKE_PASSES := smoke-producers smoke-lang smoke-impl smoke-eager smoke-charge \
                doctest embedding semver-check

smoke: qa  ## qa, then both suites, the doctests, the embedding demo and the surface gate
	@$(MAKE) --no-print-directory $(SMOKE_PASSES)
	@echo "=== all smoke tests passed ==="

# CI documents private items too, and most of this crate is private — without
# the flag rustdoc never resolves a link into a `pub(crate)` item, so a broken
# one reaches CI unseen. Keep the flag here and in .github/workflows in step.
#
# `--doc` is separate from `cargo doc` because rendering an example is not
# compiling one: `cargo doc` will happily render a call whose signature moved
# under it. Nothing else builds doctests — `test` passes `--lib` and
# `--test '*'`, both of which exclude them.
#
# `--all-features` builds the MLIR tier, which finds LLVM 22 through
# `MLIR_SYS_220_PREFIX` in the environment (docs/impl/mlir.md).
#
# `prose` comes first: it fails most often and reports in seconds, and the QA
# job runs it before anything else (docs/analysis/ci.md). `tree-producers`
# builds the release rig, so it follows the checks that take seconds.
qa: prose audit agents-check tree-producers rise crosscheck  ## The PR gate's QA job and the Android cross-check, locally (docs/testing.md)
	cargo fmt --check
	cargo clippy --workspace --all-targets --all-features -- -D warnings
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --document-private-items
	cargo test --workspace --doc


# The integration and rig tests build the `ci` profile, as the Rust Tests jobs
# do (docs/analysis/ci.md).
test: smoke  ## smoke (qa first), then the Rust unit, integration and rig tests
	cargo test --workspace --lib --all-features
	cargo test --test '*' --profile ci -- --skip property
	cargo test -p elle-rig --profile ci

# Compile the arms a Linux gate never reaches. There are two of them, and the
# workflow checks both — so this target checks both, or a branch discovers the
# second one in CI.
#
# macOS is the io_uring blind spot: a binding the thread-pool backend never
# reads stays invisible until the Mac runner reports it, so this arm runs
# clippy. Android is the `not(target_os = "linux")` blind spot: Rust spells it
# `"android"`, so it takes every else-arm written for a desktop unix, and its
# libc answers for a different set of calls. It runs `cargo check`, which is
# what the workflow's Android job runs — this target predicts the gate rather
# than raising it.
#
# Neither step codegens or links, so neither needs an SDK or an NDK — only the
# target's std. `ffi` and `zstd` build C for the host and cannot cross, hence
# `--no-default-features`; that also drops the variant balancing `HeapObject`,
# so allow that one lint (the default-features gates above still enforce it).
# A missing target costs local feedback and nothing else.
CROSS_TARGET := x86_64-apple-darwin
ANDROID_TARGET := aarch64-linux-android

crosscheck:  ## Compile the macOS and Android cfg arms (no SDK or NDK needed)
	@if rustup target list --installed | grep -qx '$(CROSS_TARGET)'; then \
		cargo clippy --target $(CROSS_TARGET) --no-default-features -p elle \
			-- -D warnings -A clippy::large_enum_variant || exit 1; \
	else echo "SKIPPED macOS: rustup target add $(CROSS_TARGET)"; fi
	@if rustup target list --installed | grep -qx '$(ANDROID_TARGET)'; then \
		cargo check --target $(ANDROID_TARGET) --no-default-features -p elle || exit 1; \
	else echo "SKIPPED Android: rustup target add $(ANDROID_TARGET)"; fi

# ── Clean ───────────────────────────────────────────────────────────

clean:  ## Remove build artifacts and generated docs
	cargo clean
	rm -f docs/pipeline.svg

space:  ## Reclaim disk: drop cargo intermediates, keep built executables
	rm -rf target/{debug,release,ci}/{deps,build,incremental,.fingerprint,examples}

# ── Help ────────────────────────────────────────────────────────────

help:  ## Show this help
	@grep -E '^[a-z].*:.*##' $(MAKEFILE_LIST) | \
		sed 's/:.*##/\t/' | \
		column -t -s '	'

# One variable's value, as make expands it: `make print-JOBS`. Several of these
# are conditional on the environment or computed by `$(shell …)`, so reading
# the assignment is not reading the value. tests/integration/capacity.rs checks
# the job count through this rule.
print-%:
	@echo '$($*)'
