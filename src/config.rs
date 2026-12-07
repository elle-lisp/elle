// audited: 2026-12-07
//! Two configurations: `Config` is set once at startup and read anywhere,
//! `RuntimeConfig` rides on one VM and a running program may change it.
//!
//! docs/config.md

use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};

static CONFIG: OnceLock<Config> = OnceLock::new();

/// The cache directory a process takes when no `--cache=` names one
/// (docs/config.md).
fn default_cache_dir() -> Option<String> {
    cache_dir_from(|name| std::env::var(name).ok(), &std::env::temp_dir())
}

/// The default cache directory, reading variables through `var` and taking
/// `temp` as the platform temp directory: `ELLE_CACHE`, then
/// `$XDG_CACHE_HOME/elle`, then `$HOME/.cache/elle`, then `temp/elle-cache`.
///
/// `None` only for an empty `ELLE_CACHE`. Every other empty variable counts as
/// unset, so a lookup always ends at a directory.
fn cache_dir_from(var: impl Fn(&str) -> Option<String>, temp: &std::path::Path) -> Option<String> {
    use std::path::Path;
    if let Some(v) = var("ELLE_CACHE") {
        return if v.is_empty() { None } else { Some(v) };
    }
    let set = |name| var(name).filter(|v| !v.is_empty());
    let dir = if let Some(xdg) = set("XDG_CACHE_HOME") {
        Path::new(&xdg).join("elle")
    } else if let Some(home) = set("HOME") {
        Path::new(&home).join(".cache").join("elle")
    } else {
        temp.join("elle-cache")
    };
    Some(dir.to_string_lossy().into_owned())
}

/// The defaults a read before [`init`] answers from. A separate cell, so
/// reading early does not decide what [`init`] may install.
static DEFAULTS: OnceLock<Config> = OnceLock::new();

/// Read the global config. Before [`init`], answers from the defaults.
///
/// The read does NOT install those defaults. A `get_or_init` here would let
/// any incidental early read decide the whole process's configuration and
/// silently discard every flag the user passed. A scratch heap sizing its page
/// pool reads early, and so does a page claim asking whether `--dump=stats` is
/// on. Startup order would then be a standing hazard, because something
/// allocates before `init`: the pre-VM `unicode!` prescan parses source, and
/// parsing allocates. Answering from a separate cell removes the hazard rather
/// than restating the ordering rule.
/// tests/cli/trace-phases.lisp pins it: those runs pass a file, which
/// is the path that takes the prescan.
pub fn get() -> &'static Config {
    match CONFIG.get() {
        Some(c) => c,
        None => DEFAULTS.get_or_init(Config::default),
    }
}

/// Initialize the global config. The first call wins; later calls are no-ops.
pub fn init(config: Config) {
    let _ = CONFIG.set(config);
}

mod policy;
pub use policy::{GraftPolicy, JitPolicy, JitVerifier, MlirPolicy, WasmPolicy};

mod keywords;
pub use keywords::{dump_bits, trace_bits, DUMP_KEYWORDS, TRACE_KEYWORDS};

// ── RuntimeConfig ─────────────────────────────────────────────────

/// The authoritative trace bitfield of one Elle instance — an `Arc<AtomicU32>`
/// rooted on the instance's `FiberHeap`. Every reader of *this instance's* trace
/// state reads this one cell: the VM (via `RuntimeConfig::has_trace_bit`), the
/// region pool's `PAGES` gate, and a channel's `CHAN` gate (each holds a clone).
/// Two coexisting instances own two distinct cells, so a diagnostic toggle on one
/// never leaks into the other. The corpus runner relies on that isolation to keep
/// a `--trace=`-heavy file from bleeding into the rest of a shared run.
pub type TraceCell = Arc<AtomicU32>;

/// Mutable runtime configuration stored on the VM.
///
/// Accessible from Elle via `(vm/config)`. Changes take effect immediately.
/// Separate from `Config` (which is static/global) so that each VM — a test
/// worker, an embedded instance — carries its own.
#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    /// Active trace keywords. The human-readable set behind `(vm/config :trace)`;
    /// the fast-path bits live in `trace_cell`, which is the single source of truth
    /// (`set_trace` keeps the two in step).
    pub trace: HashSet<String>,
    /// This instance's authoritative trace bitfield (shared with the heap and the
    /// off-VM readers). A clone of the heap's [`TraceCell`]; reads are one relaxed
    /// atomic load, so there is no separate `u32` cache to fall stale across files.
    trace_cell: TraceCell,
    /// JIT compilation policy.
    pub jit: JitPolicy,
    /// WASM compilation policy.
    pub wasm: WasmPolicy,
    /// MLIR compilation policy for GPU-eligible functions.
    pub mlir: MlirPolicy,
    /// Print bytecode before execution.
    pub debug_bytecode: bool,
    /// Print compilation stats on exit.
    pub stats: bool,
    /// How many non-tail closure calls may be in progress on one fiber before
    /// the next halts with `:stack-overflow` (`(vm/config :max-depth)`).
    pub max_depth: usize,
}

/// The depth cap a VM starts with: deep enough for any recursion a program
/// means, shallow enough that a runaway one stops after a few gigabytes
/// (docs/impl/vm.md).
pub const DEFAULT_MAX_DEPTH: usize = 10_000_000;

impl RuntimeConfig {
    /// Build a RuntimeConfig from the static global Config, threading in the
    /// instance's [`TraceCell`] (the heap's) so `has_trace_bit` and every off-VM
    /// reader observe one shared bitfield. The CLI `--trace=` keywords seed it.
    pub fn from_static_config(config: &Config, trace_cell: TraceCell) -> Self {
        let mut trace = HashSet::new();
        let mut bits = 0u32;
        for kw in &config.trace_keywords {
            trace.insert(kw.clone());
            bits |= trace_bits::from_name(kw);
        }
        let rc = RuntimeConfig {
            trace,
            trace_cell,
            jit: config.jit.clone(),
            wasm: config.wasm.clone(),
            mlir: config.mlir.clone(),
            debug_bytecode: bits & trace_bits::BYTECODE != 0,
            stats: config.stats,
            max_depth: DEFAULT_MAX_DEPTH,
        };
        rc.trace_cell.store(bits, Ordering::Relaxed);
        rc
    }

    /// Set the trace keyword set and update the shared bitfield.
    pub fn set_trace(&mut self, keywords: HashSet<String>) {
        let mut bits = 0u32;
        for kw in &keywords {
            bits |= trace_bits::from_name(kw);
        }
        self.trace = keywords;
        self.trace_cell.store(bits, Ordering::Relaxed);
    }

    /// Check if a trace bit is set (fast path — one relaxed atomic load).
    #[inline(always)]
    pub fn has_trace_bit(&self, bit: u32) -> bool {
        self.trace_cell.load(Ordering::Relaxed) & bit != 0
    }
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        RuntimeConfig {
            trace: HashSet::new(),
            trace_cell: Arc::new(AtomicU32::new(0)),
            jit: JitPolicy::build_default(),
            wasm: WasmPolicy::Off,
            mlir: MlirPolicy::build_default(),
            debug_bytecode: false,
            stats: false,
            max_depth: DEFAULT_MAX_DEPTH,
        }
    }
}

// ── Config (static) ───────────────────────────────────────────────

/// All runtime configuration for Elle: what the build decides, and what the
/// command line sets (docs/config.md). The tier policies start where the build
/// puts them. `--jit=` sets the JIT's in a JIT build, and the rig and an
/// embedding host may set any of them.
#[derive(Debug, Clone)]
pub struct Config {
    /// JIT compilation policy.
    pub jit: JitPolicy,

    /// Print compilation stats on exit.
    pub stats: bool,

    /// MLIR compilation policy for GPU-eligible functions.
    pub mlir: MlirPolicy,

    /// WASM compilation policy.
    pub wasm: WasmPolicy,

    /// Skip stdlib loading entirely (primitives only).
    pub no_stdlib: bool,

    /// The cache directory, beneath which the compiled stdlib, boot images and
    /// compiled WASM modules live. `None` = caching disabled (`--cache=`, or an
    /// empty `ELLE_CACHE`).
    pub cache: Option<String>,

    /// Where a boot image is read and stored (`--boot-image=`). The default is
    /// the embedded blob, then the warm cache beneath the `--cache=` directory
    /// (docs/impl/image/boot.md).
    pub boot_image: crate::image::boot::BootImage,

    // -- Paths --
    /// Elle home directory (module resolution root).
    pub home: Option<String>,

    /// Colon-separated module search path.
    pub path: Option<String>,

    // -- Output --
    /// JSON output on stderr (errors, stats, timing).
    pub json: bool,

    /// Write the emitted WASM module bytes out. `src/wasm/mod.rs` owns where.
    pub wasm_dump: bool,

    /// Print LIR before WASM emission.
    pub wasm_lir: bool,

    /// Chunk user expressions into sub-thunks (experimental).
    pub wasm_chunk: bool,

    /// Sparse spill: only spill live registers at suspend points.
    /// Reduces code size from O(total_regs * suspend_points) to
    /// O(live_regs * suspend_points). On by default.
    pub wasm_sparse_spill: bool,

    /// Compiler stages to dump (from `--dump=kw1,kw2,...`). Valid keywords
    /// are listed in `DUMP_KEYWORDS`. When non-empty, the compiler runs up
    /// to each requested stage, prints its artifact, and exits without
    /// executing.
    pub dump: HashSet<String>,

    /// Whether a unit compiled after the boot grafts its calls
    /// (docs/impl/graft.md). No flag sets it. The rig sets it, and an embedding
    /// host may.
    pub graft: GraftPolicy,

    /// Trace keywords from `--trace=kw1,kw2,...`.
    /// Stored here from CLI parsing, then merged into RuntimeConfig on VM init.
    pub trace_keywords: Vec<String>,

    /// Initial page size for region allocation (CLI: --region-page-size).
    /// Must be a power of two >= the OS page size, which is also the default
    /// (docs/impl/region/model.md).
    pub region_page_size: usize,

    /// The floor of the per-thread page pool's budget, in bytes
    /// (`--page-pool-max`, docs/impl/region/pagecache.md).
    pub page_pool_max: usize,

    /// The most the page pool's budget grows to (`--page-pool-ceiling`).
    /// `None` = 64 MiB, or the floor if that is larger.
    pub page_pool_ceiling: Option<usize>,

    /// The Unicode segmentation generation new VMs default to, resolved
    /// once at startup from `--unicode=` and the main file's `(unicode! …)`
    /// declaration. `None` = the newest vendored generation. Embedding
    /// hosts override per-instance via `Runtime::with_unicode`; worker VMs
    /// inherit their parent's generation explicitly.
    pub unicode: Option<crate::segment::Generation>,

    /// `--help`: print the usage and exit before any VM exists.
    pub help: bool,

    /// `--version`: print the banner and exit before any VM exists.
    pub version: bool,

    /// This process runs `elle test`. No flag sets it. It is what lets the
    /// runner's worker turn a tier off or make it eager through `vm/config-set`,
    /// which every other program is refused (docs/test-runner.md).
    pub test_runner: bool,

    /// Whether Cranelift verifies each function the JIT compiles, from
    /// `--jit-verify=` and the build (docs/impl/verifier.md).
    pub jit_verifier: JitVerifier,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            // `Config::parse` starts from this, so the tier policies here are
            // also the ones `elle` runs with (docs/config.md).
            jit: JitPolicy::build_default(),
            stats: false,
            mlir: MlirPolicy::build_default(),
            wasm: WasmPolicy::Off,
            no_stdlib: false,
            cache: default_cache_dir(),
            boot_image: crate::image::boot::BootImage::Process,
            home: std::env::var("ELLE_HOME").ok(),
            path: std::env::var("ELLE_PATH").ok(),
            json: false,
            wasm_dump: false,
            wasm_lir: false,
            wasm_chunk: false,
            wasm_sparse_spill: true,
            dump: HashSet::new(),
            graft: GraftPolicy::On,
            trace_keywords: Vec::new(),
            region_page_size: crate::value::fiberheap::pagepool::base_page(),
            page_pool_max: 4 * 1024 * 1024,
            page_pool_ceiling: None,
            unicode: None,
            help: false,
            version: false,
            test_runner: false,
            jit_verifier: JitVerifier::build_default(),
        }
    }
}

mod parse;

impl Config {
    /// Run the JIT verifier in this process whatever its flags say: what
    /// `elle test` and the rig do (docs/impl/verifier.md).
    pub fn verify_jit_for_tests(&mut self) {
        self.jit_verifier = JitVerifier::On;
    }

    /// The Unicode segmentation generation new VMs default to.
    pub fn unicode_generation(&self) -> crate::segment::Generation {
        self.unicode.unwrap_or(crate::segment::Generation::NEWEST)
    }

    /// The page pool's budget, from its floor to its ceiling.
    pub fn page_pool_budget(&self) -> std::ops::RangeInclusive<usize> {
        let ceiling = self.page_pool_ceiling.unwrap_or(64 << 20);
        self.page_pool_max..=ceiling.max(self.page_pool_max)
    }

    /// The boot-image policy this process starts instances with.
    pub fn boot_image(&self) -> crate::image::boot::BootImage {
        self.boot_image.clone()
    }

    /// Check if a trace keyword is set.
    pub fn has_trace(&self, keyword: &str) -> bool {
        self.trace_keywords.iter().any(|k| k == keyword)
    }

    /// Compute trace bits for this config (bitfield of enabled trace keywords).
    pub fn trace_bits(&self) -> u32 {
        let mut bits = 0u32;
        for kw in &self.trace_keywords {
            bits |= trace_bits::from_name(kw);
        }
        bits
    }

    /// Whether JIT compilation is enabled.
    pub fn jit_enabled(&self) -> bool {
        self.jit.enabled()
    }

    /// Whether WASM tiered compilation is enabled (lazy mode).
    pub fn wasm_tier_enabled(&self) -> bool {
        matches!(self.wasm, WasmPolicy::Lazy { .. })
    }

    /// Whether full-module WASM mode is enabled.
    pub fn wasm_full(&self) -> bool {
        matches!(self.wasm, WasmPolicy::Full)
    }
}

#[cfg(test)]
mod tests;
