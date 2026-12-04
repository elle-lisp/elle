# The principles of the memory specification

<!-- audited: 2026-12-01 -->

The rules every part of the memory specification follows: who owns, when a value is released, and how a rule is decided.

[The memory model](memory.md) defines an owner, a borrow and a move.
[The ownership rules](ownership.md), [signatures](signature.md) and
[the judgment](judgment.md) state the rules these principles govern, and every
document under [spec](AGENTS.md) follows them.

## Ownership and release

**The fiber is the programmer's tool.** A program manages memory with fibers,
not with scope or closures, so an implementation may erase scope and closures.
Fibers persist, and everything inside one may dissolve.

**Release comes at last use.** Each value is released at its last use inside
its fiber. A release later than that is a defect, and allocation at a fiber's
birth with release at its death does not conform.

**The programmer writes nothing.** Ownership, borrows, modes and signatures are
inferred. No annotation names a region, a lifetime or a mode.

**Refuse before counting.** The rules start with no counted class, and they
refuse a program they cannot place. A count enters later as a class that only
accepts more programs, and it stands for an owner, never for a reference.

**Compile time decides every release.** No run-time tag, mask, count or check
chooses where a value is released. An instruction whose effect depends on a
run-time tag has no rule. A call names the instance it runs, or, through a
closure value, the signature it reads, and the value holds the instance. A
link is a compile: where a function calls through an immutable binding, its
instance is stamped once the binding is known, before the code that calls
runs. The rules refuse a call through a value that no parameter or link holds
([signatures](signature.md)).

**One state per name.** At each point a value has one state. Where paths join
with a live value in two states, the steps from the join to its last use run
once per state. A step that makes a value again while the one it made before is
live is refused.

**Only the owner moves a value.** A store or a late capture moves a value its
fiber holds, and a name that still reaches the value then borrows it from the
new owner. A jump, a call or a crossing hands a value on where the giver uses
it no more. Elsewhere the same step lends the value, or its receiver reads out
of it. A copy takes what its source held where the fiber holds the source and
uses it no more, and elsewhere borrows it from the source.

**Every chain of owners ends at a fiber.** No value dies with itself. A step
that would make a value its own owner moves nothing, and makes a reference
inside the unit.

**A borrow is liveness.** A value borrows from another where the other would
stay live if the value alone were used. A probe use decides each such question
under the wait rules, so no rule keeps a borrow relation of its own.

**A value is named, not its region.** Each value has one definition and one
name: the binding that receives it, the register that holds it, or the out
register of the step that takes it out. A release names a value.

## How a rule is decided

**Nothing is assumed.** The rules refuse what they cannot read: a callee whose
signature is unknown, a native with no declaration, an instruction kind with no
rule. A rule never supplies a fact it lacks.

**A fact holds on every path, or it is absent.** A signature, a declaration and
a derived fact each hold on every path. Where paths disagree, the fact is
absent, and what needs it is refused.

**The verdict is the specification's.** The rules are Datalog over facts, and
they run on [proof](../stdlib/proof.md). The compiler proposes a lowering, and
the verifier decides it with the specification's own functions, so the compiler
never judges itself.

**A choice is made once.** A rule that reads a choice reads it from one pass. A
derivation that iterates states the measure that falls each round, and why the
rounds stop.

**A refusal follows from the rules where it can.** A new rule enters only where
the existing rules derive nothing, and its prose links the rules it joins.

**A rule describes its result.** A rule or a declaration says what the result
is, never how an implementation makes it.

**The implementation conforms to the specification.** No rule takes its shape
from what this implementation does today. [Conformance](../impl/conformance.md)
records where the two differ.

**Every rule runs.** Each rule is stated once in words and once as Datalog in a
fence that tests it ([the specification](../spec.md)). A rule has a name and no
number, and one rule cites another by name.
