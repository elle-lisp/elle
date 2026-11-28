// audited: 2026-11-28
// The site publish uploads the Pages artifact in one job and deploys it from the next.
//
// docs/analysis/pages.md
//
// The trap: the run's artifact list lags an upload, so a deploy in the
// uploading job reads the list too early and finds nothing. The counter-factual:
// the deploy job ran `upload-pages-artifact` and then `deploy-pages`, every
// gate stayed green, and main went red on most pushes.

use crate::common::{job_needs, workflow, workflow_jobs};

const WORKFLOW: &str = ".github/workflows/main.yml";

/// The jobs that run `actions/deploy-pages`, as (name, body).
fn deploy_jobs() -> Vec<(String, String)> {
    let jobs: Vec<(String, String)> = workflow_jobs(&workflow(WORKFLOW))
        .into_iter()
        .filter(|(_, body)| body.contains("actions/deploy-pages"))
        .collect();
    assert!(
        !jobs.is_empty(),
        "no job in {WORKFLOW} runs `actions/deploy-pages`; the parse is broken, \
         not the workflow"
    );
    jobs
}

// A re-run of a failed deploy runs the deploy job alone, so an upload there
// also leaves a second `github-pages` artifact, and the deploy refuses two.
#[test]
fn the_deploy_job_uploads_no_artifact() {
    for (name, body) in deploy_jobs() {
        assert!(
            !body.contains("upload-pages-artifact") && !body.contains("upload-artifact"),
            "{WORKFLOW} job `{name}` uploads an artifact and deploys in the same \
             job, so the deploy reads the artifact list before it holds the upload"
        );
    }
}

#[test]
fn the_job_the_deploy_waits_for_uploads_the_pages_artifact() {
    let jobs = workflow_jobs(&workflow(WORKFLOW));
    for (name, body) in deploy_jobs() {
        let needs = job_needs(&body);
        let uploads = jobs.iter().any(|(other, other_body)| {
            needs.contains(other) && other_body.contains("actions/upload-pages-artifact")
        });
        assert!(
            uploads,
            "{WORKFLOW} job `{name}` waits for {needs:?}, and none of them uploads \
             the `github-pages` artifact with `actions/upload-pages-artifact`"
        );
    }
}
