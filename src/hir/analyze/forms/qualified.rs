// audited: 2026-12-01
//! A qualified symbol, `a:b:c`, desugared to the `get` calls it stands for.
//!
//! docs/impl/hir.md
//! docs/impl/symbol.md

use super::*;
use crate::error::LResult;

impl<'a> Analyzer<'a> {
    /// Desugar a qualified symbol like `a:b:c` to nested `get` calls:
    /// `(get (get a :b) :c)`.
    ///
    /// The first segment is resolved as a variable (local or global), and is a
    /// read before initialization where a plain read of it would be one.
    /// Each subsequent segment becomes a keyword argument to `get`, and its
    /// spelling is recorded in the memo, because no keyword token spells it.
    /// All synthesized HIR nodes carry the original symbol's span.
    ///
    /// The `get` binding always resolves to the global primitive,
    /// matching the pattern used for array/struct literal
    /// desugaring (the SyntaxKind::Array/ArrayMut/Struct/StructMut arms in
    /// forms/expr.rs).
    pub(super) fn desugar_qualified_symbol(
        &mut self,
        name: &str,
        span: &Span,
        scopes: &[ScopeId],
    ) -> LResult<Hir> {
        let segments: Vec<&str> = name.split(':').collect();
        // The reader leaves no empty segment, the caller no leading colon, and
        // the name holds a colon, so there are at least two segments.

        // First segment: resolve as variable
        let first = segments[0];
        let found = self
            .lookup(first, scopes)
            .or_else(|| self.lookup(first, &[]));
        let mut result = match found {
            Some(binding) if self.uninitialized_here(binding) => {
                self.collect_error(span.locate(LError::read_before_init(first)));
                return Ok(Hir::error(*span));
            }
            Some(binding) => Hir::silent(HirKind::Var(binding), *span),
            None => {
                let suggestions = self.suggest_similar(first);
                self.collect_error(span.undefined_var_suggest(first, suggestions));
                return Ok(Hir::error(*span));
            }
        };

        // Each subsequent segment: wrap in (get result :segment)
        // Constructs Call nodes directly (not via analyze_call) because
        // get is a primitive with known arity Range(2,3). It may raise, as a
        // direct `(get m :k)` may, so each step carries :error.
        let get_binding = self.resolve_primitive("get");
        self.add_inherent_bits(crate::value::SIG_ERROR);
        for segment in &segments[1..] {
            let get_func = Hir::silent(HirKind::Var(get_binding), *span);
            let key = Hir::silent(HirKind::Keyword(segment.to_string()), *span);
            self.symbols.keyword(segment);
            let call_signal = result.signal.combine(Signal::errors());
            result = Hir::new(
                HirKind::Call {
                    func: Box::new(get_func),
                    args: vec![
                        CallArg {
                            expr: result,
                            spliced: false,
                        },
                        CallArg {
                            expr: key,
                            spliced: false,
                        },
                    ],
                    is_tail: false,
                },
                *span,
                call_signal,
            );
        }

        Ok(result)
    }
}
