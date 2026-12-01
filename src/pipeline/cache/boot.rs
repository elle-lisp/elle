// audited: 2026-12-01
//! Build a compile context out of a hydrated boot image, in place of compiling core.lisp and prelude.lisp.
//!
//! docs/impl/image/boot.md

use super::CompileCtx;
use crate::pipeline::bootstrap::install_core_exports;
use crate::primitives::{build_primitive_meta, register_primitives};
use crate::symbol::SymbolTable;
use crate::syntax::Expander;
use crate::vm::VM;

impl CompileCtx {
    /// Build a compile context out of the hydrated boot image `boot`.
    ///
    /// The primitives still register on the macro VM, because a native-fn is a
    /// process-local id no image carries; everything else is installed from the
    /// image. `symbols` is the instance's own table, which the hydration has
    /// already taught the image's spellings — the throwaway table `on_vm` uses
    /// would know none of them.
    pub(crate) fn from_boot_image(
        heap_ptr: *mut crate::value::fiberheap::FiberHeap,
        boot: &crate::image::boot::Boot,
        symbols: &mut SymbolTable,
    ) -> Self {
        let trace = crate::trace::boot();
        let t = std::time::Instant::now();
        let mut vm = VM::new_with_heap(heap_ptr);
        let mut init_symbols = SymbolTable::new();
        let mut meta = register_primitives(&mut vm, &mut init_symbols);
        let mut expander = Expander::on_vm(&mut vm);
        expander.set_eval_meta(build_primitive_meta(&mut init_symbols));
        crate::phase!(trace, "boot", t, "primitives-macrovm");
        let t = std::time::Instant::now();
        install_core_exports(boot.core_exports(), symbols, &mut meta, &mut expander);
        boot.install_macros(unsafe { &mut *heap_ptr }, &mut expander, symbols);
        crate::phase!(trace, "boot", t, "image-core-and-macros");
        vm.set_symbols(std::ptr::null_mut());
        Self::assemble(vm, expander, meta, boot.core_exports())
    }
}
