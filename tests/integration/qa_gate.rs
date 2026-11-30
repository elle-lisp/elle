// audited: 2026-11-29
// QA runs on every pull request, prose checks first, judges the ledgers, and
// cancels the run on a failure.
//
// docs/analysis/ci.md
//
// QA fails in minutes, and the rest of the matrix takes up to an hour. A job
// that waits for QA adds QA's length to every run that passes, and a run that
// goes on past a failed QA spends that hour on a change QA has refused.

use crate::common::{
    assert_rig_runs, job_needs, job_steps, make_dry_run, repo_root, the_pass,
    workflow_jobs as jobs, TREE_PRODUCERS,
};
use std::collections::BTreeSet;

/// The QA job, as `.github/workflows/pr.yml` names it.
const QA: &str = "qa";

fn workflow_text() -> String {
    let path = repo_root().join(".github/workflows/pr.yml");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The body of the QA job.
fn qa_body(text: &str) -> String {
    jobs(text)
        .into_iter()
        .find(|(name, _)| name == QA)
        .map(|(_, body)| body)
        .unwrap_or_else(|| panic!("the pull-request workflow defines no `{QA}` job"))
}

/// The job's own `if:` condition, at four spaces of indent.
fn condition(body: &str) -> Option<&str> {
    body.lines()
        .find_map(|line| line.strip_prefix("    if:"))
        .map(str::trim)
}

// The counter-factual: every job named `qa` in its `needs`, and every run that
// passed waited QA's minutes before the matrix began. The gate job waits for QA,
// because it reports QA's result.
#[test]
fn no_job_but_the_gate_waits_for_qa() {
    let text = workflow_text();
    let all = jobs(&text);
    assert!(
        all.len() > 5,
        "found only {} jobs; the parse is broken, not the workflow",
        all.len()
    );
    let waiting: Vec<&String> = all
        .iter()
        .filter(|(name, _)| name != "all-checks")
        .filter(|(_, body)| job_needs(body).iter().any(|need| need == QA))
        .map(|(name, _)| name)
        .collect();
    assert!(
        waiting.is_empty(),
        "these jobs wait for `{QA}`, so every run that passes pays QA's length \
         first: {waiting:?}"
    );
}

/// The run's cancel endpoint, as QA's last step names it.
const CANCEL: &str = "/actions/runs/${{ github.run_id }}/cancel";

// The counter-factual: the Rust Tests jobs started beside a QA that cancelled
// nothing, and an over-long call-out failed all three of them 20 to 47 minutes
// in. The cancel is the last step, so it follows the store's upload.
#[test]
fn a_failed_qa_cancels_the_run() {
    let body = qa_body(&workflow_text());
    let steps = job_steps(&body);
    let last = steps.last().map(String::as_str).unwrap_or_default();
    assert!(
        last.contains("if: failure()") && last.contains(CANCEL),
        "the `{QA}` job's last step does not cancel the run on a failure:\n{last}"
    );
    let lines: Vec<&str> = body.lines().collect();
    let permitted = lines
        .iter()
        .position(|l| *l == "    permissions:")
        .is_some_and(|at| {
            lines[at + 1..]
                .iter()
                .take(4)
                .any(|l| l.trim() == "actions: write")
        });
    assert!(
        permitted,
        "the `{QA}` job does not hold `actions: write`, so its cancel is refused"
    );
}

// A status function in a job's condition runs the job whatever the run's other
// jobs answered, so a job that says `always()` runs on after QA cancels the run.
// Only the gate job may say so: it has to run to report the failure.
#[test]
fn no_job_but_the_gate_runs_after_qa_fails() {
    let text = workflow_text();
    let overriding: Vec<String> = jobs(&text)
        .into_iter()
        .filter(|(name, _)| name != "all-checks")
        .filter(|(_, body)| {
            condition(body).is_some_and(|c| {
                ["always()", "failure()", "cancelled()"]
                    .iter()
                    .any(|f| c.contains(f))
            })
        })
        .map(|(name, _)| name)
        .collect();
    assert!(
        overriding.is_empty(),
        "these jobs run whatever `{QA}` answered: {overriding:?}"
    );
}

// The prose checks read every stamped file, documents included. The
// counter-factual: QA carried the `source` gate, so a pull request that touched
// only Markdown ran no prose check at all.
#[test]
fn qa_runs_on_every_pull_request() {
    let text = workflow_text();
    let body = qa_body(&text);
    assert_eq!(
        condition(&body),
        None,
        "the `{QA}` job runs only under a condition, so a pull request outside \
         it merges without QA"
    );
}

/// The command each step of a job runs, in order.
fn runs(body: &str) -> Vec<String> {
    body.lines()
        .filter_map(|line| {
            line.trim_start()
                .trim_start_matches("- ")
                .strip_prefix("run:")
        })
        .map(|rest| rest.trim().to_string())
        .collect()
}

// The prose checks are the cheapest check in QA, and the one an agent's change
// fails most often. The counter-factual: QA ran clippy and rustdoc first, so a
// sentence one word too long waited minutes behind them to fail.
#[test]
fn the_qa_job_runs_the_prose_checks_first() {
    let text = workflow_text();
    let steps = runs(&qa_body(&text));
    assert_eq!(
        steps.first().map(String::as_str),
        Some("make prose"),
        "the `{QA}` job's first step is not `make prose`: {steps:?}"
    );
}

// `make qa` is the QA job, locally, so it runs the prose checks first too. The
// counter-factual: `make qa` ran clippy first, and a local run took minutes to
// report what the prose checks report in seconds.
#[test]
fn make_qa_runs_the_prose_checks_first() {
    let recipe = make_dry_run("qa").expect("`make --dry-run qa` succeeds");
    let first = recipe
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_default();
    assert!(
        first.starts_with("cargo test --test prose"),
        "`make qa` does not run the prose checks first; its first command is:\n  {first}"
    );
}

// The tree's producers read the tree and not the build, so `make
// tree-producers` judges them on the release rig, in-process and in a pass of
// their own, under both JIT policies (docs/analysis/ci.md). The counter-factual:
// they rode the default build's producer pass, its seventh step, and a stamp
// that moved an audit count failed there ten minutes after QA had passed.
#[test]
fn make_tree_producers_judges_the_tree_ledgers_on_the_release_rig() {
    let pass = the_pass("tree-producers");
    let want: BTreeSet<String> = TREE_PRODUCERS.iter().map(|p| p.to_string()).collect();
    assert_eq!(
        pass.files, want,
        "`make tree-producers` runs the tree's producers alone"
    );
    assert_eq!(pass.isolate(), None, "and runs them in-process");
    assert_rig_runs(&pass, "RELEASE_RIG", "the tree's producer pass");
    let recipe = make_dry_run("tree-producers").expect("`make --dry-run tree-producers` succeeds");
    assert!(
        recipe.contains("cargo build --release -p elle-rig"),
        "`make tree-producers` runs a release rig it never builds:\n{recipe}"
    );
}

/// The pull request's base, as a step names it.
const PR_BASE: &str = "${{github.event.pull_request.base.sha}}";

// The checkout holds the merge commit alone, so the job fetches the base before
// it reads the tree's totals against it. The counter-factual: the job read the
// totals against a commit the checkout did not hold, or against none, and a
// rise passed QA (docs/ratchet.md).
#[test]
fn the_qa_job_reads_the_totals_against_the_base_it_fetched() {
    let text = workflow_text();
    let steps = runs(&qa_body(&text));
    let fetch = steps
        .iter()
        .position(|s| s.starts_with("git fetch") && s.ends_with(PR_BASE));
    let rise = steps
        .iter()
        .position(|s| s == &format!("make rise BASE={PR_BASE}"));
    assert!(
        matches!((fetch, rise), (Some(f), Some(r)) if f < r),
        "the `{QA}` job fetches {PR_BASE}, then runs `make rise` against it: {steps:?}"
    );
}

// `make qa` runs what the job runs, against the base a caller names.
#[test]
fn make_qa_reads_the_totals_against_the_base_it_is_given() {
    let recipe = crate::common::make_dry_run_with("qa", &["BASE=f00dfeed"])
        .expect("`make --dry-run qa BASE=…` succeeds");
    assert!(
        recipe
            .lines()
            .any(|l| l.contains("scripts/rise") && l.ends_with("f00dfeed")),
        "`make qa` never runs scripts/rise against the base it was given:\n{recipe}"
    );
}

// QA judges the tree's ledgers, so a stale row fails it and cancels the run, and
// `make qa` runs what the job runs. The counter-factual: the job judged neither
// ledger, and every suite job started over a stale row.
#[test]
fn the_qa_job_judges_the_tree_ledgers() {
    let text = workflow_text();
    let steps = runs(&qa_body(&text));
    assert!(
        steps.iter().any(|s| s == "make tree-producers"),
        "the `{QA}` job never runs `make tree-producers`: {steps:?}"
    );
}
