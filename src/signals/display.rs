// audited: 2026-12-01
//! How a `Signal` prints: the parameters it passes on, then each bit it carries by name.
//!
//! docs/signals/protocol.md

use super::registry::format_bits;
use super::Signal;
use std::fmt;

/// `silent` for a silent signal. Otherwise `polymorphic(0,2)` when it passes
/// on parameters, then its bits as `format_bits` names them, which names a bit
/// the registry does not carry by its mask.
impl fmt::Display for Signal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_silent() {
            return write!(f, "silent");
        }
        let mut parts = Vec::new();
        if self.propagates != 0 {
            let indices: Vec<_> = self.propagated_params().map(|i| i.to_string()).collect();
            parts.push(format!("polymorphic({})", indices.join(",")));
        }
        if !self.bits.is_empty() {
            parts.push(format_bits(self.bits));
        }
        write!(f, "{}", parts.join(" "))
    }
}
