// audited: 2026-12-01
//! How an `LError` renders: its message, its description, its source context, and its conversions.
//!
//! src/error/overview.md

use super::{ErrorKind, LError};
use std::error::Error as StdError;
use std::fmt;

impl LError {
    /// Get a human-readable description
    pub fn description(&self) -> String {
        match &self.kind {
            ErrorKind::TypeMismatch { expected, got } => {
                format!("Type error: expected {}, got {}", expected, got)
            }
            ErrorKind::UndefinedVariable { name, suggestions } => {
                if suggestions.is_empty() {
                    format!("undefined variable: {}", name)
                } else {
                    format!(
                        "undefined variable: {} (did you mean: {}?)",
                        name,
                        suggestions.join(", ")
                    )
                }
            }
            ErrorKind::ArityMismatch { expected, got } => {
                format!(
                    "Argument error: expected {} argument{}, got {}",
                    expected,
                    if *expected == 1 { "" } else { "s" },
                    got
                )
            }
            ErrorKind::ArityAtLeast { minimum, got } => {
                format!(
                    "Argument error: expected at least {} argument{}, got {}",
                    minimum,
                    if *minimum == 1 { "" } else { "s" },
                    got
                )
            }
            ErrorKind::ArityRange { min, max, got } => {
                format!(
                    "Argument error: expected {}-{} arguments, got {}",
                    min, max, got
                )
            }
            ErrorKind::IndexOutOfBounds { index, length } => {
                format!(
                    "Index error: index {} out of bounds for length {}",
                    index, length
                )
            }
            ErrorKind::DivisionByZero => "Arithmetic error: division by zero".to_string(),
            ErrorKind::NumericOverflow { operation } => {
                format!("Arithmetic error: overflow in {}", operation)
            }
            ErrorKind::InvalidNumericOperation { operation, reason } => {
                format!("Arithmetic error in {}: {}", operation, reason)
            }
            ErrorKind::FFIError { operation, message } => {
                format!("FFI error in {}: {}", operation, message)
            }
            ErrorKind::LibraryNotFound { path } => {
                format!("Library not found: {}", path)
            }
            ErrorKind::SymbolNotFound { library, symbol } => {
                format!("Symbol '{}' not found in library '{}'", symbol, library)
            }
            ErrorKind::FFITypeError { ctype, message } => {
                format!("FFI type error for {}: {}", ctype, message)
            }
            ErrorKind::SyntaxError { message, line } => match line {
                Some(l) => format!("Syntax error at line {}: {}", l, message),
                None => format!("Syntax error: {}", message),
            },
            ErrorKind::CompileError { message } => format!("Compile error: {}", message),
            ErrorKind::MacroError { message } => format!("Macro error: {}", message),
            ErrorKind::PatternError { message } => format!("Pattern error: {}", message),
            ErrorKind::SignalMismatch {
                function,
                required_mask,
                actual_mask,
            } => {
                format!(
                    "function {} restricted to {} but body may emit {}",
                    function, required_mask, actual_mask
                )
            }
            ErrorKind::UnterminatedForm { form, detail } => {
                format!("unterminated {} ({})", form, detail)
            }
            ErrorKind::MisplacedDef { form, place } => format!(
                "a {} binds only directly in a body, and this one stands in {}",
                form, place
            ),
            ErrorKind::ReadBeforeInit { name } => {
                format!("'{}' referenced before its initialization", name)
            }
            ErrorKind::MixedMutability { name, first } => format!(
                "'{}' is defined both mutable and immutable in one scope (first at {})",
                name, first
            ),
            ErrorKind::RuntimeError { message } => format!("Runtime error: {}", message),
            ErrorKind::ExecutionError { message } => format!("Execution error: {}", message),
            ErrorKind::UncaughtException { message } => {
                format!("Uncaught exception: {}", message)
            }
            ErrorKind::FileNotFound { path } => format!("File not found: {}", path),
            ErrorKind::FileReadError { path, reason } => {
                format!("Failed to read file {}: {}", path, reason)
            }
            ErrorKind::ArgumentError { message } => format!("Argument error: {}", message),
            ErrorKind::Generic { message } => format!("Error: {}", message),
        }
    }
}

impl LError {
    /// What is wrong, with no label and no location: the `:message` of the
    /// value a program catches (src/error/overview.md). A kind whose
    /// description adds no label answers its description.
    pub fn message(&self) -> String {
        match &self.kind {
            ErrorKind::SyntaxError { message, .. }
            | ErrorKind::CompileError { message }
            | ErrorKind::MacroError { message }
            | ErrorKind::PatternError { message }
            | ErrorKind::RuntimeError { message }
            | ErrorKind::ExecutionError { message }
            | ErrorKind::UncaughtException { message }
            | ErrorKind::ArgumentError { message }
            | ErrorKind::Generic { message } => message.clone(),
            _ => self.description(),
        }
    }

    /// Format this error with source context (carets).
    ///
    /// When the location points to a readable file, shows the source
    /// line with a `^` caret. This is the rich display used by the CLI;
    /// the `Display` impl is a simpler fallback that doesn't do I/O.
    pub fn format_with_source(&self) -> String {
        let mut out = String::new();
        if let Some(ref loc) = self.location {
            out.push_str(&format!("  at {}\n", loc));
            if let Some(source) = crate::error::formatting::load_source_for_loc(loc) {
                let ctx = crate::error::formatting::format_source_context(&source, loc);
                if !ctx.is_empty() {
                    out.push_str(&ctx);
                }
            }
        }
        out.push_str(&format!("✗ {}", self.description()));
        out
    }
}

impl fmt::Display for LError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(ref loc) = self.location {
            writeln!(f, "  at {}", loc)?;
        }
        write!(f, "✗ {}", self.description())
    }
}

impl StdError for LError {}

// No conversion runs the other way: an `LError` turned into text loses its
// kind and its location, so a caller that wants text asks for it by name.
impl From<String> for LError {
    fn from(msg: String) -> Self {
        LError::new(ErrorKind::Generic { message: msg })
    }
}

impl From<&str> for LError {
    fn from(msg: &str) -> Self {
        LError::new(ErrorKind::Generic {
            message: msg.to_string(),
        })
    }
}
