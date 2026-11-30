// audited: 2026-11-30
//! The forward reads in one body: each read inside a function, in a form before the body's first def of the name.
//!
//! docs/epochs/bodies.md

use super::scan::{form_reads, Read};
use super::{def_of, flat};
use crate::syntax::Syntax;

/// The forward reads in the body whose forms are `forms`, form by form.
pub(super) fn forward(forms: &[Syntax]) -> Vec<Read<'_>> {
    let forms = flat(forms);
    // Where each name's first def stands.
    let mut first_def: Vec<(&str, usize)> = Vec::new();
    for (k, form) in forms.iter().enumerate() {
        for name in def_of(form)
            .and_then(|d| d.names().ok())
            .unwrap_or_default()
        {
            if !first_def.iter().any(|(n, _)| *n == name) {
                first_def.push((name, k));
            }
        }
    }
    let calls: Vec<&str> = first_def.iter().map(|(n, _)| *n).collect();
    let mut out = Vec::new();
    for (i, form) in forms.iter().enumerate() {
        let later: Vec<&str> = first_def
            .iter()
            .filter(|(_, j)| *j > i)
            .map(|(n, _)| *n)
            .collect();
        out.extend(
            form_reads(form, &later, &calls)
                .into_iter()
                .filter(|read| read.in_lambda),
        );
    }
    out
}
