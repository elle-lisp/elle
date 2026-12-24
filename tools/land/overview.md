# Landing a pull request

<!-- audited: 2026-12-24 -->

`make land PR=N` rebuilds a pull request on main, runs QA on it, pushes it, and queues it, in one order every time.

Landing by hand repeats the same steps for each pull request, and the step done
from memory is the one that goes wrong. The script behind `make land` takes
them in one order and refuses a pull request that is not ready. A contributor
may still land by hand; the script asks nothing the pull request's jobs and
[the merge queue](../../docs/analysis/queue.md) do not already ask.

## The steps

| Step | What the script does |
|------|----------------------|
| Read | Asks GitHub for the pull request: its state, labels, head branch, head commit and base |
| Cut | Finds the commits that are the pull request's own |
| Replay | Applies those commits, in order, to a branch made at `origin/main` |
| Ledger | Applies each commit's edit to a ledger row to the row as main holds it |
| QA | Runs `make qa BASE=origin/main` on the rebuilt branch |
| Push | Pushes the branch with `--force-with-lease` against the head commit GitHub named |
| Queue | Retargets the pull request to `main`, and turns on auto-merge |
| Watch | With `--watch`, waits until the pull request merges or falls off its way |

The script changes the head branch only once QA has passed. Before that, a
refusal or a failure leaves the branch as it found it, and names why. It works
in the checkout it runs from, and leaves that checkout on the branch it started
on, even when the remote refuses the push.

### The cut

A pull request whose base is `main` owns every commit on its head that main
does not hold. A pull request stacked on another owns the commits after the
base branch's tip. When the base lands, GitHub deletes the base branch and
retargets the stacked pull request to `main`. The squash commit holds none of
the base's commits, so main no longer tells them apart. Then the cut is every
head that the base's pull request had, which GitHub keeps.

Those heads are the final one and the one before each force push. Landing the
base rebuilds it, so its final head holds new commits, while the stacked pull
request still holds the old ones. A head this clone does not hold is under no
commit of the stacked pull request, so the cut passes over it.

### The ledger rows

Two branches that each add a row at the end of a ledger file conflict there,
though the rows have nothing to do with each other. So the script never takes a
ledger file by its text. For each commit, it reads which rows the commit
removed, rewrote and added in each file under `tests/ledger`. It then applies
those edits to the file as the rebuilt branch holds it.

| The commit's edit | What the rebuilt file gets |
|-------------------|----------------------------|
| A row removed | The row's line is removed |
| A row rewritten: a bound moved, a note changed | The row's text is replaced where the row stands |
| A row added | The row goes where [repin.lisp](../../lib/ratchet/repin.lisp) adopts a row ([the ratchet](../../docs/ratchet.md)) |

A row stays in the file the commit put it in. A commit that edits anything in a
ledger file but rows, such as a comment or the header, takes git's own merge of
that file. A conflict in such a file stops the replay, as does a row that main
and the commit both rewrote.

### Git's own configuration

Every git command the script runs turns `maintenance.auto` off. A commit
otherwise starts git's automatic maintenance in the background, and its `rerere
gc` holds the lock the next replayed commit takes, so that commit fails.

Every git command the script runs also turns `rerere.enabled` off. A
resolution that rerere recorded earlier, in a rebase by hand, would resolve a
ledger file by its text. With `rerere.autoupdate` on, rerere also stages that
file, so the replay finds no conflict to apply the row rule to, and refuses the
commit.

## Refusals

The script exits 1 on a refusal and 2 on a command line it cannot read.

| It refuses | Because |
|------------|---------|
| A pull request that is not open | There is nothing to land |
| A pull request with no label | Every pull request carries a label, so the log reads by kind |
| A head branch in another repository | The script pushes to the head branch |
| A base that is another open pull request, without `--stack` | The pull request's commits need the base's, which main does not hold |
| A local head branch that holds a commit the remote head does not | The rebuilt branch would drop it |
| A head commit from GitHub that is not the tip of the remote's head branch | Just after a push, GitHub can still name the old head, and the replay would rebuild it |
| A working tree that holds a change to a tracked file | `make qa` reads the working tree, so QA would pass a tree that is not the branch |
| A replay that conflicts outside the ledger rule | Only a person can resolve it |
| A QA run that fails | The pull request's QA job would fail the same way |

A submodule pointer that differs from the commit is not a change to the working
tree here.

## A stack

`make land PR=N STACK=1` lands the stack whose top is N. It follows N's base
down to the pull request whose base is `main`, and lands that one first. It
waits for each to merge, and then lands the next one onto the new main. It
stops at the first pull request that falls off its way, and names it.

## Watching

A pull request falls off its way when it conflicts with main, a check fails,
its queue entry is unmergeable, or it is neither queued nor set to auto-merge.
Entering the queue clears auto-merge, so only both gone is a dequeue. The watch
exits 0 on a merge and 1 on a fall.

## The command line

```text
elle tools/land/main.lisp [--root DIR] [--remote NAME] [--gh PROGRAM]
                          [--poll SECONDS] [--watch] [--stack] N
```

| Argument | Default | Meaning |
|----------|---------|---------|
| `--root` | the working directory | The checkout to land from |
| `--remote` | `origin` | The remote that holds main and the head branch |
| `--gh` | `gh` | The GitHub client the script runs; a test passes one that answers from a file |
| `--poll` | 60 | The seconds between two reads of a watched pull request |
| `--watch` | off | Wait until the pull request merges or falls off |
| `--stack` | off | Land the stack whose top is N; implies `--watch` |

`make land PR=N` runs `tools/land/main.lisp N` on the release `elle`. It
passes `--watch` for `WATCH=1` and `--stack` for `STACK=1`.
