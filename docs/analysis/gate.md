# The merge gate in CI

<!-- audited: 2026-12-04 -->

`All Checks Passed` passes a job that reported `success`, or one that a `Detect Changes` output skipped, and fails every other result.

Branch protection requires that one status check
([BRANCH_PROTECTION.md](../../.github/BRANCH_PROTECTION.md)). The gate job
waits for every job in its workflow, then runs a jq program, the judge, over
the gate's `needs` context. The pull-request workflow
([pr.yml](../../.github/workflows/pr.yml)) and the merge queue
([merge-queue.yml](../../.github/workflows/merge-queue.yml)) each carry a
judge in the gate's step.

## What passes

| A job's result | The gate |
|----------------|----------|
| `success` | passes it |
| `skipped`, and the `Detect Changes` output that the job's own `if:` reads is `false` | passes it |
| `skipped` for any other reason | fails |
| `failure` or `cancelled` | fails |
| any other result, or none | fails |

The merge queue has no `Detect Changes` job, so every queue job has to
succeed. A gate that waited for no job fails too.

## Why the judge names what passes

A gate that failed on `failure` and `cancelled` alone passed a job that never
ran. When no runner takes a job, GitHub reports the job `cancelled`, but the
gate's `needs` context holds neither of those two results for it. A list of the
results that pass fails closed on a result that nobody listed.

The judge prints each job and its result before its verdict, so a run shows
what the gate read.

## The table of skips

The pull-request judge holds the table of jobs that a `Detect Changes` output
may skip, and the output each one reads. A job outside the table has to
succeed. So a new job whose `if:` reads an output needs a row, or the gate
fails it on every pull request that turns the output off.

The judge is jq because the gate job builds nothing. It starts after the
slowest job, so a build there would add its minutes to every pull request.
