# The site publish in CI

<!-- audited: 2026-11-28 -->

How a push to main builds the documentation site and publishes it to GitHub Pages.

## Two jobs

[main.yml](../../.github/workflows/main.yml) builds the site in `Build
Documentation` and publishes it in `Deploy to GitHub Pages`. The build job
assembles `site/` from the pipeline diagram, the rustdoc pages, the Elle
documentation site and the benchmark page on `gh-pages`. Then it uploads
`site/` as the `github-pages` artifact. The deploy job uploads nothing: it runs
`actions/deploy-pages` alone.

## Why the build job uploads the artifact

`actions/deploy-pages` finds the artifact in the run's artifact list, and that
list lags an upload. A deploy step in the uploading job reads the list less than
a second after the upload, sees only the artifacts of earlier jobs, and fails
with "No artifacts named github-pages were found". Between two jobs, GitHub
starts a fresh runner, so the list holds the artifact before the deploy reads
it.

A re-run of a failed deploy runs the deploy job alone. That job uploads nothing,
so the re-run finds the one artifact that the build job uploaded. A deploy job
that uploads adds a second `github-pages` artifact on each re-run, and
`actions/deploy-pages` refuses a run that holds two.

[pages.rs](../../tests/integration/pages.rs) is the standing check that the
deploy job uploads nothing, and that the job it waits for uploads the
`github-pages` artifact.
