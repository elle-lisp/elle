// audited: 2026-12-11
//! How a value crosses into compiled code and back: an immediate as its two
//! words, a heap value as a handle the host's table holds.
//!
//! docs/impl/wasm.md

use super::ElleHost;
use crate::value::Value;

impl ElleHost {
    /// Convert a Value to its WASM representation (tag, payload).
    /// Immediate values pass through directly. Heap values get a handle.
    pub fn value_to_wasm(&mut self, value: Value) -> (i64, i64) {
        let (tag, payload) = value.to_bits();
        if value.is_heap() {
            // Heap: insert into handle table, payload becomes handle
            let handle = self.handles.insert(value);
            (tag as i64, handle as i64)
        } else {
            // Immediate: tag and payload pass through as-is
            (tag as i64, payload as i64)
        }
    }

    /// Install a module's constant pool. Each heap constant takes a handle up
    /// front, which `pool_to_handle` records at its pool index. An immediate
    /// takes none, so pool and handle indices diverge in a mixed pool.
    pub fn install_const_pool(&mut self, const_pool: Vec<Value>) {
        self.pool_to_handle = const_pool
            .iter()
            .map(|value| {
                if value.is_heap() {
                    self.handles.insert(*value)
                } else {
                    0
                }
            })
            .collect();
        self.const_pool = const_pool;
    }

    /// The WASM representation of const-pool entry `index`: an immediate
    /// passes through, and a heap value's payload is the handle `create_store`
    /// gave it.
    pub fn const_to_wasm(&self, index: usize) -> (i64, i64) {
        let value = self.const_pool[index];
        let (tag, payload) = value.to_bits();
        if value.is_heap() {
            (tag as i64, self.pool_to_handle[index] as i64)
        } else {
            (tag as i64, payload as i64)
        }
    }

    /// Convert WASM representation (tag, payload) back to a Value.
    /// Immediate values are reconstructed directly. Heap values are
    /// looked up in the handle table.
    pub fn wasm_to_value(&self, tag: i64, payload: i64) -> Value {
        let carried = Value::from_bits(tag as u64, payload as u64);
        if carried.is_heap() {
            self.handles.get(payload as u64)
        } else {
            carried
        }
    }
}
