// audited: 2026-11-30
// The unit-test harness: one module per file in this directory, each pulled
// into the shared test binary.
//
// tests/overview.md
mod symbol {
    include!("symbol.rs");
}
mod value {
    include!("value.rs");
}
mod primitives {
    include!("primitives.rs");
}
mod closures_and_lambdas {
    include!("closures_and_lambdas.rs");
}
mod bytecode_debug {
    include!("bytecode_debug.rs");
}
mod bytecode_safety {
    include!("bytecode_safety.rs");
}
mod hir_debug {
    include!("hir_debug.rs");
}
#[cfg(feature = "jit")]
mod jit {
    include!("jit.rs");
}
mod table_key {
    include!("table_key.rs");
}
mod value_order {
    include!("value_order.rs");
}
mod key_order {
    include!("key_order.rs");
}
mod cycle {
    include!("cycle.rs");
}
mod mutable_store {
    include!("mutable_store.rs");
}
mod mutable_bytes {
    include!("mutable_bytes.rs");
}
mod mutable_array {
    include!("mutable_array.rs");
}
mod mutable_cell {
    include!("mutable_cell.rs");
}
mod mutable_set {
    include!("mutable_set.rs");
}
mod mutable_set_model {
    include!("mutable_set_model.rs");
}
mod mutable_struct {
    include!("mutable_struct.rs");
}
mod mutable_struct_model {
    include!("mutable_struct_model.rs");
}
mod proptest_config {
    include!("proptest_config.rs");
}
