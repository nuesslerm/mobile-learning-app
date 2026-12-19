import { useCallback } from "react";
import { Link } from "react-router";
import type { Run, Snapshot } from "../core/contracts";
import { seconds } from "../core/contracts";
import { hitLabel, latestPipeline, pipelineEvidence, preparationStages } from "../core/current-pipeline";
import { readJobs, usePolling } from "./data";
import { CacheTelemetryPanel } from "./cache-telemetry";

function RunEvidence({ run, snapshot }: { run: Run; snapshot?: Snapshot }) {
  const read = useCallback((signal: AbortSignal) => readJobs(String(run.id), signal), [run.id]);
  const poll = usePolling(read, 100_000);
  const jobs = poll.value?.jobs ?? [];
  const { timing, failures, slowest, layers, misses } = pipelineEvidence(run, jobs, snapshot);
  return <div className="stack current-pipeline">
    <section className="panel">
      <div className="panel-heading">
        <div><h2>Latest dev pipeline</h2><p>ci-compiled-graph · <code>{run.head_sha.slice(0, 7)}</code> · started {new Date(run.created_at).toLocaleString()}</p></div>
        <a className="button" href={run.html_url}>Open GitHub run ↗</a>
      </div>
      <ol className="pipeline-stages" aria-label="Deployment and end-to-end test stages">
        {preparationStages(jobs).map((stage) => <li key={stage.name}><strong>{stage.name}</strong><small>{stage.state}</small></li>)}
      </ol>
      <section className="stats" aria-label="Current pipeline metrics">
        <article className="stat"><span>Status</span><strong>{(run.conclusion ?? run.status).replaceAll("_", " ")}</strong><small>{jobs.filter((job) => job.status === "completed").length}/{jobs.length} jobs finished</small></article>
        <article className="stat"><span>Wall time</span><strong>{seconds(timing?.wallSeconds)}</strong><small>Queue sum {seconds(timing?.queueSeconds)}</small></article>
        <article className="stat"><span>Cache restores</span><strong>{hitLabel(timing?.cacheHits, timing?.cacheAttempts)}</strong><small>Successful / attempted restores</small></article>
        <article className="stat"><span>Nx replay</span><strong>{hitLabel(timing?.nxHits, timing?.nxTotal)}</strong><small>Replayed / total tasks</small></article>
      </section>
      <p className="notice">{timing?.recordedAt ? `Metrics from run started ${new Date(timing.recordedAt).toLocaleString()}; publication time is not supplied.` : "Metrics for this run have not been published yet."} Job status comes from GitHub.{poll.unavailable ? " Job refresh failed; retained data may be stale." : ""}</p>
      <Link className="run-link" to={`/run/${run.id}`}>Inspect jobs, logs and test evidence →</Link>
    </section>
    <section className="panel">
      <div className="panel-heading"><div><h2>Needs attention</h2><p>Failures and up to five active jobs; open the run for all jobs</p></div></div>
      {!poll.value ? <p>Job status is unavailable.</p> : failures.length ? <ul>{failures.map((job) => <li key={job.id}><a href={job.html_url}>{job.name}</a> · {job.conclusion}</li>)}</ul> : <p>No failed jobs reported{run.status === "completed" ? "." : " yet; the run is still in progress."}</p>}
      {jobs.some((job) => job.status !== "completed") ? <ul>{jobs.filter((job) => job.status !== "completed").slice(0, 5).map((job) => <li key={job.id}><a href={job.html_url}>{job.name}</a> · {job.status.replaceAll("_", " ")}</li>)}</ul> : null}
    </section>
    <section className="panel">
      <div className="panel-heading"><div><h2>Slowest jobs</h2><p>{timing?.criticalPathJob ? `Critical path: ${timing.criticalPathJob} · ${seconds(timing.criticalPathSeconds)}` : "Critical-path metrics have not been published for this run."}</p></div></div>
      {slowest.length ? <div className="table-scroll"><table><thead><tr><th>Job</th><th>Execution</th><th>Queue</th><th>Slowest step</th></tr></thead><tbody>{slowest.map((job) => <tr key={job.job}><td>{job.job}</td><td>{seconds(job.secs)}</td><td>{seconds(job.queuedS)}</td><td>{job.slowestStep ?? "Not measured"} · {seconds(job.slowestStepS)}</td></tr>)}</tbody></table></div> : <p>No timing evidence for this run yet.</p>}
    </section>
    <CacheTelemetryPanel telemetry={snapshot?.cacheTelemetry} runId={String(run.id)} />
    <section className="panel">
      <div className="panel-heading"><div><h2>Cache restores and saves</h2><p>Recorded cache events for this run; compiler requests are shown separately</p></div></div>
      {layers.length ? <div className="table-scroll"><table><thead><tr><th>Layer</th><th>Hit rate</th><th>Writes</th><th>Errors</th></tr></thead><tbody>{layers.map((layer) => <tr key={layer.layer}><td>{layer.layer}</td><td>{hitLabel(layer.hits, layer.hits + layer.misses)}</td><td>{layer.puts}</td><td>{layer.errors}</td></tr>)}</tbody></table></div> : <p>No cache-layer evidence for this run yet.</p>}
      {misses.length ? <ul>{misses.map((miss, index) => <li key={`${miss.job ?? "run"}-${miss.reason}-${index}`}>{miss.reason}: {miss.count}{miss.job ? ` · ${miss.job}` : ""}</li>)}</ul> : <p>No cache-miss explanations published for this run.</p>}
    </section>
  </div>;
}

export function CurrentPipeline({ runs, snapshot, sha }: { runs: Run[]; snapshot?: Snapshot; sha?: string }) {
  const run = latestPipeline(runs, sha);
  return run ? <RunEvidence key={run.id} run={run} snapshot={snapshot} /> : <section className="panel"><h2>Current pipeline unavailable</h2><p>No ci-compiled-graph run was returned for {sha ? `commit ${sha.slice(0, 7)}` : "dev"}. Historical workflows are available below.</p></section>;
}
