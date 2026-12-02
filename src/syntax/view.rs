// audited: 2026-12-01
//! One level of a syntax node as data: what `syntax/e` answers, what `match` reads a node as, and each step of `to_value`.
//!
//! docs/macros/syntax.md
//! docs/impl/syntax.md

use crate::error::LResult;
use std::collections::{BTreeMap, BTreeSet};

use super::convert::call_head;
use super::{Syntax, SyntaxKind};
use crate::primitives::ctx::{Alloc, NativeCtx};
use crate::primitives::sets::freeze_value;
use crate::symbol::SymbolTable;
use crate::value::{TableKey, Value};

/// How a view holds a child node: a copy in the ctx's region, or a header
/// over a tree that region already holds.
pub(crate) type WrapChild = fn(&Alloc<'_>, Syntax) -> Value;

impl Syntax {
    /// This node one level deep, as data, holding each child as `wrap` makes
    /// it: what [`level`](Self::level) answers.
    pub(crate) fn view(
        &self,
        symbols: &mut SymbolTable,
        ctx: &mut NativeCtx,
        wrap: WrapChild,
    ) -> LResult<Value> {
        self.level(symbols, ctx, |node, _, ctx| Ok(wrap(ctx, node)))
    }

    /// This node one level deep, as data, each child the value `child` makes
    /// of it. Every heap value is born in the ctx's region.
    ///
    /// An atom answers its value, as [`to_value`](Self::to_value) does. A
    /// list, array, struct or set answers the collection `read` gives for it.
    /// A bytes literal or a quoting form answers the list `(head child…)`.
    /// A struct key is data, and a repeated key keeps its last value, as the
    /// running struct does. A set member is frozen as `set` freezes it.
    pub(super) fn level<'c, F>(
        &self,
        symbols: &mut SymbolTable,
        ctx: &mut NativeCtx<'c>,
        mut child: F,
    ) -> LResult<Value>
    where
        F: FnMut(Syntax, &mut SymbolTable, &mut NativeCtx<'c>) -> LResult<Value>,
    {
        let kind = &self.kind;
        let items = kind.children();
        match kind {
            SyntaxKind::Struct(_) => {
                let entries = struct_entries(items, symbols, ctx, &mut child)?;
                return Ok(ctx.struct_from(entries));
            }
            SyntaxKind::StructMut(_) => {
                let entries = struct_entries(items, symbols, ctx, &mut child)?;
                return Ok(ctx.struct_mut_from(entries));
            }
            _ if kind.fixed_children() == Some(0) => return self.to_value(symbols, ctx),
            _ => {}
        }
        let head = match kind {
            SyntaxKind::Bytes(_) | SyntaxKind::BytesMut(_) => call_head(kind),
            _ => kind.quoting_name(),
        };
        let mut values = Vec::with_capacity(items.len() + 1);
        values.extend(head.map(|name| Value::symbol(symbols.intern(name))));
        for item in items {
            values.push(child(*item, symbols, ctx)?);
        }
        Ok(match kind {
            SyntaxKind::Array(_) => ctx.array(values),
            SyntaxKind::ArrayMut(_) => ctx.array_mut(values),
            SyntaxKind::Set(_) => {
                let members = frozen(values, ctx);
                ctx.set(members)
            }
            SyntaxKind::SetMut(_) => {
                let members = frozen(values, ctx);
                ctx.set_mut(members)
            }
            // A list, or the call a bytes literal or a quoting form writes.
            _ => ctx.list(values),
        })
    }
}

/// A set's members, each frozen as `set` freezes it.
fn frozen(values: Vec<Value>, ctx: &mut Alloc) -> BTreeSet<Value> {
    values.into_iter().map(|v| freeze_value(v, ctx)).collect()
}

/// A struct literal's entries: each key as data, each value as `child` makes
/// it.
fn struct_entries<'c, F>(
    items: &[Syntax],
    symbols: &mut SymbolTable,
    ctx: &mut NativeCtx<'c>,
    child: &mut F,
) -> LResult<BTreeMap<TableKey, Value>>
where
    F: FnMut(Syntax, &mut SymbolTable, &mut NativeCtx<'c>) -> LResult<Value>,
{
    if !items.len().is_multiple_of(2) {
        return Err(items[0].span.compile_err(format!(
            "a struct literal holds {} forms, which is no set of key-value pairs",
            items.len()
        )));
    }
    let mut entries = BTreeMap::new();
    for pair in items.chunks(2) {
        let key = pair[0].to_value(symbols, ctx)?;
        let key = TableKey::from_value(&key).ok_or_else(|| {
            pair[0].span.compile_err(format!(
                "a struct key must be an immutable value other than a float, got {}",
                key.type_name()
            ))
        })?;
        entries.insert(key, child(pair[1], symbols, ctx)?);
    }
    Ok(entries)
}
