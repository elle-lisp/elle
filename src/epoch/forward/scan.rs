// audited: 2026-11-30
//! Where a form reads a name, as the epoch 18 rule asks it: directly, or inside a function, under the scope epoch 17 gave.
//!
//! docs/epochs/bodies.md
//! docs/bindings.md
//!
//! Up to epoch 17 a body binds every name its defs bind before any form runs.
//! In a body the scan enters, a direct read before the body's first def of a
//! name reads past it, and a read inside a function finds the body's own
//! binding. So the scan tracks two sets of names: the ones a read at this
//! point finds, and the ones a read inside a function opened here finds.

use super::{def_of, flat, special};
use crate::epoch::placement::reads::{bound, names_read, without};
use crate::syntax::{Span, Syntax, SyntaxKind};

/// A read of a name the scan looks for.
pub(super) struct Read<'t> {
    pub name: &'t str,
    pub at: Span,
    /// Whether the read stands inside a function the scanned form holds.
    pub in_lambda: bool,
}

/// The reads of `names` in `node`, a form that stands directly in a body whose
/// defs bind `calls`. A def's own name is not a read; its value is.
pub(super) fn form_reads<'t>(
    node: &'t Syntax,
    names: &[&'t str],
    calls: &[&'t str],
) -> Vec<Read<'t>> {
    let mut scan = Scan::default();
    let live = Live {
        here: names.to_vec(),
        in_lambda: names.to_vec(),
        lambda: false,
        calls: calls.to_vec(),
    };
    match def_of(node) {
        Some(def) => scan.node(&def.items[2], &live),
        None => scan.node(node, &live),
    }
    scan.reads
}

/// What a read at one point of the scan finds.
#[derive(Clone)]
struct Live<'t> {
    /// The names a read here finds.
    here: Vec<&'t str>,
    /// The names a read inside a function opened here finds.
    in_lambda: Vec<&'t str>,
    /// Whether this point stands inside a function.
    lambda: bool,
    /// The names a def binds in a body around this point. A list headed by one
    /// of them is a call, since a def binds no macro.
    calls: Vec<&'t str>,
}

impl<'t> Live<'t> {
    fn none(&self) -> bool {
        self.here.is_empty() && self.in_lambda.is_empty()
    }

    /// The same point with `hidden` bound again.
    fn without(&self, hidden: &[&str]) -> Self {
        Live {
            here: without(&self.here, hidden),
            in_lambda: without(&self.in_lambda, hidden),
            ..self.clone()
        }
    }

    /// Whether a list whose head is `head` is a call of a def's binding.
    fn calls(&self, head: &str) -> bool {
        self.calls.iter().any(|n| names_read(head, n))
    }
}

#[derive(Default)]
struct Scan<'t> {
    reads: Vec<Read<'t>>,
}

impl<'t> Scan<'t> {
    fn node(&mut self, node: &'t Syntax, live: &Live<'t>) {
        if live.none() {
            return;
        }
        match &node.kind {
            SyntaxKind::Symbol(s) => {
                if let Some(name) = live.here.iter().find(|n| names_read(s.as_str(), n)) {
                    self.reads.push(Read {
                        name,
                        at: node.span,
                        in_lambda: live.lambda,
                    });
                }
            }
            SyntaxKind::Quote(_) => {}
            // A template is data, but for the forms it unquotes.
            SyntaxKind::Quasiquote(_) => self.template(node, live),
            SyntaxKind::List(items) => self.form(items, live),
            _ => self.all(node.kind.children(), live),
        }
    }

    fn all(&mut self, nodes: &'t [Syntax], live: &Live<'t>) {
        for node in nodes {
            self.node(node, live);
        }
    }

    fn template(&mut self, node: &'t Syntax, live: &Live<'t>) {
        for child in node.kind.children() {
            match child.kind {
                SyntaxKind::Unquote(_) | SyntaxKind::UnquoteSplicing(_) => {
                    self.all(child.kind.children(), live)
                }
                _ => self.template(child, live),
            }
        }
    }

    /// A list. One whose head is no symbol calls the value its head makes. One
    /// whose head names no special form is a call when the head names a def's
    /// binding, and otherwise may be a macro call, which the scan does not
    /// enter.
    fn form(&mut self, items: &'t [Syntax], live: &Live<'t>) {
        let Some(head) = items.first().and_then(Syntax::as_symbol) else {
            return self.all(items, live);
        };
        let Some(form) = special(items) else {
            if live.calls(head) {
                self.all(items, live);
            }
            return;
        };
        match form {
            "quote" => {}
            "fn" if items.len() >= 2 => self.lambda(&items[1], &items[2..], live),
            "def" | "var" if items.len() == 3 => self.node(&items[2], live),
            "let" | "letrec" if items.len() >= 2 => self.bindings(form == "letrec", items, live),
            "block" => self.body(&items[1..], live),
            "parameterize" if items.len() >= 2 => {
                for pair in items[1].kind.children() {
                    self.all(pair.kind.children(), live);
                }
                self.body(&items[2..], live);
            }
            "match" if items.len() >= 2 => self.arms(items, live),
            _ => self.all(&items[1..], live),
        }
    }

    /// A function: its parameters bind their names again, and every read in
    /// its body stands inside a function.
    fn lambda(&mut self, params: &'t Syntax, body: &'t [Syntax], live: &Live<'t>) {
        let hidden = bound(params).unwrap_or_default();
        let names = without(&live.in_lambda, &hidden);
        let inner = Live {
            here: names.clone(),
            in_lambda: names,
            lambda: true,
            calls: live.calls.clone(),
        };
        self.body(body, &inner);
    }

    /// A `let` or `letrec` form. Each pair's value reads past the names its
    /// own and later pairs bind, but a `letrec` binds every name before any
    /// value.
    fn bindings(&mut self, letrec: bool, items: &'t [Syntax], live: &Live<'t>) {
        let Some(pairs) = items[1].as_list_or_tuple() else {
            return self.all(&items[1..], live);
        };
        let mut live = live.clone();
        if letrec {
            for pair in pairs.chunks(2) {
                live = live.without(&bound(&pair[0]).unwrap_or_default());
            }
        }
        for pair in pairs.chunks(2) {
            if let [_, value] = pair {
                self.node(value, &live);
            }
            live = live.without(&bound(&pair[0]).unwrap_or_default());
        }
        self.body(&items[2..], &live);
    }

    /// A `match`: the value and each guard are operands, and each arm is a
    /// body of one form, where the names its pattern binds hide the outer ones.
    fn arms(&mut self, items: &'t [Syntax], live: &Live<'t>) {
        self.node(&items[1], live);
        let mut i = 2;
        while i < items.len() {
            if i + 1 == items.len() {
                self.node(&items[i], live);
                break;
            }
            let arm = live.without(&bound(&items[i]).unwrap_or_default());
            let guarded = i + 3 < items.len() && items[i + 1].is_symbol("when");
            let body = if guarded {
                self.node(&items[i + 2], &arm);
                i + 3
            } else {
                i + 1
            };
            self.body(&items[body..=body], &arm);
            i = body + 1;
        }
    }

    /// A body: a name one of its defs binds is that def's for a read inside a
    /// function, and for a direct read from the def on.
    fn body(&mut self, forms: &'t [Syntax], live: &Live<'t>) {
        let forms = flat(forms);
        let all: Vec<&str> = forms
            .iter()
            .filter_map(|f| def_of(f).and_then(|d| d.names().ok()))
            .flatten()
            .collect();
        let in_lambda = without(&live.in_lambda, &all);
        let mut calls = live.calls.clone();
        calls.extend(&all);
        let mut seen: Vec<&str> = Vec::new();
        for form in forms {
            let here = Live {
                here: without(&live.here, &seen),
                in_lambda: in_lambda.clone(),
                lambda: live.lambda,
                calls: calls.clone(),
            };
            match def_of(form) {
                Some(def) => {
                    self.node(&def.items[2], &here);
                    seen.extend(def.names().unwrap_or_default());
                }
                None => self.node(form, &here),
            }
        }
    }
}
