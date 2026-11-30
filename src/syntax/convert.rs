// audited: 2026-11-30
//! Conversion between Syntax and Value: source as data, a quote's constant, and macro results read back as syntax.
//!
//! docs/syntax.md
//! docs/impl/syntax.md
//! docs/impl/region/model.md
//!
//! `tests/lang/datum.lisp` and `tests/lang/syntax-roundtrip.lisp` pin the
//! round trip.

use super::{Span, Syntax, SyntaxArena, SyntaxKind};
use crate::primitives::ctx::NativeCtx;
use crate::symbol::SymbolTable;
use crate::value::region_slice::RegionSlice;
use crate::value::{TableKey, Value};

/// Check if a Syntax tree contains any SyntaxLiteral nodes. `from_value`
/// asserts that a syntax object a transformer answers holds none, because
/// quasiquote builds no syntax literal inside one.
pub(crate) fn contains_syntax_literal(s: &Syntax) -> bool {
    match &s.kind {
        SyntaxKind::SyntaxLiteral(_) => true,
        other => other.children().iter().any(contains_syntax_literal),
    }
}

#[cfg(test)]
thread_local! {
    /// The nodes [`learn_keywords`] has visited on this thread, which a test
    /// reads to count the walks an expansion makes.
    pub(crate) static LEARN_VISITS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Record every keyword spelling in `syntax` into the instance memo — the
/// keyword analogue of interning identifiers. The expander calls it on each
/// tree it enters, because macro arguments and quasiquote templates round-trip
/// keywords as bare hashes, so their spellings must be learned first. The
/// analyzer calls it as a pre-pass (docs/impl/symbol.md). Idempotent; the memo
/// dedups.
pub(crate) fn learn_keywords(syntax: &Syntax, symbols: &mut SymbolTable) {
    #[cfg(test)]
    LEARN_VISITS.with(|visits| visits.set(visits.get() + 1));
    match &syntax.kind {
        SyntaxKind::Keyword(name) => {
            symbols.keyword(name);
        }
        // A syntax literal reports no children to the shared walk, but its
        // captured node can hold keywords, so it is named here.
        SyntaxKind::SyntaxLiteral(inner) => learn_keywords(inner, symbols),
        other => {
            for item in other.children() {
                learn_keywords(item, symbols);
            }
        }
    }
}

/// The head of the call a quote writes for `kind`, or `None` for a kind a
/// quote keeps: a quoted struct, set or bytes literal is the list
/// `(head child…)` (docs/syntax.md). A quasiquote template takes the same call.
pub(crate) fn call_head(kind: &SyntaxKind) -> Option<&'static str> {
    match kind {
        SyntaxKind::Struct(_) => Some("struct"),
        SyntaxKind::StructMut(_) => Some("@struct"),
        SyntaxKind::Set(_) => Some("set"),
        SyntaxKind::SetMut(_) => Some("@set"),
        SyntaxKind::Bytes(_) => Some("bytes"),
        SyntaxKind::BytesMut(_) => Some("@bytes"),
        _ => None,
    }
}

impl SyntaxKind {
    /// The symbol that heads the list this quoting form becomes as data, or
    /// `None` for any other kind: `'x` is `(quote x)`, and `;x` is
    /// `(splice x)`.
    pub(crate) fn quoting_name(&self) -> Option<&'static str> {
        match self {
            SyntaxKind::Quote(_) => Some("quote"),
            SyntaxKind::Quasiquote(_) => Some("quasiquote"),
            SyntaxKind::Unquote(_) => Some("unquote"),
            SyntaxKind::UnquoteSplicing(_) => Some("unquote-splicing"),
            SyntaxKind::Splice(_) => Some("splice"),
            _ => None,
        }
    }
}

/// The nodes `values` convert to, born in `arena`.
fn nodes_of<'v>(
    arena: &SyntaxArena,
    values: impl IntoIterator<Item = &'v Value>,
    symbols: &SymbolTable,
    span: Span,
) -> Result<RegionSlice<Syntax>, String> {
    let nodes: Vec<Syntax> = values
        .into_iter()
        .map(|v| Syntax::from_value(arena, v, symbols, span))
        .collect::<Result<_, _>>()?;
    Ok(arena.nodes(&nodes))
}

/// A struct's entries as nodes, keys and values taking turns.
fn entry_nodes<'v>(
    arena: &SyntaxArena,
    entries: impl IntoIterator<Item = (&'v TableKey, &'v Value)>,
    symbols: &SymbolTable,
    span: Span,
) -> Result<RegionSlice<Syntax>, String> {
    let mut nodes = Vec::new();
    for (key, value) in entries {
        nodes.push(Syntax::from_value(arena, &key.to_value(), symbols, span)?);
        nodes.push(Syntax::from_value(arena, value, symbols, span)?);
    }
    Ok(arena.nodes(&nodes))
}

/// A bytes value's elements as int nodes.
fn byte_nodes(arena: &SyntaxArena, bytes: &[u8], span: Span) -> RegionSlice<Syntax> {
    let nodes: Vec<Syntax> = bytes
        .iter()
        .map(|b| Syntax::new(SyntaxKind::Int(*b as i64), span))
        .collect();
    arena.nodes(&nodes)
}

impl Syntax {
    /// Convert Syntax to the data `read`, `read-all` and `syntax/->datum`
    /// answer, as an ordinary allocation into the ctx's own region
    /// (docs/syntax.md, docs/impl/region/model.md).
    ///
    /// A literal answers the value it writes, a struct or set included. A
    /// bytes literal answers a call of `bytes`, because its elements are
    /// expressions. A struct key that no struct holds is the error. A
    /// compound takes `Syntax::level` at every depth.
    ///
    /// `ctx` is the allocation capability (docs/impl/region/ctx.md). The whole
    /// tree lands in the ctx's region, reclaimed at the caller's
    /// `decref_point`.
    pub fn to_value(
        &self,
        symbols: &mut SymbolTable,
        ctx: &mut NativeCtx,
    ) -> Result<Value, String> {
        Ok(match &self.kind {
            SyntaxKind::Nil => Value::NIL,
            SyntaxKind::Bool(b) => Value::bool(*b),
            SyntaxKind::Int(n) => Value::int(*n),
            SyntaxKind::Float(n) => Value::float(*n),
            SyntaxKind::Symbol(s) => Value::symbol(symbols.intern(s)),
            SyntaxKind::Keyword(s) => {
                // A learning site: read-time keyword data records its spelling
                // as the analyzer does for compiled source.
                symbols.keyword(s);
                Value::keyword(s)
            }
            SyntaxKind::String(s) => ctx.string(s),
            SyntaxKind::StringMut(s) => ctx.string_mut(s.as_bytes().to_vec()),
            // A hygiene-bearing template symbol. Materialize a fresh syntax object
            // (ordinary allocation into the ctx's region) wrapping the carried
            // `Syntax` — processed by from_value() after VM evaluation.
            SyntaxKind::SyntaxLiteral(s) => ctx.syntax(**s),
            _ => {
                return self.level(symbols, ctx, |node, symbols, ctx| {
                    node.to_value(symbols, ctx)
                })
            }
        })
    }

    /// Convert Syntax to a `ConstTemplate` — the allocation-free compile-time
    /// form of a quoted datum: plain recursive data that
    /// `MaterializeConst` materializes fresh into a reclaimable region each
    /// execution (docs/impl/region/model.md).
    /// A quote differs from [`to_value`](Self::to_value) at a struct, set or
    /// bytes literal, which it writes as a call: a quoted `{:a 1}` becomes the
    /// list template `(struct :a 1)` (docs/syntax.md).
    ///
    /// A hygiene-bearing `SyntaxLiteral` (always a symbol) becomes a
    /// `ConstTemplate::SyntaxSymbol` carrying its scope set verbatim, so it too
    /// materializes ordinarily with hygiene intact.
    ///
    /// Symbols are carried by name, and intern into the executing instance's
    /// table when the template materializes. So this needs no `SymbolTable`.
    pub fn to_const_template(&self) -> crate::value::ConstTemplate {
        use crate::value::ConstTemplate as T;
        // A cons-list template `(e1 e2 … en)` ending in the empty list.
        fn list_template(items: Vec<T>) -> T {
            items.into_iter().rev().fold(T::EmptyList, |acc, item| {
                T::Pair(Box::new(item), Box::new(acc))
            })
        }
        let children = || self.kind.children().iter().map(Syntax::to_const_template);
        // A struct, set or bytes literal, or a quoting form: the list
        // template of the call it writes.
        if let Some(head) = call_head(&self.kind).or_else(|| self.kind.quoting_name()) {
            let mut items = vec![T::Symbol(head.to_string())];
            items.extend(children());
            return list_template(items);
        }
        match &self.kind {
            SyntaxKind::Nil => T::Nil,
            SyntaxKind::Bool(b) => T::Bool(*b),
            SyntaxKind::Int(n) => T::Int(*n),
            SyntaxKind::Float(n) => T::Float(*n),
            SyntaxKind::Symbol(s) => T::Symbol(s.to_string()),
            SyntaxKind::Keyword(s) => T::Keyword(s.to_string()),
            SyntaxKind::String(s) => T::String(s.to_string()),
            SyntaxKind::StringMut(s) => T::StringMut(s.to_string()),
            SyntaxKind::List(_) => list_template(children().collect()),
            SyntaxKind::Array(_) => T::Array(children().collect()),
            SyntaxKind::ArrayMut(_) => T::ArrayMut(children().collect()),
            // A hygiene-bearing macro-template symbol (always a `Symbol`,
            // produced by quasiquote): carry its scope set verbatim into a
            // `SyntaxSymbol` template so it materializes as an ordinary
            // allocation with hygiene intact (docs/impl/region/model.md).
            SyntaxKind::SyntaxLiteral(s) => {
                if let SyntaxKind::Symbol(name) = &s.kind {
                    T::SyntaxSymbol {
                        name: name.to_string(),
                        scopes: s.scopes().to_vec(),
                        span: s.span,
                        scope_exempt: s.scope_exempt,
                    }
                } else {
                    unreachable!(
                        "to_const_template: non-symbol SyntaxLiteral cannot arise (quasiquote only wraps symbols)"
                    )
                }
            }
            _ => unreachable!("a kind with a call head or a quoting name returned above"),
        }
    }

    /// Convert runtime Value to Syntax, born in `arena`.
    /// Used for analyzing macro results.
    /// A syntax object comes back as a copy in `arena`, with the scopes of the
    /// original Syntax. The passed `span` is ignored in this case; the syntax
    /// object carries its own (more accurate) span.
    pub fn from_value(
        arena: &SyntaxArena,
        value: &Value,
        symbols: &SymbolTable,
        span: Span,
    ) -> Result<Syntax, String> {
        // Syntax objects pass through directly, preserving scopes, because the
        // post-expansion hygiene FLIP (flip_scope_recursive) relies on them
        // arriving intact. Argument-origin nodes carry their use-site scopes
        // plus the pre-stamped intro scope, which the flip removes.
        // Template-origin nodes carry definition-site scopes only, and the flip
        // adds the intro scope. Nodes from `syntax/<-datum` carry their own
        // scope_exempt flag and dodge the flip — do NOT blanket-exempt here:
        // blanket-exempting disables hygiene entirely by shielding every
        // identifier from the intro scope.
        if let Some(embedded) = value.as_syntax() {
            // COPY, do not share: the value's tree lives in the value's own
            // region, and the macro-scope reclaim frees that region as soon as
            // this conversion returns. The copy lands in `arena`, which
            // outlives the expansion.
            let s = embedded.copy_into(arena);
            // `copy_into` copies a syntax literal's node as well, so none
            // could dangle. The expander builds no syntax literal inside a
            // syntax object, and the assertion keeps it that way.
            debug_assert!(
                !contains_syntax_literal(&s),
                "from_value: a syntax object holds a syntax literal"
            );
            return Ok(s);
        }
        let kind = if value.is_nil() {
            SyntaxKind::Nil
        } else if let Some(b) = value.as_bool() {
            SyntaxKind::Bool(b)
        } else if let Some(n) = value.as_int() {
            SyntaxKind::Int(n)
        } else if let Some(n) = value.as_float() {
            SyntaxKind::Float(n)
        } else if let Some(id) = value.as_symbol() {
            let name = symbols.name(id).ok_or("Unknown symbol")?;
            SyntaxKind::Symbol(arena.text(name))
        } else if let Some(hash) = value.keyword_hash() {
            let name = crate::value::keyword::resolve_keyword_name(Some(symbols), hash)
                .ok_or_else(|| format!("Unknown keyword {:#x}", hash))?;
            SyntaxKind::Keyword(arena.text(name))
        } else if let Some(s) = value.with_string(|s| arena.text(s)) {
            SyntaxKind::String(s)
        } else if let Some(bytes) = value.string_mut_read() {
            let s = std::str::from_utf8(&bytes)
                .map_err(|_| "Cannot convert non-UTF-8 @string to Syntax")?;
            SyntaxKind::StringMut(arena.text(s))
        } else if value.is_empty_list() {
            SyntaxKind::List(arena.nodes(&[]))
        } else if value.as_pair().is_some() {
            let items = value.list_to_vec().map_err(|e| e.to_string())?;
            SyntaxKind::list(nodes_of(arena, &items, symbols, span)?)
        } else if let Some(elems) = value.as_array() {
            SyntaxKind::Array(nodes_of(arena, elems.iter(), symbols, span)?)
        } else if let Some(elems) = value.array_mut_read() {
            SyntaxKind::ArrayMut(nodes_of(arena, elems.iter(), symbols, span)?)
        } else if let Some(data) = value.as_bytes() {
            SyntaxKind::Bytes(byte_nodes(arena, data, span))
        } else if let Some(bytes) = value.bytes_mut_read() {
            SyntaxKind::BytesMut(byte_nodes(arena, &bytes, span))
        } else if let Some(elems) = value.as_set() {
            SyntaxKind::Set(nodes_of(arena, elems.iter(), symbols, span)?)
        } else if let Some(items) = value.set_mut_read() {
            SyntaxKind::SetMut(nodes_of(arena, items.iter(), symbols, span)?)
        } else if let Some(struct_ref) = value.as_struct() {
            let entries = struct_ref.iter().map(|(k, v)| (k, v));
            SyntaxKind::Struct(entry_nodes(arena, entries, symbols, span)?)
        } else if let Some(items) = value.struct_mut_read() {
            SyntaxKind::StructMut(entry_nodes(arena, items.iter(), symbols, span)?)
        } else {
            return Err(format!("Cannot convert {:?} to Syntax", value));
        };
        Ok(Syntax::new(kind, span))
    }
}
