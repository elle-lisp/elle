// audited: 2026-12-05
//! The port primitives over a terminal: whether a port is one, its size, its echo and canonical modes, and their reset.
//!
//! docs/io/tty.md

use super::*;
use crate::value::heap::TableKey;

/// The `:io-error` a terminal call raises.
fn refused(ctx: &mut NativeCtx, prim_name: &str, err: std::io::Error) -> (SignalBits, Value) {
    let msg = crate::port::tty::refusal(prim_name, &err);
    (SIG_ERROR, ctx.error("io-error", msg))
}

/// The value of `:echo` or `:canonical`, which is a boolean.
pub(super) fn mode_arg(
    val: Value,
    key: &str,
    ctx: &mut NativeCtx,
) -> Result<bool, (SignalBits, Value)> {
    val.as_bool().ok_or_else(|| {
        (
            SIG_ERROR,
            ctx.error(
                "type-error",
                format!(
                    "port/set-options: :{key} takes a boolean, got {}",
                    val.type_name()
                ),
            ),
        )
    })
}

/// Change the modes `port/set-options` named, if it named any.
pub(super) fn set_modes(
    port: &Port,
    echo: Option<bool>,
    canonical: Option<bool>,
    ctx: &mut NativeCtx,
) -> Result<(), (SignalBits, Value)> {
    if echo.is_none() && canonical.is_none() {
        return Ok(());
    }
    port.set_tty_modes(echo, canonical)
        .map_err(|e| refused(ctx, "port/set-options", e))
}

/// (port/tty? port) → boolean
pub(super) fn prim_port_tty_p(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    match extract_port(&args[0], "port/tty?", ctx) {
        Ok(port) => (SIG_OK, Value::bool(port.is_tty())),
        Err(e) => e,
    }
}

/// (port/tty-size port) → {:rows :cols :x-pixels :y-pixels}
pub(super) fn prim_port_tty_size(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    let port = match extract_port(&args[0], "port/tty-size", ctx) {
        Ok(p) => p,
        Err(e) => return e,
    };
    let size = match port.tty_size() {
        Ok(s) => s,
        Err(e) => return refused(ctx, "port/tty-size", e),
    };
    let mut fields = std::collections::BTreeMap::new();
    for (key, n) in [
        ("rows", size.rows),
        ("cols", size.cols),
        ("x-pixels", size.x_pixels),
        ("y-pixels", size.y_pixels),
    ] {
        fields.insert(TableKey::keyword(key), Value::int(i64::from(n)));
    }
    (SIG_OK, ctx.struct_from(fields))
}

/// (port/tty-reset port) → nil
///
/// Yields, because the bytes a read took past its answer sit in the
/// scheduler's backend, which puts the modes back and throws them away. A
/// closed port has no terminal, so it answers here.
pub(super) fn prim_port_tty_reset(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    match extract_port(&args[0], "port/tty-reset", ctx) {
        Ok(port) if port.is_closed() => (SIG_OK, Value::NIL),
        Ok(_) => (SIG_IO, IoRequest::new(ctx, IoOp::TtyReset, args[0])),
        Err(e) => e,
    }
}
