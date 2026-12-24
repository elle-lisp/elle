// audited: 2026-12-24
//! Formatting a single value: type dispatch, then width/alignment padding.
//!
//! src/primitives/format/overview.md

use crate::primitives::ctx::NativeCtx;
use crate::primitives::formatspec::{
    parse_format_spec, spec_type_char, Align, FormatSpec, FormatType,
};
use crate::primitives::string::seam::Apart;
use crate::segment::Generation;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK};
use crate::value::Value;

/// Format a single value according to a parsed format spec.
pub(super) fn format_value(
    value: &Value,
    spec_str: &str,
    ctx: &mut NativeCtx,
) -> Result<String, (SignalBits, Value)> {
    let mut spec = parse_format_spec(spec_str, ctx)?;

    // Resolve default alignment based on value type:
    // numbers default to right-align, everything else to left-align.
    let is_numeric = value.as_int().is_some() || value.as_float().is_some();
    if spec.align == Align::Default {
        spec.align = if is_numeric {
            Align::Right
        } else {
            Align::Left
        };
    }

    // Get the raw formatted string (before width/align)
    let raw = format_raw(value, &spec, ctx)?;

    // Apply width and alignment. The `0` before a width fills a number after
    // its sign.
    let after_sign = spec.zero && is_numeric;
    Ok(apply_width_align(
        &raw,
        &spec,
        after_sign,
        ctx.unicode_generation(),
    ))
}

/// Format the value's content without width/alignment padding.
fn format_raw(
    value: &Value,
    spec: &FormatSpec,
    ctx: &mut NativeCtx,
) -> Result<String, (SignalBits, Value)> {
    // Integer formatting
    if let Some(n) = value.as_int() {
        return format_int(n, spec, ctx);
    }

    // Float formatting
    if let Some(f) = value.as_float() {
        return format_float(f, spec, ctx);
    }

    // String formatting
    if value.is_string() {
        return value
            .with_string(|s| format_string(s, spec, ctx))
            .unwrap_or_else(|| Ok(String::new()));
    }

    // For all other types: only None or StringType specs are valid, and the
    // value renders as `string` renders it, a keyword by its name.
    match spec.ty {
        FormatType::None | FormatType::StringType => {
            let (sig, rendered) = crate::primitives::convert::prim_to_string(ctx, &[*value]);
            if sig != SIG_OK {
                return Err((sig, rendered));
            }
            let s = rendered.with_string(str::to_string).unwrap_or_default();
            if let Some(prec) = spec.precision {
                let truncated: String = s.chars().take(prec).collect();
                return Ok(truncated);
            }
            Ok(s)
        }
        _ => Err((
            SIG_ERROR,
            ctx.error(
                "format-error",
                format!(
                    "string/format: cannot format {} with spec '{}'",
                    value.type_name(),
                    spec_type_char(spec.ty)
                ),
            ),
        )),
    }
}

fn format_int(
    n: i64,
    spec: &FormatSpec,
    ctx: &mut NativeCtx,
) -> Result<String, (SignalBits, Value)> {
    match spec.ty {
        FormatType::None | FormatType::Decimal => Ok(format!("{}", n)),
        FormatType::Hex => Ok(format!("{:x}", n)),
        FormatType::HexUpper => Ok(format!("{:X}", n)),
        FormatType::Octal => Ok(format!("{:o}", n)),
        FormatType::Binary => Ok(format!("{:b}", n)),
        FormatType::Float => {
            let f = n as f64;
            match spec.precision {
                Some(prec) => Ok(format!("{:.prec$}", f, prec = prec)),
                None => Ok(format!("{:.1}", f)),
            }
        }
        FormatType::Scientific => {
            let f = n as f64;
            match spec.precision {
                Some(prec) => Ok(format!("{:.prec$e}", f, prec = prec)),
                None => Ok(format!("{:e}", f)),
            }
        }
        _ => Err((
            SIG_ERROR,
            ctx.error(
                "format-error",
                format!(
                    "string/format: cannot format integer with spec '{}'",
                    spec_type_char(spec.ty)
                ),
            ),
        )),
    }
}

fn format_float(
    f: f64,
    spec: &FormatSpec,
    ctx: &mut NativeCtx,
) -> Result<String, (SignalBits, Value)> {
    match spec.ty {
        FormatType::None | FormatType::Float => match spec.precision {
            Some(prec) => Ok(format!("{:.prec$}", f, prec = prec)),
            None => Ok(format!("{}", f)),
        },
        FormatType::Scientific => match spec.precision {
            Some(prec) => Ok(format!("{:.prec$e}", f, prec = prec)),
            None => Ok(format!("{:e}", f)),
        },
        FormatType::Decimal => Ok(format!("{}", f as i64)),
        FormatType::Hex => Ok(format!("{:x}", f as i64)),
        FormatType::HexUpper => Ok(format!("{:X}", f as i64)),
        FormatType::Octal => Ok(format!("{:o}", f as i64)),
        FormatType::Binary => Ok(format!("{:b}", f as i64)),
        _ => Err((
            SIG_ERROR,
            ctx.error(
                "format-error",
                format!(
                    "string/format: cannot format float with spec '{}'",
                    spec_type_char(spec.ty)
                ),
            ),
        )),
    }
}

fn format_string(
    s: &str,
    spec: &FormatSpec,
    ctx: &mut NativeCtx,
) -> Result<String, (SignalBits, Value)> {
    match spec.ty {
        FormatType::None | FormatType::StringType => {
            if let Some(prec) = spec.precision {
                Ok(s.chars().take(prec).collect())
            } else {
                Ok(s.to_string())
            }
        }
        _ => Err((
            SIG_ERROR,
            ctx.error(
                "format-error",
                format!(
                    "string/format: cannot format string with spec '{}'",
                    spec_type_char(spec.ty)
                ),
            ),
        )),
    }
}

/// Pad `s` to the spec's width. Where `after_sign` holds, a leading minus
/// stays in front of the padding. The fill and the value keep their graphemes
/// apart.
fn apply_width_align(s: &str, spec: &FormatSpec, after_sign: bool, gen: Generation) -> String {
    let width = match spec.width {
        Some(w) => w,
        None => return s.to_string(),
    };

    let char_count = s.chars().count();
    if char_count >= width {
        return s.to_string();
    }

    let padding = width - char_count;
    let fill = |count: usize| spec.fill.to_string().repeat(count);

    // Align::Default is resolved in format_value before reaching here.
    let (left_pad, right_pad) = match spec.align {
        Align::Left => (0, padding),
        Align::Right => (padding, 0),
        Align::Center => {
            let left = padding / 2;
            let right = padding - left;
            (left, right)
        }
        Align::Default => unreachable!(),
    };

    let (sign, body) = match s.strip_prefix('-') {
        Some(rest) if after_sign => ("-", rest),
        _ => ("", s),
    };
    let mut result = Apart::new(gen);
    result.push(sign);
    result.push(&fill(left_pad));
    result.push(body);
    result.push(&fill(right_pad));
    result.into_text()
}
