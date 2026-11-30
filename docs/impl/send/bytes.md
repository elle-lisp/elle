# Sending a region: bytes

<!-- audited: 2026-11-30 -->

How `image/encode` writes a value's image as bytes, how `image/decode` hydrates
one, and what the bytes column refuses.

[The send design](../send.md) owns the policy table, and
[the image file](../image/format.md) owns the bytes. Everything here is
implemented.

## Encode

`image/encode` seals its argument under the bytes column, runs the emit pass,
and answers the image file's bytes as a bytes value in the call's region. The
image is a data image: its root is the argument, it names no dependency, and
its static-region watermark is zero. It writes no file. Two encodings of one
graph are byte-identical, as two dumps are ([dumping](../image/dumping.md)).

An immediate argument seals no region, and its image has no pages.

## Decode

`image/decode` writes its bytes into an anonymous file and hydrates that file
([hydration](../image/hydration.md)). Where the kernel has `memfd_create` the
file is a sealed memfd, and elsewhere it is a file under `TMPDIR` that is
unlinked before its first byte is written. So a decode leaves no file behind.
Hydration maps the pages, so a decode builds no object.

The answer is the image's root. Its region is an ordinary counted region of the
caller's heap, minted at one reference, and the call hands that reference to
its caller. So `image/decode` declares `Opaque` with `result_minted`
([native region effects](../region/effects.md)). The region enters the store's
interval table, and leaves it when it frees. An immediate root has no pages, so
the decode releases its empty region before it answers.

Decoding is hydration, so it trusts its input as `dlopen` trusts a library.
Bytes another build wrote fail the fingerprint before anything is mapped.

## What the bytes column refuses for now

The bytes column refuses a mutable store, and a capture cell whose binding some
code assigns. It snaps a cell that no code assigns, as the boot column does
([sealing](../image/sealing.md)). The emit pass, the layout probe and the
verifier cover no store and no cell, and teaching them changes the image
fingerprint. [The plan](plan.md) orders that work, and the column admits both
when it lands.

## A parameter made after boot

A parameter crosses as its id ([sealing](../image/sealing.md)). Every boot of
one binary mints the same parameters in the same order, or hydrates an image
that carries them, so every boot leaves the parameter counter at one **mark**.
An id past the mark is one only its process means, and another process may
hold a different parameter under it. So the bytes column refuses a parameter
whose id is at or past the mark. The move column copies one, because a move
stays within one process.

The mark is where the process's first boot left the counter. A process that
has not booted has no mark, and its bytes column refuses every parameter.

## Errors

Both primitives raise `:image-error`, and the error's `:cause` names what
failed. A test reads the kind and the cause, never the message.

| Cause | Raised by | When |
|-------|-----------|------|
| `:unsendable` | encode | the bytes column refuses a value, and the message names it and the policy |
| `:fingerprint` | decode | another build wrote the bytes |
| `:corrupt` | either | the bytes are not a well-formed image of this format |
| `:unsupported` | decode | this instance cannot build a value a reconstruction entry names |
| `:io` | decode | the anonymous file could not be made |

A decode never meets the other two refusals hydration has: its file starts at
offset zero, and a data image carries no source digest. A decode of a value
that is not bytes raises `:type-error`.

## Where the code lands

| File | Change |
|------|--------|
| new, under `src/image` | encode and decode over a heap and a memo, and the cause of each refusal |
| [dump/mod.rs](../../../src/image/dump/mod.rs) | the image as bytes, which `dump_into` writes to a file |
| [policy.rs](../../../src/image/dump/policy.rs) | the bytes column's answers for a store, a cell and a parameter made after boot |
| [crossing.rs](../../../src/image/dump/crossing.rs) | a parameter's id asks the policy |
| [parameter.rs](../../../src/value/parameter.rs) | the mark |
| [boot.rs](../../../src/runtime/boot.rs) | the first boot records the mark |
| new, under `src/primitives` | `image/encode` and `image/decode` |
