// audited: 2026-12-01
//! The categorized [`ErrorKind`] enum, each variant with the fields its message needs.
//!
//! src/error/overview.md

use crate::reader::SourceLoc;

/// Categorized error kinds
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorKind {
    // Type errors
    TypeMismatch {
        expected: String,
        got: String,
    },
    UndefinedVariable {
        name: String,
        suggestions: Vec<String>,
    },

    // Arity errors
    ArityMismatch {
        expected: usize,
        got: usize,
    },
    ArityAtLeast {
        minimum: usize,
        got: usize,
    },
    ArityRange {
        min: usize,
        max: usize,
        got: usize,
    },
    ArgumentError {
        message: String,
    },

    // Index errors
    IndexOutOfBounds {
        index: isize,
        length: usize,
    },

    // Arithmetic
    DivisionByZero,
    NumericOverflow {
        operation: String,
    },
    InvalidNumericOperation {
        operation: String,
        reason: String,
    },

    // FFI
    FFIError {
        operation: String,
        message: String,
    },
    LibraryNotFound {
        path: String,
    },
    SymbolNotFound {
        library: String,
        symbol: String,
    },
    FFITypeError {
        ctype: String,
        message: String,
    },

    // Compiler
    SyntaxError {
        message: String,
        line: Option<usize>,
    },
    CompileError {
        message: String,
    },
    MacroError {
        message: String,
    },
    PatternError {
        message: String,
    },
    SignalMismatch {
        function: String,
        required_mask: String,
        actual_mask: String,
    },
    /// Input that ends inside a form: the outermost open form's name, such as
    /// `list`, and what would close every open form.
    UnterminatedForm {
        form: String,
        detail: String,
    },
    /// A `def` or `var` that does not stand directly in a body.
    MisplacedDef {
        /// `def` or `var`.
        form: &'static str,
        /// What the form stands in, "the (if ...) form at f.lisp:2:13", or
        /// "no body".
        place: String,
    },
    /// A direct read of a binding whose initializer is still running.
    ReadBeforeInit {
        name: String,
    },
    /// A `def` of a name that an earlier `def` in its scope binds with the
    /// other mutability.
    MixedMutability {
        name: String,
        /// Where the earlier `def`'s name stands.
        first: SourceLoc,
    },

    // Runtime
    RuntimeError {
        message: String,
    },
    ExecutionError {
        message: String,
    },

    // Exception handling
    UncaughtException {
        message: String,
    },

    // IO
    FileNotFound {
        path: String,
    },
    FileReadError {
        path: String,
        reason: String,
    },

    // Fallback
    Generic {
        message: String,
    },
}
