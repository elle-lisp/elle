// audited: 2026-12-22
//! The disassembly of a call's operands: the count and region, the moves a call offers, and the lists a tail call carries.
//!
//! docs/impl/bytecode.md

use super::{u16_at, u32_at};

/// A Call's operands at `i`, stepping `i` past them. After the region a Call
/// carries its moves: a count byte, then each move's `Offer::code`
/// (`InstrRef::Call::moves`). The caller has checked the fixed operands.
pub(super) fn call(instructions: &[u8], i: &mut usize) -> String {
    let arg_count = u16_at(instructions, *i);
    let region_id = u32_at(instructions, *i + 2);
    *i += 6;
    let moves = offers(instructions, i);
    format!(" (args={arg_count}, region={region_id}, moves={moves})")
}

/// A TailCall's operands at `i`, stepping `i` past them. After the region: the
/// release channels ([`deferrals`]), the stash slots (a count byte then one u16 each), then the late
/// mints and the moves, each laid out as a Call's moves (`InstrRef::TailCall`).
/// The caller has checked the fixed operands.
pub(super) fn tail_call(instructions: &[u8], i: &mut usize) -> String {
    let at = *i;
    let arg_count = u16_at(instructions, at);
    let region_id = u32_at(instructions, at + 2);
    *i = at + 6;
    let deferrals = deferrals(instructions, i);
    let borrowed = instructions.get(*i).copied().unwrap_or(0) as usize;
    *i += 1 + borrowed * 2;
    let late = offers(instructions, i);
    let moves = offers(instructions, i);
    format!(
        " (args={arg_count}, region={region_id}, {deferrals}, borrowed_args={borrowed}, \
         late_mints={late}, moves={moves})"
    )
}

/// A TailCallArrayMut's operands at `i`, stepping `i` past them: the region,
/// the args array's region, then the two release channels as a TailCall lays
/// them out. The caller has checked the fixed operands.
pub(super) fn tail_call_array(instructions: &[u8], i: &mut usize) -> String {
    let at = *i;
    let region_id = u32_at(instructions, at);
    let args_region = u32_at(instructions, at + 4);
    *i = at + 8;
    let deferrals = deferrals(instructions, i);
    format!(" (region={region_id}, args_region={args_region}, {deferrals})")
}

/// A tail call's release channels at `i`, stepping `i` past them: the
/// adopt-callee flag (1 byte), then the arena slots (a count byte, then one
/// u32 each).
fn deferrals(instructions: &[u8], i: &mut usize) -> String {
    let at = *i;
    let adopt = instructions.get(at).copied().unwrap_or(0);
    let count = instructions.get(at + 1).copied().unwrap_or(0) as usize;
    let end = at + 2 + 4 * count;
    let slots = instructions.get(at + 2..end).unwrap_or_default().chunks(4);
    let slots: Vec<String> = slots.map(|s| u32_at(s, 0).to_string()).collect();
    *i = end;
    format!(
        "defer_callee_release={adopt}, deferred_release_slots=[{}]",
        slots.join(" ")
    )
}

/// A call's offers at `i`, as `[position:slot ...]`, stepping `i` past them.
fn offers(instructions: &[u8], i: &mut usize) -> String {
    let n = instructions.get(*i).copied().unwrap_or(0) as usize;
    *i += 1;
    let mut entries = Vec::with_capacity(n);
    for _ in 0..n {
        if let Some(code) = instructions.get(*i..*i + 3) {
            let offer = crate::lir::Offer::of_code([code[0], code[1], code[2]]);
            entries.push(format!("{}:{}", offer.position(), offer.slot()));
        }
        *i += 3;
    }
    format!("[{}]", entries.join(" "))
}
