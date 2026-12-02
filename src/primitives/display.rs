// audited: 2026-12-01
//! The display primitives: `pp` pretty-prints a value to stdout, and `describe` names its type and size.
//!
//! docs/io.md

use crate::primitives::def::RegionEffect;
use crate::segment::{grapheme_count, graphemes, Generation};
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_OK};
use crate::value::types::Arity;
use crate::value::Value;

/// The columns `pp` fills, counted in graphemes.
const DEFAULT_WIDTH: usize = 80;

/// `s` in quotes, cut after its first `n` graphemes and marked `...` when it holds more.
fn quoted(s: &str, n: usize, gen: Generation) -> String {
    let end: usize = graphemes(s, gen).take(n).map(str::len).sum();
    if end < s.len() {
        format!("\"{}...\"", &s[..end])
    } else {
        format!("\"{}\"", s)
    }
}

/// Generate a flat single-line representation of a value
fn flat_repr(
    val: Value,
    symbols: Option<&crate::symbol::SymbolTable>,
    gen: Generation,
    depth: usize,
) -> String {
    // Depth limit to prevent infinite recursion on circular structures
    if depth > 10 {
        return "...".to_string();
    }

    // Simple immediate values
    if val.is_nil() {
        return "nil".to_string();
    }

    if val.is_empty_list() {
        return "()".to_string();
    }

    if let Some(b) = val.as_bool() {
        return b.to_string();
    }

    if let Some(n) = val.as_int() {
        return n.to_string();
    }

    if let Some(n) = val.as_float() {
        return n.to_string();
    }

    if let Some(r) = val.with_string(|s| quoted(s, 60, gen)) {
        return r;
    }

    if val.as_symbol().is_some() || val.is_keyword() {
        // Render through the memo so spellings resolve.
        return format!("{}", val.display_with(symbols));
    }

    // Lists
    if let Some(_cons) = val.as_pair() {
        let mut parts = Vec::new();
        let mut current = val;
        while let Some(pair) = current.as_pair() {
            parts.push(flat_repr(pair.first, symbols, gen, depth + 1));
            current = pair.rest;
        }
        if !current.is_empty_list() && !current.is_nil() {
            parts.push(format!(". {}", flat_repr(current, symbols, gen, depth + 1)));
        }
        return format!("({})", parts.join(" "));
    }

    // @array (mutable)
    if let Some(vec) = val.array_mut_read() {
        let parts: Vec<String> = vec
            .iter()
            .map(|v| flat_repr(*v, symbols, gen, depth + 1))
            .collect();
        return format!("@[{}]", parts.join(" "));
    }

    // @struct (mutable)
    if let Some(table) = val.struct_mut_read() {
        let mut parts = Vec::new();
        for (k, v) in table.iter() {
            parts.push(format!(
                "{} {}",
                crate::value::types::TableKeyDisplay(k, symbols),
                flat_repr(*v, symbols, gen, depth + 1)
            ));
        }
        return format!("@{{{}}}", parts.join(" "));
    }

    // struct (immutable)
    if let Some(struct_map) = val.as_struct() {
        let mut parts = Vec::new();
        for (k, v) in struct_map.iter() {
            parts.push(format!(
                "{} {}",
                crate::value::types::TableKeyDisplay(k, symbols),
                flat_repr(*v, symbols, gen, depth + 1)
            ));
        }
        return format!("{{{}}}", parts.join(" "));
    }

    // Closures
    if val.is_closure() {
        return "<closure>".to_string();
    }

    // Fibers
    if val.as_fiber().is_some() {
        return "<fiber>".to_string();
    }

    // Native functions
    if val.as_native_fn().is_some() {
        return "<native-fn>".to_string();
    }

    // Default fallback
    val.to_string()
}

/// Pretty-print a value with width-aware line breaking
fn pretty_print_impl(
    val: Value,
    symbols: Option<&crate::symbol::SymbolTable>,
    gen: Generation,
    indent: usize,
    remaining_width: usize,
    depth: usize,
) -> String {
    // Depth limit
    if depth > 10 {
        return "...".to_string();
    }

    // Get flat representation
    let flat = flat_repr(val, symbols, gen, depth);

    // If it fits on one line, use it
    if grapheme_count(&flat, gen) <= remaining_width {
        return flat;
    }

    // Otherwise, break across lines based on value type
    let next_indent = indent + 2;
    let next_indent_str = " ".repeat(next_indent);

    // Simple values that can't be broken
    if val.is_nil()
        || val.is_empty_list()
        || val.as_bool().is_some()
        || val.as_int().is_some()
        || val.as_float().is_some()
        || val.as_symbol().is_some()
        || val.is_keyword()
        || val.is_closure()
        || val.as_fiber().is_some()
        || val.as_native_fn().is_some()
    {
        return flat;
    }

    // Strings: can't break, just return flat
    if val.is_string() {
        return flat;
    }

    // Lists: break with first element on same line as (
    if let Some(_cons) = val.as_pair() {
        let mut parts = Vec::new();
        let mut current = val;
        let mut first = true;

        while let Some(pair) = current.as_pair() {
            let part = pretty_print_impl(
                pair.first,
                symbols,
                gen,
                next_indent,
                DEFAULT_WIDTH - next_indent,
                depth + 1,
            );
            if first {
                parts.push(part);
                first = false;
            } else {
                parts.push(format!("{}{}", next_indent_str, part));
            }
            current = pair.rest;
        }

        if !current.is_empty_list() && !current.is_nil() {
            let tail = pretty_print_impl(
                current,
                symbols,
                gen,
                next_indent,
                DEFAULT_WIDTH - next_indent,
                depth + 1,
            );
            parts.push(format!("{}. {}", next_indent_str, tail));
        }

        return format!("({})", parts.join("\n"));
    }

    // @array: break with elements indented
    if let Some(vec) = val.array_mut_read() {
        if vec.is_empty() {
            return "@[]".to_string();
        }
        let mut parts = Vec::new();
        for v in vec.iter() {
            let part = pretty_print_impl(
                *v,
                symbols,
                gen,
                next_indent,
                DEFAULT_WIDTH - next_indent,
                depth + 1,
            );
            parts.push(format!("{}{}", next_indent_str, part));
        }
        return format!("@[\n{}]", parts.join("\n"));
    }

    // @struct: break with key-value pairs indented
    if let Some(table) = val.struct_mut_read() {
        if table.is_empty() {
            return "@{}".to_string();
        }
        let mut parts = Vec::new();
        for (k, v) in table.iter() {
            let v_str = pretty_print_impl(
                *v,
                symbols,
                gen,
                next_indent,
                DEFAULT_WIDTH - next_indent,
                depth + 1,
            );
            parts.push(format!(
                "{}{} {}",
                next_indent_str,
                crate::value::types::TableKeyDisplay(k, symbols),
                v_str
            ));
        }
        return format!("@{{\n{}}}", parts.join("\n"));
    }

    // struct: break with key-value pairs indented
    if let Some(struct_map) = val.as_struct() {
        if struct_map.is_empty() {
            return "{}".to_string();
        }
        let mut parts = Vec::new();
        for (k, v) in struct_map.iter() {
            let v_str = pretty_print_impl(
                *v,
                symbols,
                gen,
                next_indent,
                DEFAULT_WIDTH - next_indent,
                depth + 1,
            );
            parts.push(format!(
                "{}{} {}",
                next_indent_str,
                crate::value::types::TableKeyDisplay(k, symbols),
                v_str
            ));
        }
        return format!("{{\n{}}}", parts.join("\n"));
    }

    // Fallback
    flat
}

/// The text `pp` prints for `val`, its strings measured under `gen`.
fn render(val: Value, symbols: Option<&crate::symbol::SymbolTable>, gen: Generation) -> String {
    pretty_print_impl(val, symbols, gen, 0, DEFAULT_WIDTH, 0)
}

/// (pp value) — Pretty-print a value with indentation, returns the value
pub(crate) fn prim_pp(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let symbols = unsafe { ctx.vm().symbols_ptr.as_ref() };
    println!("{}", render(args[0], symbols, ctx.unicode_generation()));
    (SIG_OK, args[0])
}

/// (describe value) — Return a string describing a value's type and content
pub(crate) fn prim_describe(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let val = args[0];

    if val.is_nil() {
        return (SIG_OK, ctx.string("<nil>"));
    }

    if val.is_empty_list() {
        return (SIG_OK, ctx.string("<list (0 elements)>"));
    }

    if let Some(b) = val.as_bool() {
        return (SIG_OK, ctx.string(format!("<boolean {}>", b)));
    }

    if let Some(n) = val.as_int() {
        return (SIG_OK, ctx.string(format!("<integer {}>", n)));
    }

    if let Some(n) = val.as_float() {
        return (SIG_OK, ctx.string(format!("<float {}>", n)));
    }

    let gen = ctx.unicode_generation();
    if let Some(r) = val.with_string(|s| {
        let count = grapheme_count(s, gen);
        ctx.string(format!(
            "<string {} ({} graphemes)>",
            quoted(s, 20, gen),
            count
        ))
    }) {
        return (SIG_OK, r);
    }

    if let Some(buf) = val.string_mut_read() {
        let display = quoted(&String::from_utf8_lossy(&buf), 20, gen);
        return (
            SIG_OK,
            ctx.string(format!("<@string {} ({} bytes)>", display, buf.len())),
        );
    }

    if val.as_symbol().is_some() {
        let symbols = unsafe { ctx.vm().symbols_ptr.as_ref() };
        return (
            SIG_OK,
            ctx.string(format!("<symbol {}>", val.display_with(symbols))),
        );
    }

    if let Some(name) = ctx.keyword_spelling(val) {
        return (SIG_OK, ctx.string(format!("<keyword :{}>", name)));
    }

    // Count list elements
    if let Some(_cons) = val.as_pair() {
        let mut count = 0;
        let mut current = val;
        while let Some(pair) = current.as_pair() {
            count += 1;
            current = pair.rest;
        }
        return (SIG_OK, ctx.string(format!("<list ({} elements)>", count)));
    }

    // Immutable array
    if let Some(elems) = val.as_array() {
        return (
            SIG_OK,
            ctx.string(format!("<array ({} elements)>", elems.len())),
        );
    }

    // Mutable array
    if let Some(vec) = val.array_mut_read() {
        return (
            SIG_OK,
            ctx.string(format!("<@array ({} elements)>", vec.len())),
        );
    }

    // Immutable struct
    if let Some(struct_map) = val.as_struct() {
        return (
            SIG_OK,
            ctx.string(format!("<struct ({} entries)>", struct_map.len())),
        );
    }

    // Mutable struct
    if let Some(table) = val.struct_mut_read() {
        return (
            SIG_OK,
            ctx.string(format!("<@struct ({} entries)>", table.len())),
        );
    }

    // Immutable set
    if let Some(set) = val.as_set() {
        return (
            SIG_OK,
            ctx.string(format!("<set ({} elements)>", set.len())),
        );
    }

    // Mutable set
    if let Some(set) = val.set_mut_read() {
        return (
            SIG_OK,
            ctx.string(format!("<@set ({} elements)>", set.len())),
        );
    }

    // Immutable bytes
    if let Some(bytes) = val.as_bytes() {
        return (
            SIG_OK,
            ctx.string(format!("<bytes ({} bytes)>", bytes.len())),
        );
    }

    // Mutable bytes
    if let Some(bytes) = val.bytes_mut_read() {
        return (
            SIG_OK,
            ctx.string(format!("<@bytes ({} bytes)>", bytes.len())),
        );
    }

    // Closure
    if let Some(closure) = val.as_closure() {
        let arity_str = match closure.template.arity() {
            Arity::Exact(n) => format!("{}", n),
            Arity::AtLeast(n) => format!("{} or more", n),
            Arity::Range(min, max) => format!("{}-{}", min, max),
        };
        return (
            SIG_OK,
            ctx.string(format!("<closure (arity {})>", arity_str)),
        );
    }

    // Box
    if val.is_lbox() {
        return (SIG_OK, ctx.string("<cell>"));
    }

    // Fiber
    if val.as_fiber().is_some() {
        return (SIG_OK, ctx.string("<fiber>"));
    }

    // Default
    (SIG_OK, ctx.string("<unknown>"))
}

primitive! {
    "pp" => prim_pp {
        signal: Signal::ambient(),
        arity: Arity::Exact(1),
        doc: "Pretty-print a value with indentation. Returns the value. A line holds 80 graphemes, and a string longer than 60 graphemes shows its first 60, then `...`.",
        params: &["value"],
        category: "io",
        example: "(pp (list 1 2 (list 3 4)))",
        effect: RegionEffect::PassThrough,
    }
    "describe" => prim_describe {
        arity: Arity::Exact(1),
        doc: "Return a string describing a value's type and content. A string shows its first 20 graphemes, then `...`, and counts its graphemes. An @string shows the same preview and counts its bytes.",
        params: &["value"],
        category: "io",
        example: "(describe (list 1 2 3)) #=> \"<list (3 elements)>\"",
        effect: RegionEffect::Fresh,
    }
}

#[cfg(test)]
mod tests;
