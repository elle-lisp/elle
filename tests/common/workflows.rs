// audited: 2026-11-30
//! The CI workflow files, the jobs in them, and the steps in a job.
//!
//! docs/analysis/ci.md
//!
//! `workflows.rs` asks what the pull-request gate waits for, `merge_queue.rs`
//! what the queue runs and waits for, `pages.rs` which job uploads the site,
//! `qa_gate.rs` what waits for QA,
//! `ci_steps.rs` what each step runs, `smoke_jobs.rs` which job runs each
//! pass, `run_artifacts.rs` what each suite job leaves behind,
//! `toolchains.rs` what each job's toolchain carries, and `suite_plugins.rs`
//! whether a suite job builds the suite plugins first. Each needs the same
//! reading — a workflow file split into jobs — and a second copy of it is a
//! second answer to "what is a job".

use super::repo_root;
use std::collections::BTreeSet;

/// One workflow's text, by its repo-relative path.
#[allow(dead_code)]
pub fn workflow(path: &str) -> String {
    workflow_files()
        .into_iter()
        .find(|(p, _)| p == path)
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("{path} does not exist"))
}

/// The jobs one job's `needs` names, written as one name or as a bracketed
/// list. Only the job's own key counts, at four spaces of indent.
#[allow(dead_code)]
pub fn job_needs(body: &str) -> Vec<String> {
    body.lines()
        .find_map(|line| line.strip_prefix("    needs:"))
        .map(|rest| {
            rest.trim()
                .trim_start_matches('[')
                .trim_end_matches(']')
                .split(',')
                .map(|name| name.trim().to_string())
                .filter(|name| !name.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// The jobs a gate job reads one at a time, from its `needs.NAME.result`
/// conditions. `needs.*.result` names no job, so it is not one of them.
#[allow(dead_code)]
pub fn enforced_results(gate: &str) -> BTreeSet<String> {
    gate.split("needs.")
        .skip(1)
        .filter_map(|rest| rest.split_once(".result").map(|(name, _)| name.to_string()))
        .filter(|name| name != "*")
        .collect()
}

/// The results a gate fails on, over every job it waits for: a job that
/// failed, and a job a cancel stopped. A job a `source` gate skipped passes.
#[allow(dead_code)]
pub const GATE_FAILS_ON: [&str; 2] = ["cancelled", "failure"];

/// The results that fail a gate job through `needs.*`: each
/// `contains(needs.*.result, 'R')` in the condition of a step that runs
/// `exit 1`.
#[allow(dead_code)]
pub fn failing_results(gate: &str) -> BTreeSet<String> {
    const OPEN: &str = "contains(needs.*.result, '";
    job_steps(gate)
        .iter()
        .filter(|step| step.lines().any(|l| l.trim() == "run: exit 1"))
        .filter_map(|step| {
            step.lines()
                .map(|l| l.trim().trim_start_matches("- "))
                .find_map(|l| l.strip_prefix("if:"))
                .map(str::to_string)
        })
        .flat_map(|condition| {
            condition
                .split(OPEN)
                .skip(1)
                .filter_map(|rest| rest.split_once('\'').map(|(r, _)| r.to_string()))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Every workflow file, as (repo-relative path, text).
#[allow(dead_code)]
pub fn workflow_files() -> Vec<(String, String)> {
    let dir = repo_root().join(".github/workflows");
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .filter_map(|entry| {
            let path = entry.expect("a workflow directory entry").path();
            let name = path.file_name()?.to_str()?.to_string();
            if !name.ends_with(".yml") && !name.ends_with(".yaml") {
                return None;
            }
            let text = std::fs::read_to_string(&path).expect("read a workflow file");
            Some((format!(".github/workflows/{name}"), text))
        })
        .collect();
    out.sort();
    assert!(
        !out.is_empty(),
        "no workflow files read from {}",
        dir.display()
    );
    out
}

/// `  name:` at exactly two spaces of indent — a key in the `jobs` mapping.
/// A comment at that indent has no bare identifier before the colon, so the
/// character check rejects it.
fn job_header(line: &str) -> Option<String> {
    let rest = line.strip_prefix("  ")?;
    if rest.starts_with(' ') {
        return None;
    }
    let name = rest.strip_suffix(':')?;
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if name.is_empty() || !name.chars().all(ident) {
        return None;
    }
    Some(name.to_string())
}

/// Every job in one workflow, as (name, body). Comment lines are dropped from
/// the body: the trap is that several jobs discuss commands they do not run —
/// the WASM job's comment names `make smoke-wasm` while running `check-wasm` —
/// so a body scan that kept comments would read those as steps.
#[allow(dead_code)]
pub fn workflow_jobs(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, String)> = None;
    let mut in_jobs = false;

    for line in text.lines() {
        if line == "jobs:" {
            in_jobs = true;
            continue;
        }
        if !in_jobs {
            continue;
        }
        // Any other top-level key closes the `jobs` mapping.
        if !line.starts_with(' ') && !line.trim().is_empty() {
            break;
        }
        if let Some(name) = job_header(line) {
            out.extend(current.take());
            current = Some((name, String::new()));
            continue;
        }
        if let Some((_, body)) = current.as_mut() {
            if !line.trim_start().starts_with('#') {
                body.push_str(line);
                body.push('\n');
            }
        }
    }
    out.extend(current);
    out
}

/// The runner label a job's own `runs-on:` names, at four spaces of indent.
#[allow(dead_code)]
pub fn runs_on(body: &str) -> Option<&str> {
    body.lines()
        .find_map(|line| line.strip_prefix("    runs-on:"))
        .map(str::trim)
}

/// The steps of one job, split at the `- ` that opens each.
#[allow(dead_code)]
pub fn job_steps(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in body.lines() {
        if line.starts_with("      - ") {
            out.push(String::new());
        }
        if let Some(step) = out.last_mut() {
            step.push_str(line);
            step.push('\n');
        }
    }
    out
}

/// The lines of a job's body that run something: every line but a step's
/// `name:`, which spells the command it labels.
#[allow(dead_code)]
pub fn step_lines(body: &str) -> Vec<&str> {
    body.lines()
        .filter(|line| {
            let line = line.trim_start().trim_start_matches("- ");
            !line.starts_with("name:")
        })
        .collect()
}

/// Does this job run `make TARGET`? The name has to end where the match does:
/// `make smoke-lang` is not a run of `make smoke`.
#[allow(dead_code)]
pub fn runs_target(body: &str, target: &str) -> bool {
    body.split(&format!("make {target}")).skip(1).any(|rest| {
        !rest
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    })
}

/// Every `make TARGET VAR=VALUE…` a run line of `body` starts, as the target
/// and its variables.
#[allow(dead_code)]
pub fn make_steps(body: &str) -> Vec<(String, Vec<String>)> {
    body.lines()
        .filter_map(|line| line.trim_start().strip_prefix("run: make "))
        .filter_map(|rest| {
            let mut words = rest.split_whitespace();
            let target = words.next()?.to_string();
            let vars = words
                .filter(|w| w.contains('='))
                .map(str::to_string)
                .collect();
            Some((target, vars))
        })
        .collect()
}
