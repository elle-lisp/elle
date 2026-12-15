// audited: 2026-12-14
//! The iovecs a gathered write hands the kernel: where its tail starts, and how much one write carries.
//!
//! docs/impl/io/bytes.md

use super::*;

/// Each iovec as the part it names and the bytes it carries: the part's index,
/// the offset into it, and the length. A part is found by its address, so an
/// iovec that names the right bytes from the wrong part fails here.
fn named(parts: &[&[u8]], done: usize, most: usize) -> Vec<(usize, usize, usize)> {
    tail_iovecs(parts, done, most)
        .map(|iov| {
            let at = iov.iov_base as usize;
            let (index, part) = parts
                .iter()
                .enumerate()
                .find(|(_, p)| {
                    let start = p.as_ptr() as usize;
                    !p.is_empty() && at >= start && at < start + p.len()
                })
                .expect("an iovec names bytes no part holds");
            (index, at - part.as_ptr() as usize, iov.iov_len)
        })
        .collect()
}

#[test]
fn the_tail_starts_inside_the_part_the_sent_bytes_reach() {
    let (a, b, c) = (vec![b'a'; 10], vec![b'b'; 5], vec![b'c'; 7]);
    let parts: [&[u8]; 3] = [&a, &b, &c];
    assert_eq!(
        named(&parts, 0, usize::MAX),
        [(0, 0, 10), (1, 0, 5), (2, 0, 7)],
        "nothing sent: every part, whole",
    );
    assert_eq!(
        named(&parts, 10, usize::MAX),
        [(1, 0, 5), (2, 0, 7)],
        "the first part sent: the rest, whole",
    );
    assert_eq!(
        named(&parts, 12, usize::MAX),
        [(1, 2, 3), (2, 0, 7)],
        "two bytes into the second part: its last three, then the third",
    );
    assert_eq!(
        named(&parts, 21, usize::MAX),
        [(2, 6, 1)],
        "one byte left: the last byte of the last part",
    );
    assert!(
        named(&parts, 22, usize::MAX).is_empty(),
        "every byte sent: no iovec",
    );
}

#[test]
fn an_empty_part_names_no_iovec() {
    let (a, b) = (vec![b'a'; 3], vec![b'b'; 2]);
    let empty: &[u8] = &[];
    let parts: [&[u8]; 5] = [empty, &a, empty, &b, empty];
    assert_eq!(
        named(&parts, 0, usize::MAX),
        [(1, 0, 3), (3, 0, 2)],
        "an iovec of length zero would cost a slot of IOV_MAX for nothing",
    );
    assert_eq!(
        named(&parts, 3, usize::MAX),
        [(3, 0, 2)],
        "the tail after the first part skips the empty part between",
    );
}

#[test]
fn a_tail_carries_at_most_iov_max_iovecs() {
    let bytes: Vec<u8> = (0..3000).map(|i| i as u8).collect();
    let parts: Vec<&[u8]> = bytes.chunks(1).collect();
    let first = named(&parts, 0, usize::MAX);
    assert_eq!(first.len(), IOV_MAX, "the kernel refuses more than IOV_MAX");
    assert_eq!(first[0], (0, 0, 1));
    assert_eq!(first[IOV_MAX - 1], (IOV_MAX - 1, 0, 1));
    let later = named(&parts, 1500, usize::MAX);
    assert_eq!(later.len(), IOV_MAX);
    assert_eq!(
        later[0],
        (1500, 0, 1),
        "a later write starts where the sent bytes end"
    );
    assert_eq!(
        named(&parts, 2500, usize::MAX).len(),
        500,
        "the last write carries what is left",
    );
}

#[test]
fn a_tail_carries_at_most_the_bytes_one_write_takes() {
    let (a, b, c) = (vec![b'a'; 10], vec![b'b'; 10], vec![b'c'; 10]);
    let parts: [&[u8]; 3] = [&a, &b, &c];
    assert_eq!(
        named(&parts, 0, 15),
        [(0, 0, 10), (1, 0, 5)],
        "the iovec that crosses the limit is cut at it",
    );
    assert_eq!(
        named(&parts, 5, 15),
        [(0, 5, 5), (1, 0, 10)],
        "the limit counts from the first byte not yet sent",
    );
    assert_eq!(
        named(&parts, 10, 10),
        [(1, 0, 10)],
        "a limit that ends on a part's last byte takes no iovec past it",
    );
}

/// An inline string's bytes lie in its value, in no region, so a write copies
/// them at submission and never hands the kernel their address
/// (docs/impl/inline.md). A heap string is still sent where it lies.
///
/// The counter-factual: the region read over an inline string, which answers
/// the address of its own copy of the value, a stack slot that is gone by the
/// time the kernel reads it.
#[test]
fn a_short_string_is_copied_at_submission() {
    let mut heap = crate::value::fiberheap::FiberHeap::new();
    let region = heap.new_runtime_region();
    let short = crate::value::build::string(&mut heap, "late\n", region);
    let write = Outgoing::one(short);
    assert!(
        write.in_region().is_none(),
        "a short string is sent from a copy"
    );
    assert_eq!(write.copy_at_submission().as_deref(), Some(&b"late\n"[..]));
    let long = crate::value::build::string(&mut heap, "a payload past eight bytes", region);
    assert!(
        Outgoing::one(long).in_region().is_some(),
        "a heap string is sent where it lies"
    );
}

/// Does `part` lie inside `slot`, the 16 bytes of a value in a container?
fn lies_in(part: &[u8], slot: &Value) -> bool {
    let start = slot as *const Value as usize;
    let at = part.as_ptr() as usize;
    at >= start && at + part.len() <= start + std::mem::size_of::<Value>()
}

/// An inline part of an immutable array or list lies in the container's slot,
/// in region pages the write holds, so a gathered write sends it from there
/// and copies nothing, not even the long part beside it (docs/impl/io/bytes.md).
///
/// The counter-factual: a short part that refuses the region read sends every
/// part through one copy, which costs a byte per byte of the long part.
#[test]
fn a_short_part_is_sent_from_its_slot() {
    let mut heap = crate::value::fiberheap::FiberHeap::new();
    let region = heap.new_runtime_region();
    let head = crate::value::build::string(&mut heap, "head:", region);
    let body = crate::value::build::string(&mut heap, "a payload past eight bytes", region);
    let tail = crate::value::build::string(&mut heap, "\r\n", region);
    let array = crate::value::build::array(&mut heap, [head, body, tail], region);
    let list = crate::value::build::list(&mut heap, [head, body, tail], region);
    let list_slots = {
        let first = list.as_pair().unwrap();
        let last = first.rest.as_pair().unwrap().rest.as_pair().unwrap();
        [&first.first, &last.first]
    };
    let array_slots = {
        let slots = array.as_array().unwrap();
        [&slots[0], &slots[2]]
    };
    for (container, [head_slot, tail_slot]) in [(array, array_slots), (list, list_slots)] {
        let write = Outgoing::many(container);
        let parts = write.in_region().expect("every part is sent where it lies");
        assert_eq!(parts.concat(), b"head:a payload past eight bytes\r\n");
        assert!(lies_in(parts[0], head_slot), "the head is read in its slot");
        assert!(lies_in(parts[2], tail_slot), "the tail is read in its slot");
        assert!(write.copy_at_submission().is_none(), "no copy is taken");
    }
}
