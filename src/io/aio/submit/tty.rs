//! audited: 2026-12-05
//! `TtyReset`: put back a terminal's modes, and throw away the bytes reads on the port took past their answers.
//!
//! docs/io/tty.md
//! docs/impl/io/bytes.md

use super::*;

impl AsyncBackendInner {
    /// Answer `TtyReset` inside the submit call. `TCSAFLUSH` throws away the
    /// kernel's unread input, and this throws away what the port's reads
    /// already took from it: the port's remainder, or on stdin the worker's.
    /// A port that kept no modes keeps its bytes too.
    pub(super) fn reset_tty(&mut self, port: &Port) -> SubmissionId {
        let id = self.mint_id();
        let mut birth = crate::io::Birthplace::on(self.origin_heap);
        let result = match port.tty_reset() {
            Ok(restored) => {
                if restored {
                    match PortKey::from_port(port) {
                        PortKey::Stdin => {
                            if let Some(ref st) = self.stdin_thread {
                                st.discard();
                            }
                        }
                        key => {
                            self.fd_states.remove(&key);
                        }
                    }
                }
                Ok(Value::NIL)
            }
            Err(e) => {
                let msg = crate::port::tty::refusal("port/tty-reset", &e);
                Err(birth.error("io-error", msg))
            }
        };
        self.completions
            .push_back(Completion::new(id, birth, result));
        id
    }
}
