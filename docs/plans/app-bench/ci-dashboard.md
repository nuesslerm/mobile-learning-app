# CI and app performance dashboard

> Replaced on 30 Dec 2026: the dashboards of the app are published in its place (`docs/solutions/ci/ci-pipeline-on-the-vm.md`). This plan is kept as history.

1. Add `wf ci db dashboard` to export a versioned, bounded public snapshot from the encrypted CI ledger. Allowlist aggregated CI timings, cache counts and Tamil Review frames and commits. Exclude memory, raw samples, device identifiers, arbitrary labels and run logs. Keep the existing whole-file encryption and local `wf perf history --share` workflow.
2. Build the static React dashboard under `tooling/ci-dashboard`. Show workflow status and jobs from the public GitHub API, with historical data from the published JSON. Give native lanes and React skins independent series. Provide date controls, chart tooltips, a sortable run table and reduced-motion support. Produce a locally verified preview using real benchmark data.
3. Build and deploy from Linux GitHub Actions following the report and ledger merge. Use Microsoft sign-in for the dashboard UI. The curated JSON remains public. Keep the completed run summary and enable a short PR status link after Pages is available.
4. Collect Tamil Review open and Reveal counts through the existing React flow harness, and export reports from both UI skins. Generate optimization suggestions through OpenCode from selected completed-run aggregates, with evidence IDs and deduplication.
5. Verify the export against a sealed test database, build the production bundle, and exercise the dashboard in the browser. Confirm hosted deployment and Linux redroid evidence independently.

## Rollout

Mobile core and mobile build publish after their ledger merge on Linux. Pages gets the allowed metrics from the shared encrypted ledger. A dashboard already open refreshes run status every 100 seconds and job status every three minutes.

Local iOS uses `wf perf frames` with the Tamil Review journey. The Mac keeps its SQLite history under `.performance/`. Run `wf perf history --share` to merge the measurements into the shared encrypted ledger. The next mobile CI report exports them. Native trends compare three-sample iOS runs within the latest journey version. Redroid p95 frame time and iOS p95 capture gap use separate axes.

The React report artifact keeps component render counts. The public export keeps route commit counts separately for Tamagui and Orca. React and native results have no new performance thresholds.

Pages requires `CI_DASHBOARD_ENTRA_CLIENT_ID` and `CI_DASHBOARD_ENTRA_TENANT_ID`. Once Pages is serving the export, set `CI_DASHBOARD_URL` to the canonical Pages URL. Opening the standing PR seeds the dashboard link, and CI updates that comment in place. The existing detailed summaries stay on Actions. With `CI_DASHBOARD_OPENCODE_MODEL` configured, mobile CI compares recent timings from the same workflow and runs OpenCode directly with a scoped vault key for one observation on a change of at least 20 seconds and 15%. Suggestions include current and baseline run links. The sign-in gate covers the UI. The versioned JSON is public.
