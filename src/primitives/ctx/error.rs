// audited: 2026-12-01
//! The error values a primitive's ctx builds, each born on the ctx's heap in the call's region.
//!
//! docs/impl/region/ctx.md
//! src/error/overview.md

use super::Alloc;
use crate::value::Value;

impl<'h> Alloc<'h> {
    /// Construct an error value `{:error :kind :message msg}` born on the ctx's
    /// heap in the call's region (the ergonomic forwarder a native body uses
    /// instead of `error_val_in`).
    ///
    /// The kind keyword is an immediate: identity only, **spelling not
    /// recorded**. `Alloc` holds no symbol table, so this method records
    /// nothing. [`NativeCtx::error`](super::NativeCtx::error) overrides it to
    /// record the spelling first, and every native that holds a ctx holds a
    /// `NativeCtx`. The bare-boundary constructors reach this method directly
    /// and have no memo to record into (docs/impl/symbol.md).
    #[inline]
    pub fn error(&self, kind: &str, msg: impl Into<String>) -> Value {
        crate::value::build::error(self.heap(), kind, msg, self.region)
    }

    /// Construct an error value with extra context fields, born in the call's
    /// region — the ctx forwarder for `error_val_extra_in`.
    #[inline]
    pub fn error_extra(
        &self,
        kind: &str,
        msg: impl Into<String>,
        extra: &[(&str, Value)],
    ) -> Value {
        crate::value::build::error_extra(self.heap(), kind, msg, extra, self.region)
    }

    /// The error value a program catches for an `LError`, its position and
    /// its lint code in fields, born in the call's region.
    #[inline]
    pub fn error_from(&self, kind: &str, err: &crate::error::LError) -> Value {
        crate::value::build::error_from(self.heap(), kind, err, self.region)
    }

    /// The runtime no-match error for `match`, born in the call's region —
    /// the ctx forwarder for `match_fail_error_in`.
    #[inline]
    pub fn match_fail(&self, val: Value) -> Value {
        crate::value::build::match_fail(self.heap(), val, self.region)
    }
}
