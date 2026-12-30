import type { PublicClientApplication } from "@azure/msal-browser";
import * as ToggleGroup from "@radix-ui/react-toggle-group";
import { createColumnHelper, flexRender, getCoreRowModel, getSortedRowModel, useReactTable } from "@tanstack/react-table";
import { AlertTriangle, ArrowDown, ArrowDownToLine, ArrowUp, ArrowUpRight, GitBranch, Orbit } from "lucide-react";
import { motion, MotionConfig } from "motion/react";
import { StrictMode, useCallback, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import { createHashRouter, Link, RouterProvider, useLocation, useParams } from "react-router";
import { BarCompare, Trend, type BarGroup } from "./chart";
import { preview, readJobs, readRuns, readSnapshot, repository, shortDate, shortTime, snapshotUrl, usePolling } from "./data";
import {
  buildRunStageDetails, buildWallTimeBreakdown, bytesLabel, humanizeFailure, journeyLabel,
  parseJobName, ratioPct, screenOf, seconds, WALL_PHASES,
  type Frame, type JobMetric, type NxTaskRecord, type ReactCommit, type Run,
  type Snapshot, type Timing, type WallPhaseId,
} from "../core/contracts";
import { lcpTrend, screenTimings, slowestCalls } from "../core/traces";
import { CostPanel } from "./costs";
import { CurrentPipeline } from "./current-pipeline";
import { JobGroupsPanel } from "./jobGroups";
import { RunnersPage } from "./runners/page";
import { installDashboardTracing } from "./tracing";
import "./style.css";

const emptyRuns: Run[] = [];
const activityDuration = (run: Run) => (Date.parse(run.updated_at) - Date.parse(run.created_at)) / 1000;
const percent = (ratio: number) => `${Math.round(ratio * 100)}%`;
const runTitle = (run: Run) => run.name.replaceAll("_", " ").split("+", 1)[0];
const stepLabel = (step: string) => step.replace(/@[0-9a-f]{40}\b/g, "").replace(/^Run \.\/\.github\/actions\//, "").trim();
const priority = (run: Run) => run.status !== "completed" ? 0 : run.conclusion === "failure" ? 1 : 2;

function Status({ item }: { item: { status?: string; conclusion: string | null } }) {
  const value = item.conclusion ?? item.status ?? "unknown";
  return <span className={`status status-${value}`}><i />{value.replaceAll("_", " ")}</span>;
}

function Tabs<T extends string>({
  label, value, options, onChange,
}: {
  label: string;
  value: T;
  options: [T, string][];
  onChange: (value: T) => void;
}) {
  return (
    <ToggleGroup.Root
      className="tabs"
      type="single"
      aria-label={label}
      value={value}
      onValueChange={(next) => {
        const selected = options.find(([key]) => key === next);
        if (selected) onChange(selected[0]);
      }}
    >
      {options.map(([key, text]) => <ToggleGroup.Item key={key} value={key}>{text}</ToggleGroup.Item>)}
    </ToggleGroup.Root>
  );
}

type RunRow = { run: Run; timing?: Timing };
const column = createColumnHelper<RunRow>();
const runColumns = [
  column.accessor(({ run }) => runTitle(run), {
    id: "workflow",
    header: "Workflow",
    cell: ({ row, getValue }) => <Link className="run-link" to={`/run/${row.original.run.id}`}>{getValue()} <ArrowUpRight size={13} /></Link>,
  }),
  column.accessor(({ run }) => run.conclusion ?? run.status, {
    id: "status",
    header: "Status",
    cell: ({ row }) => <Status item={row.original.run} />,
  }),
  column.accessor(({ run }) => run.head_sha.slice(0, 7), {
    id: "commit",
    header: "Commit",
    cell: ({ row, getValue }) => <Link className="commit-pill" to={`/commit/${row.original.run.head_sha}`}><code>{getValue()}</code></Link>,
  }),
  column.accessor(({ run, timing }) => run.status === "completed" ? timing?.wallSeconds ?? activityDuration(run) : undefined, {
    id: "duration",
    header: "Wall",
    cell: ({ getValue }) => seconds(getValue()),
  }),
  column.accessor(({ timing }) => timing?.runnerSeconds ?? undefined, {
    id: "runner",
    header: "Runner",
    cell: ({ getValue }) => seconds(getValue()),
  }),
  column.accessor(({ timing }) => timing?.queueSeconds ?? undefined, {
    id: "queue",
    header: "Queue",
    cell: ({ getValue }) => seconds(getValue()),
  }),
  column.accessor(({ timing }) => timing?.parallelEfficiency ?? undefined, {
    id: "efficiency",
    header: "Parallel",
    cell: ({ row, getValue }) => {
      const eff = getValue();
      const peak = row.original.timing?.peakJobs;
      if (eff == null && peak == null) return "—";
      return `${eff != null ? percent(eff) : "—"}${peak != null ? ` · ${peak}j` : ""}`;
    },
  }),
  column.accessor(({ timing }) => timing?.cacheAttempts ? (timing.cacheHits ?? 0) / timing.cacheAttempts : undefined, {
    id: "cache",
    header: "Build Cache",
    cell: ({ row }) => {
      const t = row.original.timing;
      return t?.cacheAttempts ? `${ratioPct(t.cacheHits, t.cacheAttempts)} (${t.cacheHits ?? 0}/${t.cacheAttempts})` : "—";
    },
  }),
  column.accessor(({ timing }) => timing?.nxTotal ? (timing.nxHits ?? 0) / timing.nxTotal : undefined, {
    id: "nx",
    header: "Nx Replay",
    cell: ({ row }) => {
      const t = row.original.timing;
      return t?.nxTotal ? `${ratioPct(t.nxHits, t.nxTotal)} (${t.nxHits ?? 0}/${t.nxTotal})` : "—";
    },
  }),
  column.accessor(({ run }) => Date.parse(run.created_at), {
    id: "started",
    header: "Started",
    cell: ({ getValue }) => `${shortDate.format(getValue())} · ${shortTime.format(getValue())}`,
  }),
];

function RunsTable({ runs, timings, limit = 16 }: { runs: Run[]; timings: Map<string, Timing>; limit?: number }) {
  const data = useMemo(() => runs.map((run) => ({ run, timing: timings.get(String(run.id)) })), [runs, timings]);
  const table = useReactTable({ data, columns: runColumns, getCoreRowModel: getCoreRowModel(), getSortedRowModel: getSortedRowModel() });
  return (
    <div className="table-scroll">
      <table>
        <thead>
          {table.getHeaderGroups().map((group) => (
            <tr key={group.id}>
              {group.headers.map((header) => {
                const sort = header.column.getIsSorted();
                return (
                  <th key={header.id} aria-sort={sort === "asc" ? "ascending" : sort === "desc" ? "descending" : "none"}>
                    <button onClick={header.column.getToggleSortingHandler()}>
                      {flexRender(header.column.columnDef.header, header.getContext())}
                      {sort === "asc" ? <ArrowUp size={12} /> : sort === "desc" ? <ArrowDown size={12} /> : null}
                    </button>
                  </th>
                );
              })}
            </tr>
          ))}
        </thead>
        <tbody>
          {table.getRowModel().rows.slice(0, limit).map((row) => (
            <tr key={row.id}>
              {row.getVisibleCells().map((cell) => <td key={cell.id}>{flexRender(cell.column.columnDef.cell, cell.getContext())}</td>)}
            </tr>
          ))}
        </tbody>
      </table>
      {!runs.length && <p className="table-empty">Workflow activity will appear here.</p>}
    </div>
  );
}

function FailureExcerptBox({
  job,
  failedStep,
  excerpt,
  runId,
  nxTasks,
}: {
  job: string;
  failedStep: string | null;
  excerpt: string | null;
  runId: string;
  nxTasks: NxTaskRecord[];
}) {
  const [showRaw, setShowRaw] = useState(false);
  const summary = useMemo(
    () => humanizeFailure({ job, failedStep, excerpt, runId, nxTasks }),
    [job, failedStep, excerpt, runId, nxTasks],
  );
  if (!excerpt && !summary.details.length) return null;
  const hasDistinctRaw = Boolean(summary.raw && summary.raw !== summary.headline);
  return (
    <div className="failure-readable">
      <p className="failure-headline">{summary.headline}</p>
      {summary.details.length > 0 && (
        <ul className="failure-bullets">
          {summary.details.map((d, i) => <li key={`${i}-${d}`}>{d}</li>)}
        </ul>
      )}
      <div className="failure-actions">
        {summary.rerun && <code className="failure-rerun">rerun: {summary.rerun}</code>}
        {hasDistinctRaw && (
          <button type="button" className="raw-toggle" onClick={() => setShowRaw((v) => !v)}>
            {showRaw ? "Hide raw log" : "Raw log"}
          </button>
        )}
      </div>
      {showRaw && summary.raw && <pre className="failure-excerpt">{summary.raw}</pre>}
    </div>
  );
}

function FailureAlerts({ jobs, runs, nxTasks = [] }: { jobs: JobMetric[]; runs: Run[]; nxTasks?: NxTaskRecord[] }) {
  const runById = useMemo(() => new Map(runs.map((r) => [String(r.id), r])), [runs]);
  const failed = useMemo(
    () => jobs.filter((j) => j.conclusion === "failure" || j.conclusion === "timed_out").slice(0, 6),
    [jobs],
  );
  if (!failed.length) return null;
  return (
    <section className="panel failure-panel" aria-label="Failure diagnosis">
      <div className="panel-heading">
        <div>
          <h2><AlertTriangle size={17} className="rose" /> Failure diagnosis</h2>
          <p>Human-readable cause, failing step, and rerun hint for recent red jobs.</p>
        </div>
        <span className="counter">{failed.length} failed job{failed.length === 1 ? "" : "s"}</span>
      </div>
      <div className="failure-grid">
        {failed.map((item) => {
          const run = runById.get(item.runId);
          return (
            <article className="failure-card" key={`${item.runId}-${item.job}`}>
              <div className="failure-head">
                <div>
                  <Link className="run-link" to={`/run/${item.runId}`}>
                    {run ? `${runTitle(run)} · ` : ""}{item.job} <ArrowUpRight size={13} />
                  </Link>
                  <p className="failure-meta">
                    {item.failedStep ? <>Step <strong>{item.failedStep}</strong> · </> : null}
                    {seconds(item.secs)}
                    {run ? <> · <code>{run.head_sha.slice(0, 7)}</code></> : null}
                  </p>
                </div>
                <Status item={{ conclusion: item.conclusion }} />
              </div>
              <FailureExcerptBox
                job={item.job}
                failedStep={item.failedStep}
                excerpt={item.excerpt}
                runId={item.runId}
                nxTasks={nxTasks}
              />
            </article>
          );
        })}
      </div>
    </section>
  );
}

function RunInspector({
  runId,
  runs,
  snapshot,
}: {
  runId: string;
  runs: Run[];
  snapshot?: Snapshot;
}) {
  const read = useCallback((signal: AbortSignal) => readJobs(runId, signal), [runId]);
  const { value, unavailable } = usePolling(read, 180_000);
  const run = runs.find((entry) => String(entry.id) === runId);
  const timing = snapshot?.runs.find((t) => t.runId === runId);
  const ledgerJobs = useMemo(() => (snapshot?.jobs ?? []).filter((j) => j.runId === runId), [snapshot, runId]);
  const layers = useMemo(() => (snapshot?.cacheLayers ?? []).filter((c) => c.runId === runId), [snapshot, runId]);
  const misses = useMemo(() => (snapshot?.nxMisses ?? []).filter((m) => m.runId === runId), [snapshot, runId]);
  const slowSteps = useMemo(() => (snapshot?.slowSteps ?? []).filter((s) => s.runId === runId), [snapshot, runId]);
  const subSteps = useMemo(() => (snapshot?.subSteps ?? []).filter((s) => s.runId === runId), [snapshot, runId]);
  const tests = useMemo(() => (snapshot?.tests ?? []).filter((t) => t.runId === runId), [snapshot, runId]);
  const runBreakdown = useMemo(
    () => (timing ? buildWallTimeBreakdown(timing, ledgerJobs, slowSteps) : null),
    [timing, ledgerJobs, slowSteps],
  );
  const stageDetails = useMemo(
    () => (timing ? buildRunStageDetails({ run: timing, jobs: ledgerJobs, slowSteps, subSteps }) : []),
    [timing, ledgerJobs, slowSteps, subSteps],
  );
  const [selectedStage, setSelectedStage] = useState<string | null>(null);
  const [selectedPhase, setSelectedPhase] = useState<WallPhaseId | null>(null);
  const activeStageDetail = stageDetails.find((s) => s.stage === selectedStage) ?? stageDetails[0] ?? null;
  const liveJobs = (value?.jobs ?? []).filter((j) => j.conclusion !== "skipped");
  const ledgerByJob = useMemo(() => {
    const map = new Map<string, JobMetric>();
    for (const j of ledgerJobs) {
      map.set(j.job, j);
      const afterSlash = j.job.includes(" / ") ? j.job.split(" / ").slice(1).join(" / ") : j.job;
      if (!map.has(afterSlash)) map.set(afterSlash, j);
    }
    return map;
  }, [ledgerJobs]);
  const failedLedger = ledgerJobs.filter((j) => j.conclusion === "failure" || j.conclusion === "timed_out");

  const runJobs = liveJobs.length
    ? liveJobs.map((lj) => {
        const suffix = lj.name.includes(" / ") ? lj.name.split(" / ").slice(1).join(" / ") : lj.name;
        return { live: lj, ledger: ledgerByJob.get(lj.name) ?? ledgerByJob.get(suffix) };
      })
    : ledgerJobs.map((j) => ({ live: undefined, ledger: j }));
  const slowStepsByJob = useMemo(() => {
    const byJob = new Map<string, Map<string, { step: string; maxS: number; totalS: number; count: number; conclusion: string | null }>>();
    for (const s of slowSteps) {
      const jobKey = parseJobName(s.job).job;
      let stepsMap = byJob.get(jobKey);
      if (!stepsMap) {
        stepsMap = new Map();
        byJob.set(jobKey, stepsMap);
      }
      const prev = stepsMap.get(s.step) ?? { step: s.step, maxS: 0, totalS: 0, count: 0, conclusion: s.conclusion };
      prev.maxS = Math.max(prev.maxS, s.durationS);
      prev.totalS += s.durationS;
      prev.count += 1;
      if (s.conclusion === "failure") prev.conclusion = "failure";
      stepsMap.set(s.step, prev);
    }
    return [...byJob.entries()].map(([jobKey, stepsMap]) => [
      jobKey,
      [...stepsMap.values()].sort((a, b) => b.maxS - a.maxS),
    ] as const);
  }, [slowSteps]);

  return (
    <section className="stack" id="run-detail">
      <div className="panel">
        <div className="panel-heading">
          <div>
            <h2>{run ? runTitle(run) : timing?.workflow ?? `Run ${runId}`}</h2>
            <p>
              Run <code>{runId}</code>
              {run ? <> · Commit <Link className="run-link" to={`/commit/${run.head_sha}`}><code>{run.head_sha.slice(0, 7)}</code></Link></> : null}
              {timing?.criticalPathJob ? <> · Critical path: <strong>{timing.criticalPathJob}</strong> ({seconds(timing.criticalPathSeconds)})</> : null}
            </p>
          </div>
          <div className="inline-actions">
            {run && <Status item={run} />}
            <a className="button" href={`https://github.com/${repository}/actions/runs/${runId}`}>Open in GitHub <ArrowUpRight size={15} /></a>
          </div>
        </div>
        <div className="mini-kpis">
          <div><span>Wall time</span><strong>{seconds(timing?.wallSeconds ?? (run ? activityDuration(run) : null))}</strong></div>
          <div><span>Runner sum</span><strong>{seconds(timing?.runnerSeconds)}</strong></div>
          <div><span>Queue sum (all jobs)</span><strong>{seconds(timing?.queueSeconds)}</strong></div>
          <div><span>Parallel efficiency</span><strong>{timing?.parallelEfficiency != null ? percent(timing.parallelEfficiency) : "—"}</strong></div>
          <div><span>Peak / Avg jobs</span><strong>{timing?.peakJobs ?? "—"} / {timing?.avgJobs != null ? timing.avgJobs.toFixed(1) : "—"}</strong></div>
          <div><span>Build cache</span><strong>{timing?.cacheAttempts ? `${ratioPct(timing.cacheHits, timing.cacheAttempts)} (${timing.cacheHits ?? 0}/${timing.cacheAttempts})` : "—"}</strong></div>
          <div><span>Nx replay</span><strong>{timing?.nxTotal ? `${ratioPct(timing.nxHits, timing.nxTotal)} (${timing.nxHits ?? 0}/${timing.nxTotal})` : "—"}</strong></div>
        </div>
        {runBreakdown && (
          <div className="wall-decomp">
            <div className="wall-bar" role="img" aria-label={`Wall time ${seconds(runBreakdown.wallS)} breakdown`}>
              {WALL_PHASES.filter((p) => runBreakdown[p.id] > 0.5).map((part) => (
                <button
                  key={part.id}
                  type="button"
                  className={`wall-seg-btn${selectedPhase === part.id ? " active" : ""}`}
                  style={{ width: `${(runBreakdown[part.id] / runBreakdown.wallS) * 100}%`, background: part.color }}
                  title={`${part.label}: ${seconds(runBreakdown[part.id])} (${Math.round((runBreakdown[part.id] / runBreakdown.wallS) * 100)}%) — click to filter steps`}
                  onClick={() => setSelectedPhase((cur) => (cur === part.id ? null : part.id))}
                />
              ))}
            </div>
            <div className="wall-legend">
              {WALL_PHASES.map((part) => (
                <button
                  key={part.id}
                  type="button"
                  className={`legend-chip${selectedPhase === part.id ? " active" : ""}`}
                  onClick={() => setSelectedPhase((cur) => (cur === part.id ? null : part.id))}
                >
                  <i style={{ background: part.color }} />
                  {part.label} <strong>{seconds(runBreakdown[part.id])}</strong> ({Math.round((runBreakdown[part.id] / runBreakdown.wallS) * 100)}%)
                </button>
              ))}
            </div>
            {runBreakdown.criticalStages.length > 0 && (
              <div className="table-scroll" style={{ marginTop: 6 }}>
                <table className="table-compact">
                  <thead>
                    <tr>
                      <th>Critical stage (click to inspect)</th>
                      <th>Checkout</th>
                      <th>Setup Job</th>
                      <th>Install Deps</th>
                      <th>Cache</th>
                      <th>Build &amp; Tests</th>
                      <th>Stage Total</th>
                    </tr>
                  </thead>
                  <tbody>
                    {runBreakdown.criticalStages.map((st, idx) => {
                      const isActive = activeStageDetail?.stage === st.label;
                      return (
                        <tr
                          key={`${st.label}-${idx}`}
                          className={`clickable-row${isActive ? " row-active" : ""}`}
                          onClick={() => setSelectedStage(st.label)}
                        >
                          <td><code>{st.label}</code></td>
                          <td>{seconds(st.checkoutS)}</td>
                          <td>{seconds(st.setupJobS)}</td>
                          <td>{seconds(st.installDepsS)}</td>
                          <td>{seconds(st.cacheS)}</td>
                          <td>{seconds(st.buildTestsS)}</td>
                          <td><strong>{seconds(st.secs)}</strong></td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
            {activeStageDetail && (
              <div className="inline-drill">
                <div className="job-subhead">
                  <strong>
                    {activeStageDetail.job} · {seconds(activeStageDetail.secs)}
                    {selectedPhase ? ` (filtered: ${WALL_PHASES.find((p) => p.id === selectedPhase)?.label})` : ""}
                  </strong>
                  <span>
                    {activeStageDetail.queuedS != null ? `Queue ${seconds(activeStageDetail.queuedS)} · ` : ""}
                    {activeStageDetail.steps.length} top-level steps
                  </span>
                </div>
                <div className="step-drill-list">
                  {activeStageDetail.steps
                    .filter((s) => !selectedPhase || s.phase === selectedPhase)
                    .map((s) => {
                      const phaseMeta = WALL_PHASES.find((p) => p.id === s.phase);
                      return (
                        <div className="step-drill-item" key={s.step}>
                          <div className="step-drill-row">
                            <span className="step-drill-name">
                              <i className="dot" style={{ background: phaseMeta?.color ?? "#8c96ab" }} />
                              {stepLabel(s.step)}
                            </span>
                            <span className="step-drill-meta">{phaseMeta?.label} · <strong>{seconds(s.durationS)}</strong></span>
                          </div>
                          <div className="prop-bar"><div style={{ width: `${Math.min(100, (s.durationS / Math.max(activeStageDetail.secs, 1)) * 100)}%`, background: phaseMeta?.color ?? "#8c96ab" }} /></div>
                          {s.subSteps.length > 0 && (
                            <ul className="substep-list">
                              {s.subSteps.map((sub, i) => (
                                <li key={`${sub.name}-${i}`}>
                                  <span>{sub.name}</span>
                                  <strong>{sub.durationS.toFixed(1)}s</strong>
                                </li>
                              ))}
                            </ul>
                          )}
                        </div>
                      );
                    })}
                  {(!selectedPhase || selectedPhase === "otherShortS") && activeStageDetail.residualS > 0.5 && (
                    <div className="step-drill-item">
                      <div className="step-drill-row">
                        <span className="step-drill-name"><i className="dot" style={{ background: "#8c96ab" }} />Short &lt;5s / post-job steps</span>
                        <span className="step-drill-meta">Other / &lt;5s · <strong>{seconds(activeStageDetail.residualS)}</strong></span>
                      </div>
                    </div>
                  )}
                </div>
              </div>
            )}
          </div>
        )}
      </div>

      {failedLedger.length > 0 && <FailureAlerts jobs={failedLedger} runs={runs} nxTasks={snapshot?.nxTasks} />}

      {unavailable && <p className="notice">Live GitHub job status is temporarily unavailable; ledger telemetry is still shown.</p>}

      <div className="charts">
        <section className="panel">
          <div className="panel-heading"><div><h2>Cache layers</h2><p>Restore hits, misses, saves, and latency</p></div></div>
          {layers.length ? (
            <div className="table-scroll">
              <table>
                <thead><tr><th>Layer</th><th>Hits</th><th>Misses</th><th>Puts</th><th>Errors</th><th>Avg Get</th><th>Max Get</th><th>Size</th></tr></thead>
                <tbody>
                  {layers.map((l) => (
                    <tr key={l.layer}>
                      <td><code>{l.layer}</code></td>
                      <td>{l.hits}</td>
                      <td>{l.misses}</td>
                      <td>{l.puts}</td>
                      <td className={l.errors ? "rose" : undefined}>{l.errors}</td>
                      <td>{l.avgGetMs != null ? `${Math.round(l.avgGetMs)} ms` : "—"}</td>
                      <td>{l.maxGetMs != null ? `${Math.round(l.maxGetMs)} ms` : "—"}</td>
                      <td>{bytesLabel(l.bytes)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : <p className="table-empty">No cache layer events recorded for this run yet.</p>}
        </section>

        <section className="panel">
          <div className="panel-heading"><div><h2>Nx miss reasons &amp; E2E</h2><p>Why tasks executed instead of replaying</p></div></div>
          {misses.length > 0 && (
            <div className="table-scroll">
              <table>
                <thead><tr><th>Job</th><th>Miss reason</th><th>Tasks</th></tr></thead>
                <tbody>
                  {misses.map((m, idx) => (
                    <tr key={`${m.job ?? "all"}-${m.reason}-${idx}`}>
                      <td>{m.job ?? "—"}</td>
                      <td><code>{m.reason}</code></td>
                      <td>{m.count}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {tests.length > 0 && (
            <div className="table-scroll">
              <table>
                <thead><tr><th>Harness</th><th>Platform</th><th>Units</th><th>Failed</th><th>Warnings</th><th>Duration</th></tr></thead>
                <tbody>
                  {tests.map((t, i) => (
                    <tr key={`${t.harness}-${t.platform}-${i}`}>
                      <td>{t.harness ?? "—"}</td>
                      <td>{t.platform ?? "—"}</td>
                      <td>{t.units}</td>
                      <td className={t.failedUnits ? "rose" : undefined}>{t.failedUnits}</td>
                      <td>{t.warnings}</td>
                      <td>{seconds(t.durationS)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {!misses.length && !tests.length && <p className="table-empty">No Nx miss reasons or test summaries stored for this run.</p>}
        </section>
      </div>

      <section className="panel">
        <div className="panel-heading"><div><h2>Jobs &amp; runner resources</h2><p>{runJobs.length} jobs in this run</p></div></div>
        <div className="job-card-grid">
          {runJobs.map(({ live, ledger }) => {
            const name = live?.name ?? ledger?.job ?? "job";
            const secs = ledger?.secs ?? (live?.completed_at && live?.started_at ? (Date.parse(live.completed_at) - Date.parse(live.started_at)) / 1000 : null);
            const statusItem = live ?? { conclusion: ledger?.conclusion ?? null };
            return (
              <article className="job-mini-card" key={name}>
                <div className="failure-head">
                  <div>
                    {live ? <a className="run-link" href={live.html_url}>{name} <ArrowUpRight size={12} /></a> : <strong>{name}</strong>}
                    <p className="failure-meta">
                      Took {seconds(secs)} · Queue {seconds(ledger?.queuedS)}
                      {ledger?.slowestStep ? <> · Slowest <strong>{ledger.slowestStep}</strong> ({seconds(ledger.slowestStepS)})</> : null}
                    </p>
                  </div>
                  <Status item={statusItem} />
                </div>
                <div className="job-badge-row">
                  <span>CPU {ledger?.cpuAvg != null ? `${Math.round(ledger.cpuAvg)}% / ${Math.round(ledger.cpuMax ?? ledger.cpuAvg)}%` : "—"}</span>
                  <span>Mem {ledger?.memPeakMb != null ? `${Math.round(ledger.memPeakMb)} MB` : "—"}</span>
                  <span>Cache {ledger?.cacheAttempts ? `${ratioPct(ledger.cacheHits, ledger.cacheAttempts)} (${ledger.cacheHits ?? 0}/${ledger.cacheAttempts})` : "—"}</span>
                  <span>Nx {ledger?.nxTotal ? `${ratioPct(ledger.nxHits, ledger.nxTotal)} (${ledger.nxHits ?? 0}/${ledger.nxTotal})` : "—"}</span>
                </div>
              </article>
            );
          })}
          {!runJobs.length && <p className="table-empty">No job rows found for this run.</p>}
        </div>
      </section>

      {slowStepsByJob.length > 0 && (
        <div className="job-split-grid">
          {slowStepsByJob.map(([jobName, steps]) => (
            <section className="panel" key={jobName}>
              <div className="panel-heading">
                <div><h2>{jobName} · slowest steps</h2><p>{steps.length} step{steps.length === 1 ? "" : "s"} &ge; 5s</p></div>
              </div>
              <div className="table-scroll">
                <table>
                  <thead><tr><th>Step</th><th>Status</th><th>Max</th></tr></thead>
                  <tbody>
                    {steps.map((s) => (
                      <tr key={s.step}>
                        <td className="step-cell" title={s.step}>{stepLabel(s.step)}{s.count > 1 ? ` ×${s.count}` : ""}</td>
                        <td><Status item={{ conclusion: s.conclusion }} /></td>
                        <td>{seconds(s.maxS)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </section>
          ))}
        </div>
      )}
    </section>
  );
}

type NativePlatform = "ios-simulator" | "android";
type Skin = "tamagui" | "orca";
const nativeLabels = {
  "ios-simulator": { name: "iOS Simulator", metric: "ios.captureGapP95Ms", frameMetric: "ios.capturedFrames", title: "Capture gap p95", unit: "ms" },
  android: { name: "Android", metric: "android.frameP95Ms", frameMetric: "android.frames", title: "Frame time p95", unit: "ms" },
} as const;

type ScreenRow = {
  screen: string;
  iosGapMs: number | null;
  iosFrames: number | null;
  androidP95Ms: number | null;
  androidJankyPct: number | null;
  tamaguiCommits: number | null;
  orcaCommits: number | null;
  maxCommits: number | null;
};

const SCREEN_ALIASES: Record<string, string> = {
  "leetcode/library": "home",
  "shell/blind75": "blind75",
  "leetcode/collection": "leetcode-collection",
  "leetcode/[id]": "leetcode-editor",
  "tamil-writing/index": "tamil-library",
  "tamil-writing/write/[subjectId]": "tamil-write",
  "tamil-writing/tracks/[trackId]": "tamil-tracks",
  "tamil-writing/review": "tamil-review",
  "coding-agent/index": "coding-agent",
  "dashboards/index": "dashboards",
  "settings/index": "settings",
};

function canonicalScreen(name: string): string {
  return SCREEN_ALIASES[name] ?? name;
}

function buildScreenMatrix(frames: Frame[], react: ReactCommit[]): ScreenRow[] {
  const byScreen = new Map<string, ScreenRow>();
  const ensure = (name: string): ScreenRow => {
    let row = byScreen.get(name);
    if (!row) {
      row = {
        screen: name,
        iosGapMs: null,
        iosFrames: null,
        androidP95Ms: null,
        androidJankyPct: null,
        tamaguiCommits: null,
        orcaCommits: null,
        maxCommits: null,
      };
      byScreen.set(name, row);
    }
    return row;
  };
  const sortedFrames = [...frames].sort((a, b) => Date.parse(b.recordedAt) - Date.parse(a.recordedAt));
  for (const f of sortedFrames) {
    const row = ensure(canonicalScreen(f.journey));
    if (f.platform === "ios-simulator" && f.metric === "ios.captureGapP95Ms" && row.iosGapMs == null) row.iosGapMs = f.value;
    if (f.platform === "ios-simulator" && f.metric === "ios.capturedFrames" && row.iosFrames == null) row.iosFrames = f.value;
    if (f.platform === "android" && f.metric === "android.frameP95Ms" && row.androidP95Ms == null) row.androidP95Ms = f.value;
    if (f.platform === "android" && f.metric === "android.jankyPct" && row.androidJankyPct == null) row.androidJankyPct = f.value;
  }
  const sortedReact = [...react].sort((a, b) => Date.parse(b.recordedAt) - Date.parse(a.recordedAt));
  for (const r of sortedReact) {
    const s = canonicalScreen(screenOf(r));
    const row = ensure(s);
    if (r.maxCommits != null && row.maxCommits == null) row.maxCommits = r.maxCommits;
    if (r.skin === "tamagui") row.tamaguiCommits = Math.max(row.tamaguiCommits ?? 0, r.commits);
    if (r.skin === "orca") row.orcaCommits = Math.max(row.orcaCommits ?? 0, r.commits);
  }
  return [...byScreen.values()].sort((a, b) => {
    const aHasFrame = a.iosGapMs != null || a.androidP95Ms != null ? 0 : 1;
    const bHasFrame = b.iosGapMs != null || b.androidP95Ms != null ? 0 : 1;
    if (aHasFrame !== bHasFrame) return aHasFrame - bHasFrame;
    return (b.tamaguiCommits ?? 0) - (a.tamaguiCommits ?? 0) || a.screen.localeCompare(b.screen);
  });
}

function Dashboard() {
  const location = useLocation();
  const { id, sha } = useParams();
  const [period, setPeriod] = useState("30");
  const [platform, setPlatform] = useState<NativePlatform>("ios-simulator");
  const [skin, setSkin] = useState<Skin>("tamagui");
  const [selectedJourney, setSelectedJourney] = useState<string>("all");
  const [selectedReactScreen, setSelectedReactScreen] = useState<string>("tamil-review");
  const [interaction, setInteraction] = useState<string>("reveal");
  const [timedScreen, setTimedScreen] = useState<string | null>(null);
  const [screenFilter, setScreenFilter] = useState<string>("all");
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const runPoll = usePolling(readRuns, 100_000);
  const { value: snapshot, unavailable: snapshotUnavailable } = usePolling(readSnapshot, 80_000);
  const allRuns = runPoll.value?.workflow_runs ?? emptyRuns;
  const anchor = Math.max(
    ...allRuns.map((run) => Date.parse(run.created_at)),
    ...(snapshot?.frames.map((frame) => Date.parse(frame.recordedAt)) ?? [0]),
    ...(snapshot?.react.map((item) => Date.parse(item.recordedAt)) ?? [0]),
  );
  const since = anchor - Number(period) * 86_400_000;
  const runs = useMemo(
    () => allRuns.filter((run) => Date.parse(run.created_at) >= since && run.conclusion !== "skipped"),
    [allRuns, since],
  );
  const timings = useMemo(() => new Map(snapshot?.runs.map((run) => [run.runId, run])), [snapshot]);
  const activityRuns = useMemo(
    () => runs.filter((run) => !sha || run.head_sha === sha).sort((a, b) => priority(a) - priority(b)),
    [runs, sha],
  );

  // Determine active view from route
  const activeTab: "overview" | "ci" | "screens" | "runs" | "runners" =
    location.pathname.startsWith("/ci") ? "ci"
      : location.pathname.startsWith("/screens") ? "screens"
        : location.pathname.startsWith("/runners") ? "runners"
          : location.pathname.startsWith("/run") ? "runs"
            : "overview";

  // App Performance across ALL screens
  const periodFrames = useMemo(
    () => (snapshot?.frames ?? []).filter((f) => Date.parse(f.recordedAt) >= since),
    [snapshot, since],
  );
  const periodReact = useMemo(
    () => (snapshot?.react ?? []).filter((r) => Date.parse(r.recordedAt) >= since),
    [snapshot, since],
  );
  const screenMatrix = useMemo(() => buildScreenMatrix(periodFrames, periodReact), [periodFrames, periodReact]);
  const traces = snapshot?.traces ?? [];
  const screenLoads = useMemo(() => screenTimings(traces), [traces]);
  const activeTimedScreen = timedScreen && screenLoads.some((row) => row.screen === timedScreen) ? timedScreen : screenLoads[0]?.screen ?? null;
  const slowCalls = useMemo(() => slowestCalls(traces), [traces]);
  const frameJourneys = useMemo(
    () => [...new Set(periodFrames.map((f) => f.journey))].sort(),
    [periodFrames],
  );
  const activeJourney = selectedJourney !== "all" && frameJourneys.includes(selectedJourney)
    ? selectedJourney
    : frameJourneys[0] ?? "tamil-review";

  const native = nativeLabels[platform];
  const journeyFrames = periodFrames.filter((f) => f.platform === platform && f.metric === native.metric && f.journey === activeJourney);
  const frameVersion = journeyFrames[0]?.journeyVersion;
  const frameTrendPoints: [number, number][] = journeyFrames
    .filter((p) => p.journeyVersion === frameVersion)
    .map<[number, number]>((p) => [Date.parse(p.recordedAt), p.value])
    .sort(([a], [b]) => a - b);

  const reactScreens = useMemo(
    () => [...new Set(periodReact.map((r) => canonicalScreen(screenOf(r))))].sort(),
    [periodReact],
  );
  const activeReactScreen = reactScreens.includes(selectedReactScreen) ? selectedReactScreen : reactScreens[0] ?? "tamil-review";
  const screenInteractions = useMemo(
    () => [...new Set(periodReact.filter((r) => canonicalScreen(screenOf(r)) === activeReactScreen).map((r) => r.interaction))],
    [periodReact, activeReactScreen],
  );
  const activeInteraction = screenInteractions.includes(interaction) ? interaction : screenInteractions[0] ?? "mount";
  const reactMeasurements = periodReact.filter((r) => canonicalScreen(screenOf(r)) === activeReactScreen && r.skin === skin);
  const commitPoints = reactMeasurements
    .filter((r) => r.interaction === activeInteraction)
    .map<[number, number]>((r) => [Date.parse(r.recordedAt), r.commits])
    .sort(([a], [b]) => a - b);

  // Screen comparison bar groups
  const frameBarGroups: BarGroup[] = useMemo(
    () => screenMatrix
      .filter((s) => s.iosGapMs != null || s.androidP95Ms != null)
      .slice(0, 14)
      .map((s) => ({
        label: journeyLabel(s.screen),
        values: [
          { name: "iOS Gap p95", value: s.iosGapMs, color: "#b4a1ff" },
          { name: "Android p95", value: s.androidP95Ms, color: "#6ee7c0" },
        ],
      })),
    [screenMatrix],
  );

  const reactBarGroups: BarGroup[] = useMemo(
    () => screenMatrix
      .filter((s) => s.tamaguiCommits != null || s.orcaCommits != null)
      .slice(0, 14)
      .map((s) => ({
        label: s.screen.replace(/^[^/]+\//, ""),
        values: [
          { name: "Tamagui", value: s.tamaguiCommits, color: "#6ee7c0" },
          { name: "Orca", value: s.orcaCommits, color: "#f3c878" },
        ],
      })),
    [screenMatrix],
  );

  const filteredMatrix = useMemo(() => {
    if (screenFilter === "all") return screenMatrix;
    if (screenFilter === "native") return screenMatrix.filter((s) => s.iosGapMs != null || s.androidP95Ms != null);
    return screenMatrix.filter((s) => s.screen.startsWith(screenFilter));
  }, [screenMatrix, screenFilter]);

  const latestRun = activityRuns.find((run) => run.status === "completed") ?? activityRuns[0];
  const inspectRunId = id ?? selectedRunId ?? (latestRun ? String(latestRun.id) : snapshot?.runs[0]?.runId ?? "");

  const commitWorkflows = useMemo(() => {
    if (!sha) return [];
    const byKind = new Map<string, Run>();
    for (const r of activityRuns) {
      const kind = runTitle(r);
      if (!byKind.has(kind)) byKind.set(kind, r);
    }
    return [...byKind.values()];
  }, [sha, activityRuns]);

  return (
    <MotionConfig reducedMotion="user">
      <header className="top">
        <div className="top-inner">
          <div className="brand-nav">
            <Link to="/" className="brand">
              <span className="logo"><Orbit size={20} /></span>
              <span>CI Observatory</span>
            </Link>
            <nav className="nav-tabs" aria-label="Dashboard sections">
              <Link to={sha ? `/commit/${sha}` : "/"} className={activeTab === "overview" ? "nav-active" : undefined}>Overview</Link>
              <Link to="/ci" className={activeTab === "ci" ? "nav-active" : undefined}>CI &amp; Cache</Link>
              <Link to="/screens" className={activeTab === "screens" ? "nav-active" : undefined}>App Screens</Link>
              <Link to={inspectRunId ? `/run/${inspectRunId}` : "/runs"} className={activeTab === "runs" ? "nav-active" : undefined}>Runs &amp; Jobs</Link>
              <Link to="/runners" className={activeTab === "runners" ? "nav-active" : undefined}>Runners</Link>
            </nav>
          </div>
          <div className="top-actions">
            <span className="live"><i />{preview ? "Recorded preview" : import.meta.env.DEV ? "Dev server · no sign-in" : runPoll.unavailable ? "Refresh delayed" : "Auto-refresh"}</span>
            <a href={snapshotUrl} className="icon-link" aria-label="Download metrics JSON" title="Download metrics JSON"><ArrowDownToLine size={17} /></a>
            <a href={`https://github.com/${repository}/actions`} className="button top-github">GitHub Actions <ArrowUpRight size={14} /></a>
          </div>
        </div>
      </header>

      <main>
        <motion.section className="intro" initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.35 }}>
          <div>
            <p className="eyebrow"><GitBranch size={14} /> MOBILE LEARNING APP <span>/</span> {sha ? `COMMIT ${sha.slice(0, 7).toUpperCase()}` : "DEV"}</p>
            <h1>{activeTab === "ci" ? "CI Pipeline & Cache Health" : activeTab === "screens" ? "App Screen Performance" : activeTab === "runs" ? "Run & Job Inspector" : activeTab === "runners" ? "Runner report" : "Dev Pipeline Health"}</h1>
            <p>
              {sha ? <>Scoped to commit <code>{sha.slice(0, 7)}</code> · <Link className="run-link" to="/">Show all commits</Link></>
                : activeTab === "runners" ? "What every runner did during one CI run: its budgets against the run before, where the time went, and how busy each machine was."
                  : "Current run status, failures, bottlenecks and cache evidence. Use App Screens for benchmarks or Runs & Jobs for run details."}
            </p>
          </div>
          {activeTab === "screens" || activeTab === "runs" ? <Tabs label="Date range" value={period} options={[["7", "7 days"], ["14", "14 days"], ["30", "30 days"]]} onChange={setPeriod} /> : null}
        </motion.section>

        {(snapshotUnavailable || runPoll.unavailable) && activeTab !== "runners" && (
          <p className="notice">Some live GitHub API calls are delayed. Ledger metrics are shown below.</p>
        )}

        {commitWorkflows.length > 0 && (
          <section className="commit-strip" aria-label="Commit workflows">
            {commitWorkflows.map((w) => (
              <Link key={w.id} to={`/run/${w.id}`} className="commit-chip">
                <span>{runTitle(w)}</span>
                <Status item={w} />
              </Link>
            ))}
          </section>
        )}

        {activeTab === "overview" && (
          <div className="stack">
            <CurrentPipeline runs={allRuns} snapshot={snapshot} sha={sha} />
            <CostPanel />
          </div>
        )}

        {activeTab === "ci" && (
          <div className="stack">
            <CurrentPipeline runs={allRuns} snapshot={snapshot} sha={sha} />
            <JobGroupsPanel />
            <CostPanel />
          </div>
        )}

        {activeTab === "screens" && (
          <div className="stack">
            <div className="charts">
              <section className="panel">
                <div className="panel-heading">
                  <div><h2>Native frame benchmark</h2><p>{journeyLabel(activeJourney)} · {native.name} · {native.title}</p></div>
                  <Tabs<NativePlatform> label="Native platform" value={platform} options={[["ios-simulator", "iOS"], ["android", "Android"]]} onChange={setPlatform} />
                </div>
                <div className="pill-row">
                  {frameJourneys.map((j) => (
                    <button key={j} type="button" className={j === activeJourney ? "pill active" : "pill"} onClick={() => setSelectedJourney(j)}>
                      {journeyLabel(j)}
                    </button>
                  ))}
                </div>
                <Trend points={frameTrendPoints} color="#b4a1ff" unit="ms" label={`${journeyLabel(activeJourney)} ${native.title}`} empty={`Awaiting ${native.name} measurements for ${journeyLabel(activeJourney)}.`} />
              </section>

              <section className="panel">
                <div className="panel-heading">
                  <div><h2>React screen commits</h2><p>{activeReactScreen} · {activeInteraction}</p></div>
                  <Tabs<Skin> label="React skin" value={skin} options={[["tamagui", "Tamagui"], ["orca", "Orca"]]} onChange={setSkin} />
                </div>
                <div className="pill-row">
                  {reactScreens.slice(0, 12).map((s) => (
                    <button key={s} type="button" className={s === activeReactScreen ? "pill active" : "pill"} onClick={() => setSelectedReactScreen(s)}>
                      {s.replace(/^[^/]+\//, "")}
                    </button>
                  ))}
                </div>
                {screenInteractions.length > 1 && (
                  <div className="commit-list">
                    {screenInteractions.map((item) => {
                      const pt = reactMeasurements.find((m) => m.interaction === item);
                      return (
                        <button key={item} aria-pressed={item === activeInteraction} onClick={() => setInteraction(item)}>
                          <span>{item}</span>
                          <strong>{pt?.commits ?? "—"}</strong>
                        </button>
                      );
                    })}
                  </div>
                )}
                <Trend points={commitPoints} color="#6ee7c0" unit="" label={`${activeReactScreen} (${activeInteraction})`} empty={`Awaiting ${skin} measurements for ${activeReactScreen}.`} />
              </section>
            </div>

            <div className="charts">
              <section className="panel">
                <div className="panel-heading"><div><h2>Native frame comparison</h2><p>Capture gap p95 / frame p95 across checked screens</p></div></div>
                <BarCompare groups={frameBarGroups} unit="ms" height={230} empty="Awaiting multi-screen native frame runs." />
              </section>
              <section className="panel">
                <div className="panel-heading"><div><h2>React commits comparison</h2><p>Tamagui vs Orca settled commits (top screens)</p></div></div>
                <BarCompare groups={reactBarGroups} unit="" height={230} empty="Awaiting multi-screen React measurements." />
              </section>
            </div>

            <section className="panel">
              <div className="panel-heading">
                <div><h2>All screens coverage matrix</h2><p>{filteredMatrix.length} screens measured across simulator &amp; React flow</p></div>
                <Tabs
                  label="Filter screens"
                  value={screenFilter}
                  options={[["all", "All"], ["native", "Simulator"], ["leetcode", "LeetCode"], ["tamil", "Tamil"], ["coding-agent", "Agent"], ["settings", "Settings"]]}
                  onChange={setScreenFilter}
                />
              </div>
              <div className="table-scroll">
                <table>
                  <thead>
                    <tr>
                      <th>Screen / Journey</th>
                      <th>iOS Gap p95</th>
                      <th>iOS Frames</th>
                      <th>Android p95</th>
                      <th>Android Janky</th>
                      <th>Tamagui Commits</th>
                      <th>Orca Commits</th>
                      <th>Budget</th>
                    </tr>
                  </thead>
                  <tbody>
                    {filteredMatrix.map((row) => (
                      <tr key={row.screen}>
                        <td>
                          <button
                            type="button"
                            className="screen-select"
                            onClick={() => {
                              if (frameJourneys.includes(row.screen)) setSelectedJourney(row.screen);
                              if (reactScreens.includes(row.screen)) setSelectedReactScreen(row.screen);
                            }}
                          >
                            <code>{row.screen}</code>
                          </button>
                        </td>
                        <td>{row.iosGapMs != null ? `${row.iosGapMs.toFixed(1)} ms` : "—"}</td>
                        <td>{row.iosFrames != null ? Math.round(row.iosFrames) : "—"}</td>
                        <td>{row.androidP95Ms != null ? `${row.androidP95Ms.toFixed(1)} ms` : "—"}</td>
                        <td>{row.androidJankyPct != null ? `${row.androidJankyPct.toFixed(1)}%` : "—"}</td>
                        <td>{row.tamaguiCommits ?? "—"}</td>
                        <td>{row.orcaCommits ?? "—"}</td>
                        <td>{row.maxCommits ?? "—"}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                {!filteredMatrix.length && <p className="table-empty">No screens match this filter.</p>}
              </div>
            </section>

            <section className="panel">
              <div className="panel-heading">
                <div><h2>Screen load timings</h2><p>First and largest contentful paint from the app, per commit; the largest paint is the last data call a screen waited for</p></div>
                <span className="counter">{screenLoads.length} screens</span>
              </div>
              {snapshot?.tracesError ? <p className="table-empty">Trace history could not be read: {snapshot.tracesError}</p> : null}
              <div className="charts">
                <div className="table-scroll">
                  <table>
                    <thead>
                      <tr><th>Screen</th><th>FCP p50</th><th>LCP p50</th><th>LCP p95</th><th>Change</th><th>Loads</th></tr>
                    </thead>
                    <tbody>
                      {screenLoads.map((row) => (
                        <tr key={row.screen}>
                          <td><button type="button" className="screen-select" onClick={() => setTimedScreen(row.screen)}><code>{row.screen}</code></button></td>
                          <td>{row.fcpP50Ms != null ? `${row.fcpP50Ms.toFixed(1)} ms` : "—"}</td>
                          <td>{row.lcpP50Ms != null ? `${row.lcpP50Ms.toFixed(1)} ms` : "—"}</td>
                          <td>{row.lcpP95Ms != null ? `${row.lcpP95Ms.toFixed(1)} ms` : "—"}</td>
                          <td>{row.lcpDeltaMs != null ? `${row.lcpDeltaMs > 0 ? "+" : ""}${row.lcpDeltaMs.toFixed(1)} ms` : "—"}</td>
                          <td>{row.calls || "—"}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                  {!screenLoads.length && <p className="table-empty">Awaiting app runs that export spans (wf test run --performance --serve).</p>}
                </div>
                <Trend points={activeTimedScreen ? lcpTrend(traces, activeTimedScreen) : []} color="#6ee7c0" unit="ms" label={activeTimedScreen ? `${activeTimedScreen} LCP p50` : ""} empty="Awaiting LCP measurements." />
              </div>
              {slowCalls.length ? (
                <div className="table-scroll">
                  <table>
                    <thead><tr><th>Slowest calls, latest commit</th><th>p50</th><th>p95</th><th>Calls</th></tr></thead>
                    <tbody>
                      {slowCalls.map((call) => (
                        <tr key={call.name}><td><code>{call.name}</code></td><td>{call.p50Ms.toFixed(1)} ms</td><td>{call.p95Ms.toFixed(1)} ms</td><td>{call.calls}</td></tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              ) : null}
            </section>
          </div>
        )}

        {activeTab === "runners" && <RunnersPage />}

        {activeTab === "runs" && (
          <div className="stack">
            {inspectRunId ? <RunInspector key={inspectRunId} runId={inspectRunId} runs={allRuns} snapshot={snapshot} /> : null}
            <section className="panel activity">
              <div className="panel-heading">
                <div><h2>Select a workflow run</h2><p>Choose any run to inspect its profile, jobs, cache layers, and failures</p></div>
                <span className="counter">{activityRuns.length} workflows</span>
              </div>
              <div className="pill-row">
                {activityRuns.slice(0, 8).map((r) => (
                  <button
                    key={r.id}
                    type="button"
                    className={String(r.id) === inspectRunId ? "pill active" : "pill"}
                    onClick={() => setSelectedRunId(String(r.id))}
                  >
                    {runTitle(r)} · {r.head_sha.slice(0, 7)}
                  </button>
                ))}
              </div>
              <RunsTable runs={activityRuns} timings={timings} limit={25} />
            </section>
          </div>
        )}

        <footer>
          <span>CI Observatory</span>
          <a href={snapshotUrl}>Metrics JSON v1 <ArrowUpRight size={13} /></a>
        </footer>
      </main>
    </MotionConfig>
  );
}

const router = createHashRouter([
  { path: "/", Component: Dashboard },
  { path: "/ci", Component: Dashboard },
  { path: "/screens", Component: Dashboard },
  { path: "/runs", Component: Dashboard },
  { path: "/run/:id", Component: Dashboard },
  { path: "/runners", Component: Dashboard },
  { path: "/runners/:runId", Component: Dashboard },
  { path: "/commit/:sha", Component: Dashboard },
]);

function SignIn({ client }: { client?: PublicClientApplication }) {
  const [error, setError] = useState(false);
  return (
    <main className="signin">
      <section className="panel">
        <span className="logo"><Orbit size={23} /></span>
        <h1>CI Observatory</h1>
        <p>Sign in with Microsoft to open the dashboard.</p>
        {client ? (
          <button
            className="button"
            onClick={() => {
              setError(false);
              void client.loginRedirect({ scopes: ["openid", "profile"] }).catch(() => setError(true));
            }}
          >
            Sign in with Microsoft <ArrowUpRight size={15} />
          </button>
        ) : <p className="notice">Microsoft sign-in has not been configured.</p>}
        {error && <p className="notice" role="alert">Sign-in could not start. Try again.</p>}
      </section>
    </main>
  );
}

async function start() {
  installDashboardTracing();
  const root = createRoot(document.getElementById("root")!);
  const showDashboard = () => root.render(<StrictMode><RouterProvider router={router} /></StrictMode>);
  // `vite` dev only: import.meta.env.DEV is false in every build, so a published page always signs in
  if (preview || import.meta.env.DEV) {
    showDashboard();
    return;
  }
  const clientId = import.meta.env.VITE_CI_DASHBOARD_ENTRA_CLIENT_ID;
  const tenantId = import.meta.env.VITE_CI_DASHBOARD_ENTRA_TENANT_ID;
  if (!clientId || !tenantId) {
    root.render(<SignIn />);
    return;
  }
  const { PublicClientApplication } = await import("@azure/msal-browser");
  const client = new PublicClientApplication({
    auth: { clientId, authority: `https://login.microsoftonline.com/${tenantId}`, redirectUri: new URL("./", document.baseURI).href },
    cache: { cacheLocation: "sessionStorage" },
  });
  try {
    await client.initialize();
    await client.handleRedirectPromise();
    if (client.getAllAccounts().length) showDashboard();
    else root.render(<SignIn client={client} />);
  } catch {
    root.render(<SignIn client={client} />);
  }
}

void start();
