import type { PublicClientApplication } from "@azure/msal-browser";
import * as ToggleGroup from "@radix-ui/react-toggle-group";
import { createColumnHelper, flexRender, getCoreRowModel, getSortedRowModel, useReactTable } from "@tanstack/react-table";
import {
  Activity, AlertTriangle, ArrowDown, ArrowDownToLine, ArrowUp, ArrowUpRight,
  CheckCircle2, Clock3, Cpu, Database, GitBranch, HardDrive, Layers3,
  MonitorSmartphone, Orbit, Sparkles, Timer, Zap,
} from "lucide-react";
import { motion, MotionConfig } from "motion/react";
import { StrictMode, useCallback, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import { createHashRouter, Link, RouterProvider, useLocation, useNavigate, useParams } from "react-router";
import { BarCompare, Trend, type BarGroup, type TrendSeries } from "./chart";
import { preview, readJobs, readRuns, readSnapshot, repository, shortDate, shortTime, snapshotUrl, usePolling } from "./data";
import {
  buildPhaseDrilldown, buildRunStageDetails, buildWallExplorer, buildWallTimeBreakdown, bytesLabel, groupJobHealth,
  humanizeFailure, journeyLabel, parseJobName, phaseLabelToCategory, ratioPct, resolveCommandRecords, screenOf,
  seconds, summarizeSetupByStage, WALL_CATEGORIES, WALL_PHASES,
  type CacheLayer, type CommandRecord, type Frame, type JobHealthSummary, type JobMetric, type NxTaskRecord,
  type ReactCommit, type Run, type Snapshot, type SubStep, type Timing, type WallCategoryId,
  type WallExplorerLevel, type WallPhaseId, type WallTimeBreakdown,
} from "../core/contracts";
import { lcpTrend, screenTimings, slowestCalls } from "../core/traces";
import { CostPanel } from "./costs";
import { CurrentPipeline } from "./current-pipeline";
import { LanesPanel } from "./lanes";
import { installDashboardTracing } from "./tracing";
import "./style.css";

const emptyRuns: Run[] = [];
const workflowColors = ["#6ee7c0", "#b4a1ff", "#f3c878", "#78b7ff", "#f5a1bc", "#9fe870"];
const activityDuration = (run: Run) => (Date.parse(run.updated_at) - Date.parse(run.created_at)) / 1000;
const percent = (ratio: number) => `${Math.round(ratio * 100)}%`;
const runTitle = (run: Run) => run.name.replaceAll("_", " ").split("+", 1)[0];
const stepLabel = (step: string) => step.replace(/@[0-9a-f]{40}\b/g, "").replace(/^Run \.\/\.github\/actions\//, "").trim();
const priority = (run: Run) => run.status !== "completed" ? 0 : run.conclusion === "failure" ? 1 : 2;
const median = (values: number[]) => {
  if (!values.length) return null;
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)];
};
const avg = (values: (number | null | undefined)[]) => {
  const valid = values.filter((v): v is number => v != null && Number.isFinite(v));
  return valid.length ? valid.reduce((a, b) => a + b, 0) / valid.length : null;
};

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

type NativeLane = "ios-simulator" | "android";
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
    if (f.lane === "ios-simulator" && f.metric === "ios.captureGapP95Ms" && row.iosGapMs == null) row.iosGapMs = f.value;
    if (f.lane === "ios-simulator" && f.metric === "ios.capturedFrames" && row.iosFrames == null) row.iosFrames = f.value;
    if (f.lane === "android" && f.metric === "android.frameP95Ms" && row.androidP95Ms == null) row.androidP95Ms = f.value;
    if (f.lane === "android" && f.metric === "android.jankyPct" && row.androidJankyPct == null) row.androidJankyPct = f.value;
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

function JobHealthCard({ summary, nxTasks = [] }: { summary: JobHealthSummary; nxTasks?: NxTaskRecord[] }) {
  return (
    <section className={`panel job-panel${summary.failed > 0 ? " job-panel-failing" : ""}`}>
      <div className="panel-heading">
        <div>
          <h2>
            {summary.job}
            {summary.workflows.map((wf) => <span className="wf-badge" key={wf}>{wf}</span>)}
          </h2>
          <p>
            {summary.passed}/{summary.runsCount} passed · Median {seconds(summary.medianSecs)} · Latest {seconds(summary.latestSecs)}
            {summary.avgQueueS != null ? <> · Queue {seconds(summary.avgQueueS)}</> : null}
          </p>
        </div>
        <div className="inline-actions">
          <Status item={{ conclusion: summary.latestConclusion }} />
          <Link className="run-link" to={`/run/${summary.latestRunId}`}>Latest run <ArrowUpRight size={13} /></Link>
        </div>
      </div>

      <div className="mini-kpis">
        <div>
          <span>Build cache</span>
          <strong>{summary.cacheAttempts ? `${ratioPct(summary.cacheHits, summary.cacheAttempts)} (${summary.cacheHits}/${summary.cacheAttempts})` : "—"}</strong>
        </div>
        <div>
          <span>Nx replay</span>
          <strong>{summary.nxTotal ? `${ratioPct(summary.nxHits, summary.nxTotal)} (${summary.nxHits}/${summary.nxTotal})` : "—"}</strong>
        </div>
        <div>
          <span>CPU avg / max</span>
          <strong>{summary.cpuAvg != null ? `${Math.round(summary.cpuAvg)}% / ${Math.round(summary.cpuMax ?? summary.cpuAvg)}%` : "—"}</strong>
        </div>
        <div>
          <span>Peak Mem</span>
          <strong>{summary.memPeakMb != null ? `${Math.round(summary.memPeakMb)} MB` : "—"}</strong>
        </div>
        <div>
          <span>Idle / Saturated</span>
          <strong>{summary.idleS != null || summary.saturatedS != null ? `${seconds(summary.idleS)} / ${seconds(summary.saturatedS)}` : "—"}</strong>
        </div>
      </div>

      {summary.nxMisses.length > 0 && (
        <div className="pill-row">
          {summary.nxMisses.map((m) => (
            <span className="miss-chip" key={m.reason}>
              <code>{m.reason}</code> · {m.count}
            </span>
          ))}
        </div>
      )}

      {summary.failures.length > 0 && (
        <div className="job-failures">
          {summary.failures.slice(0, 2).map((f) => (
            <article className="failure-card" key={`${f.runId}-${f.job}`}>
              <div className="failure-head">
                <div>
                  <Link className="run-link" to={`/run/${f.runId}`}>
                    Run <code>{f.runId}</code>{f.shard ? ` (${f.shard})` : ""} <ArrowUpRight size={12} />
                  </Link>
                  <p className="failure-meta">
                    {f.failedStep ? <>Step <strong>{f.failedStep}</strong> · </> : null}
                    {seconds(f.secs)}
                  </p>
                </div>
                <Status item={{ conclusion: f.conclusion }} />
              </div>
              <FailureExcerptBox
                job={f.job}
                failedStep={f.failedStep}
                excerpt={f.excerpt}
                runId={f.runId}
                nxTasks={nxTasks}
              />
            </article>
          ))}
        </div>
      )}

      <div className="job-split-body">
        <div className="job-subpanel">
          <div className="job-subhead"><strong>Slowest steps (&ge; 5s)</strong><span>{summary.slowSteps.length} tracked</span></div>
          {summary.slowSteps.length ? (
            <div className="table-scroll">
              <table>
                <thead><tr><th>Step</th><th>Avg</th><th>Max</th><th>Status</th></tr></thead>
                <tbody>
                  {summary.slowSteps.slice(0, 6).map((s) => (
                    <tr key={s.step}>
                      <td className="step-cell" title={s.step}>{stepLabel(s.step)}</td>
                      <td>{seconds(s.avgS)}</td>
                      <td>{seconds(s.maxS)}</td>
                      <td><Status item={{ conclusion: s.latestConclusion }} /></td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : <p className="table-empty">No steps &ge; 5s recorded for this job.</p>}
        </div>

        <div className="job-subpanel">
          <div className="job-subhead"><strong>Recent runs &amp; shards</strong><span>{summary.entries.length} executions</span></div>
          <div className="table-scroll">
            <table>
              <thead><tr><th>Run</th><th>Shard</th><th>Status</th><th>Took</th><th>Cache</th><th>Nx</th></tr></thead>
              <tbody>
                {summary.entries.slice(0, 6).map((e, idx) => (
                  <tr key={`${e.runId}-${e.job}-${idx}`}>
                    <td><Link className="run-link" to={`/run/${e.runId}`}><code>{e.runId}</code></Link></td>
                    <td>{e.shard ?? e.workflow ?? "all"}</td>
                    <td><Status item={{ conclusion: e.conclusion }} /></td>
                    <td>{seconds(e.secs)}</td>
                    <td>{e.cacheAttempts ? `${ratioPct(e.cacheHits, e.cacheAttempts)} (${e.cacheHits ?? 0}/${e.cacheAttempts})` : "—"}</td>
                    <td>{e.nxTotal ? `${ratioPct(e.nxHits, e.nxTotal)} (${e.nxHits ?? 0}/${e.nxTotal})` : "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </section>
  );
}

type DrillTarget =
  | { kind: "phase"; phase: WallPhaseId }
  | { kind: "run"; runId: string; phase?: WallPhaseId; stage?: string }
  | { kind: "stage"; stage: string };

function WallDrilldown({
  target,
  onSelect,
  breakdowns,
  runs,
  jobs,
  slowSteps,
  subSteps,
}: {
  target: DrillTarget;
  onSelect: (next: DrillTarget) => void;
  breakdowns: WallTimeBreakdown[];
  runs: Timing[];
  jobs: JobMetric[];
  slowSteps: NonNullable<Snapshot["slowSteps"]>;
  subSteps: SubStep[];
}) {
  const activePhase = target.kind === "phase" ? target.phase : target.kind === "run" ? target.phase : undefined;
  const phaseDrill = useMemo(
    () => (target.kind === "phase"
      ? buildPhaseDrilldown({ phase: target.phase, breakdowns, runs, jobs, slowSteps, subSteps })
      : null),
    [target, breakdowns, runs, jobs, slowSteps, subSteps],
  );

  const inspectedBreakdown = target.kind === "run"
    ? breakdowns.find((b) => b.runId === target.runId) ?? breakdowns[0] ?? null
    : null;
  const inspectedRunTiming = inspectedBreakdown ? runs.find((r) => r.runId === inspectedBreakdown.runId) : undefined;
  const inspectedStages = useMemo(
    () => (inspectedRunTiming ? buildRunStageDetails({ run: inspectedRunTiming, jobs, slowSteps, subSteps }) : []),
    [inspectedRunTiming, jobs, slowSteps, subSteps],
  );
  const activeRunStage = target.kind === "run"
    ? inspectedStages.find((s) => s.stage === target.stage) ?? inspectedStages[0] ?? null
    : null;

  const stageMatches = useMemo(() => {
    if (target.kind !== "stage") return [];
    const list: { runId: string; workflow: string; detail: ReturnType<typeof buildRunStageDetails>[number] }[] = [];
    for (const b of breakdowns) {
      const r = runs.find((x) => x.runId === b.runId);
      if (!r) continue;
      for (const st of buildRunStageDetails({ run: r, jobs, slowSteps, subSteps })) {
        if (st.stage === target.stage) list.push({ runId: b.runId, workflow: b.workflow, detail: st });
      }
    }
    return list;
  }, [target, breakdowns, runs, jobs, slowSteps, subSteps]);

  const stageStepRollup = useMemo(() => {
    if (target.kind !== "stage") return [];
    const map = new Map<string, { step: string; phase: WallPhaseId; count: number; totalS: number; subs: Map<string, { count: number; totalS: number }> }>();
    for (const m of stageMatches) {
      for (const s of m.detail.steps) {
        const cur = map.get(s.step) ?? { step: s.step, phase: s.phase, count: 0, totalS: 0, subs: new Map() };
        cur.count += 1;
        cur.totalS += s.durationS;
        for (const sub of s.subSteps) {
          const sv = cur.subs.get(sub.name) ?? { count: 0, totalS: 0 };
          sv.count += 1;
          sv.totalS += sub.durationS;
          cur.subs.set(sub.name, sv);
        }
        map.set(s.step, cur);
      }
    }
    return [...map.values()].sort((a, b) => b.totalS - a.totalS);
  }, [target.kind, stageMatches]);

  if (!breakdowns.length) return null;

  return (
    <section className="panel" aria-label="Granular time drill-down">
      <div className="panel-heading">
        <div>
          <h2>
            {target.kind === "phase" && <>Drill-down · {WALL_PHASES.find((p) => p.id === target.phase)?.label}</>}
            {target.kind === "run" && inspectedBreakdown && <>Drill-down · {inspectedBreakdown.workflow} ({inspectedBreakdown.runId})</>}
            {target.kind === "stage" && <>Drill-down · Stage <code>{target.stage}</code></>}
          </h2>
          <p>
            {target.kind === "phase" && phaseDrill && (
              <>
                {WALL_PHASES.find((p) => p.id === target.phase)?.hint} · Total <strong>{seconds(phaseDrill.totalS)}</strong> across {phaseDrill.runsCount} runs (avg <strong>{seconds(phaseDrill.avgS)}</strong> · {phaseDrill.pctOfWall}% of wall)
              </>
            )}
            {target.kind === "run" && inspectedBreakdown && (
              <>Click any stage in the critical path below to inspect every step and composite sub-step.</>
            )}
            {target.kind === "stage" && (
              <>{stageMatches.length} critical-path executions across recent runs. Click a run row to inspect its full chain.</>
            )}
          </p>
        </div>
        <div className="inline-actions">
          {target.kind === "run" && inspectedBreakdown && (
            <Link className="run-link" to={`/run/${inspectedBreakdown.runId}`}>Open run inspector <ArrowUpRight size={13} /></Link>
          )}
        </div>
      </div>

      <div className="pill-row">
        {WALL_PHASES.map((p) => (
          <button
            key={p.id}
            type="button"
            className={`pill drill-pill${activePhase === p.id ? " active" : ""}`}
            onClick={() => onSelect({ kind: "phase", phase: p.id })}
          >
            <i className="dot" style={{ background: p.color }} />
            {p.label}
          </button>
        ))}
        {breakdowns.slice(0, 5).map((b) => (
          <button
            key={`run-${b.runId}`}
            type="button"
            className={`pill${target.kind === "run" && inspectedBreakdown?.runId === b.runId ? " active" : ""}`}
            onClick={() => onSelect({ kind: "run", runId: b.runId })}
          >
            {b.workflow} · {seconds(b.wallS)}
          </button>
        ))}
      </div>

      {target.kind === "phase" && phaseDrill && (
        <div className="job-split-body">
          <div className="job-subpanel">
            <div className="job-subhead">
              <strong>Steps &amp; composite sub-steps</strong>
              <span>{phaseDrill.byStep.length} step types</span>
            </div>
            <div className="step-drill-list">
              {phaseDrill.byStep.length ? phaseDrill.byStep.map((s) => {
                const phaseColor = WALL_PHASES.find((p) => p.id === phaseDrill.phase)?.color ?? "#8c96ab";
                return (
                  <div className="step-drill-item" key={s.step}>
                    <div className="step-drill-row">
                      <span className="step-drill-name">{stepLabel(s.step)} <small className="muted">×{s.count}</small></span>
                      <span className="step-drill-meta">Avg <strong>{seconds(s.avgS)}</strong> · Total <strong>{seconds(s.totalS)}</strong></span>
                    </div>
                    <div className="prop-bar"><div style={{ width: `${Math.min(100, (s.totalS / Math.max(phaseDrill.totalS, 1)) * 100)}%`, background: phaseColor }} /></div>
                    {s.subSteps.length > 0 && (
                      <ul className="substep-list">
                        {s.subSteps.slice(0, 10).map((sub) => (
                          <li key={sub.name}>
                            <span>{sub.name} <small className="muted">×{sub.count} · avg {sub.avgS.toFixed(1)}s</small></span>
                            <strong>{seconds(sub.totalS)}</strong>
                          </li>
                        ))}
                      </ul>
                    )}
                  </div>
                );
              }) : <p className="table-empty">Queue wait &amp; DAG handover time sits between job boundaries (see per-run breakdown on the right).</p>}
            </div>
          </div>

          <div className="job-subpanel">
            <div className="job-subhead">
              <strong>{phaseDrill.byStage.length ? "By stage & per-run executions" : "Per-run queue & handover breakdown"}</strong>
              <span>Click a row for run chain</span>
            </div>
            {phaseDrill.byStage.length > 0 && (
              <div className="table-scroll">
                <table className="table-compact">
                  <thead><tr><th>Stage</th><th>×</th><th>Avg</th><th>Total</th><th>Share</th></tr></thead>
                  <tbody>
                    {phaseDrill.byStage.map((st) => (
                      <tr key={st.stage} className="clickable-row" onClick={() => onSelect({ kind: "stage", stage: st.stage })}>
                        <td><code>{st.stage}</code></td>
                        <td>{st.count}</td>
                        <td>{seconds(st.avgS)}</td>
                        <td><strong>{seconds(st.totalS)}</strong></td>
                        <td>{st.pctOfPhase}%</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
            {phaseDrill.entries.length > 0 && (
              <div className="table-scroll" style={{ borderTop: phaseDrill.byStage.length ? "1px solid var(--border)" : undefined }}>
                <table className="table-compact">
                  <thead><tr><th>Run</th><th>Workflow</th><th>Job / Detail</th><th>Took</th></tr></thead>
                  <tbody>
                    {phaseDrill.entries.slice(0, 8).map((e, idx) => (
                      <tr
                        key={`${e.runId}-${e.job}-${idx}`}
                        className="clickable-row"
                        onClick={() => onSelect({ kind: "run", runId: e.runId, phase: phaseDrill.phase, stage: e.stage === "critical-chain" ? undefined : e.stage })}
                      >
                        <td><code>{e.runId}</code></td>
                        <td>{e.workflow}</td>
                        <td className="step-cell" title={`${e.job}: ${e.detail}`}>{e.stage === "critical-chain" ? e.detail : `${e.job} · ${stepLabel(e.detail)}`}</td>
                        <td><strong>{seconds(e.durationS)}</strong></td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </div>
      )}

      {target.kind === "run" && inspectedBreakdown && (
        <div className="wall-decomp">
          <div className="chain-strip">
            {inspectedStages.map((st, idx) => (
              <button
                key={`${st.job}-${idx}`}
                type="button"
                className={`chain-node${activeRunStage?.job === st.job ? " active" : ""}`}
                onClick={() => onSelect({ kind: "run", runId: inspectedBreakdown.runId, phase: target.phase, stage: st.stage })}
              >
                <span>{st.job}</span>
                <strong>{seconds(st.secs)}</strong>
              </button>
            ))}
            <span className="chain-gap">
              Queue &amp; Gaps <strong>{seconds(inspectedBreakdown.queueHandoverS)}</strong> = <strong>{seconds(inspectedBreakdown.wallS)}</strong>
            </span>
          </div>
          {activeRunStage && (
            <div className="inline-drill">
              <div className="job-subhead">
                <strong>{activeRunStage.job} · {seconds(activeRunStage.secs)}</strong>
                <span>{activeRunStage.queuedS != null ? `Queue ${seconds(activeRunStage.queuedS)} · ` : ""}{activeRunStage.steps.length} steps</span>
              </div>
              <div className="step-drill-list">
                {activeRunStage.steps.map((s) => {
                  const meta = WALL_PHASES.find((p) => p.id === s.phase);
                  return (
                    <div className="step-drill-item" key={s.step}>
                      <div className="step-drill-row">
                        <span className="step-drill-name"><i className="dot" style={{ background: meta?.color ?? "#8c96ab" }} />{stepLabel(s.step)}</span>
                        <span className="step-drill-meta">{meta?.label} · <strong>{seconds(s.durationS)}</strong></span>
                      </div>
                      <div className="prop-bar"><div style={{ width: `${Math.min(100, (s.durationS / Math.max(activeRunStage.secs, 1)) * 100)}%`, background: meta?.color ?? "#8c96ab" }} /></div>
                      {s.subSteps.length > 0 && (
                        <ul className="substep-list">
                          {s.subSteps.map((sub, i) => (
                            <li key={`${sub.name}-${i}`}><span>{sub.name}</span><strong>{sub.durationS.toFixed(1)}s</strong></li>
                          ))}
                        </ul>
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </div>
      )}

      {target.kind === "stage" && (
        <div className="job-split-body">
          <div className="job-subpanel">
            <div className="job-subhead"><strong>Step &amp; composite breakdown for {target.stage}</strong><span>{stageStepRollup.length} step types</span></div>
            <div className="step-drill-list">
              {stageStepRollup.map((s) => {
                const meta = WALL_PHASES.find((p) => p.id === s.phase);
                return (
                  <div className="step-drill-item" key={s.step}>
                    <div className="step-drill-row">
                      <span className="step-drill-name"><i className="dot" style={{ background: meta?.color ?? "#8c96ab" }} />{stepLabel(s.step)} <small className="muted">×{s.count}</small></span>
                      <span className="step-drill-meta">Avg <strong>{seconds(s.totalS / s.count)}</strong></span>
                    </div>
                    {s.subs.size > 0 && (
                      <ul className="substep-list">
                        {[...s.subs.entries()].sort((a, b) => b[1].totalS - a[1].totalS).map(([name, sv]) => (
                          <li key={name}><span>{name} <small className="muted">avg {(sv.totalS / sv.count).toFixed(1)}s</small></span><strong>{seconds(sv.totalS)} total</strong></li>
                        ))}
                      </ul>
                    )}
                  </div>
                );
              })}
            </div>
          </div>
          <div className="job-subpanel">
            <div className="job-subhead"><strong>Critical-path runs using {target.stage}</strong><span>Click to open run</span></div>
            <div className="table-scroll">
              <table className="table-compact">
                <thead><tr><th>Run</th><th>Workflow</th><th>Job</th><th>Queue</th><th>Duration</th></tr></thead>
                <tbody>
                  {stageMatches.map((m) => (
                    <tr
                      key={`${m.runId}-${m.detail.job}`}
                      className="clickable-row"
                      onClick={() => onSelect({ kind: "run", runId: m.runId, stage: target.stage })}
                    >
                      <td><code>{m.runId}</code></td>
                      <td>{m.workflow}</td>
                      <td>{m.detail.job}</td>
                      <td>{seconds(m.detail.queuedS)}</td>
                      <td><strong>{seconds(m.detail.secs)}</strong></td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}

function WallTimeExplorerBody({
  level,
  onChange,
  commands,
  breakdowns,
  nxTasks,
  height = 220,
  empty = "Awaiting per-job command & step durations for recent runs.",
  onOpenRun,
}: {
  level: WallExplorerLevel;
  onChange: (next: WallExplorerLevel) => void;
  commands: CommandRecord[];
  breakdowns: WallTimeBreakdown[];
  nxTasks: NxTaskRecord[];
  height?: number;
  empty?: string;
  onOpenRun?: (runId: string) => void;
}) {
  const explorer = useMemo(
    () => buildWallExplorer({ level, commands, breakdowns, nxTasks }),
    [level, commands, breakdowns, nxTasks],
  );
  const rootCategories = useMemo(
    () => buildWallExplorer({ level: { kind: "root", view: "categories", runId: level.runId }, commands, breakdowns, nxTasks }),
    [level.runId, commands, breakdowns, nxTasks],
  );

  const stepBack = () => {
    if (level.kind === "command") {
      onChange({ kind: "subcategory", category: level.category, subcategory: level.subcategory, runId: level.runId });
    } else if (level.kind === "subcategory") {
      onChange({ kind: "category", category: level.category, runId: level.runId });
    } else if (level.kind === "category") {
      onChange({ kind: "root", view: "runs", runId: level.runId });
    } else if (level.runId) {
      onChange({ kind: "root", view: "runs" });
    }
  };

  const handleBarClick = (index: number, _label: string, seriesName?: string) => {
    const row = explorer.groups[index];
    if (!row) return;
    if (level.kind === "root" && level.view === "runs") {
      const cat = phaseLabelToCategory(seriesName);
      if (cat) {
        onChange({ kind: "category", category: cat, runId: level.runId });
        return;
      }
      onChange({ kind: "root", view: "categories", runId: row.key });
      return;
    }
    if (level.kind === "root") {
      onChange({ kind: "category", category: row.key as WallCategoryId, runId: level.runId });
      return;
    }
    if (level.kind === "category") {
      onChange({ kind: "subcategory", category: level.category, subcategory: row.key, runId: level.runId });
      return;
    }
    if (level.kind === "subcategory") {
      onChange({ kind: "command", category: level.category, subcategory: level.subcategory, command: row.key, runId: level.runId });
      return;
    }
    if (level.kind === "command" && row.key && onOpenRun) {
      onOpenRun(row.key);
    }
  };

  const activeCategoryMeta = level.kind !== "root" ? WALL_CATEGORIES.find((c) => c.id === level.category) : null;

  return (
    <div className="explorer-body">
      <div className="explorer-nav">
        <div className="explorer-crumbs">
          {(level.kind !== "root" || level.runId) && (
            <button type="button" className="explorer-back" onClick={stepBack}>&larr; Back</button>
          )}
          <button
            type="button"
            className={`crumb-btn${level.kind === "root" && !level.runId ? " active" : ""}`}
            onClick={() => onChange({ kind: "root", view: "runs" })}
          >
            All Wall Time
          </button>
          {level.runId && (
            <>
              <span className="crumb-sep">&rsaquo;</span>
              <button
                type="button"
                className={`crumb-btn${level.kind === "root" ? " active" : ""}`}
                onClick={() => onChange({ kind: "root", view: "categories", runId: level.runId })}
              >
                Run {level.runId.slice(-5)}
              </button>
            </>
          )}
          {activeCategoryMeta && (
            <>
              <span className="crumb-sep">&rsaquo;</span>
              <button
                type="button"
                className={`crumb-btn${level.kind === "category" ? " active" : ""}`}
                onClick={() => onChange({ kind: "category", category: activeCategoryMeta.id, runId: level.runId })}
              >
                {activeCategoryMeta.label}
              </button>
            </>
          )}
          {(level.kind === "subcategory" || level.kind === "command") && (
            <>
              <span className="crumb-sep">&rsaquo;</span>
              <button
                type="button"
                className={`crumb-btn${level.kind === "subcategory" ? " active" : ""}`}
                onClick={() => onChange({ kind: "subcategory", category: level.category, subcategory: level.subcategory, runId: level.runId })}
              >
                {level.subcategory}
              </button>
            </>
          )}
          {level.kind === "command" && (
            <>
              <span className="crumb-sep">&rsaquo;</span>
              <span className="crumb-leaf">{level.command}</span>
            </>
          )}
        </div>
        {level.kind === "root" && !level.runId && (
          <div className="explorer-view-switch">
            <button
              type="button"
              className={`pill${level.view === "runs" ? " active" : ""}`}
              onClick={() => onChange({ kind: "root", view: "runs" })}
            >
              By Run
            </button>
            <button
              type="button"
              className={`pill${level.view === "categories" ? " active" : ""}`}
              onClick={() => onChange({ kind: "root", view: "categories" })}
            >
              By Category
            </button>
          </div>
        )}
      </div>

      {level.kind === "root" && rootCategories.rows.length > 0 && (
        <div className="pill-row">
          {rootCategories.rows.map((r) => {
            const meta = WALL_CATEGORIES.find((c) => c.id === r.category);
            return (
              <button
                key={r.key}
                type="button"
                className="legend-chip"
                onClick={() => onChange({ kind: "category", category: r.category, runId: level.runId })}
                title={`${meta?.hint ?? ""} — click to drill into subcategories`}
              >
                <i className="dot" style={{ background: meta?.color ?? "#8c96ab" }} />
                <span>{r.label}</span>
                <strong>{seconds(r.avgS)}</strong>
              </button>
            );
          })}
        </div>
      )}

      <BarCompare
        groups={explorer.groups}
        unit={explorer.unit}
        height={height}
        stacked={explorer.stacked}
        showLegend={false}
        empty={empty}
        onBarClick={handleBarClick}
      />

      <p className="explorer-hint">
        {level.kind === "root"
          ? "Click any bar segment or category pill above to inspect subcategories and exact commands inside the chart."
          : level.kind === "category"
            ? "Click any subcategory bar or row to inspect individual commands."
            : level.kind === "subcategory"
              ? "Click any command bar or row to inspect per-run and per-job durations."
              : "Click any execution bar or row to inspect that full CI run."}
      </p>

      {level.kind !== "root" && explorer.rows.length > 0 && (
        <div className="table-scroll explorer-table">
          <table className="table-compact">
            <thead>
              <tr>
                <th>{level.kind === "category" ? "Subcategory" : level.kind === "subcategory" ? "Command" : "Run · Job"}</th>
                <th>{level.kind === "command" ? "Parent step" : level.kind === "subcategory" ? "Parent step" : "Commands"}</th>
                <th>{level.kind === "command" ? "Source" : "Runs / Hits"}</th>
                <th>Avg</th>
                <th>Total</th>
              </tr>
            </thead>
            <tbody>
              {explorer.rows.slice(0, 10).map((r) => (
                <tr
                  key={r.key}
                  className="clickable-row"
                  onClick={() => {
                    if (level.kind === "category") {
                      onChange({ kind: "subcategory", category: level.category, subcategory: r.subcategory, runId: level.runId });
                    } else if (level.kind === "subcategory") {
                      onChange({ kind: "command", category: level.category, subcategory: level.subcategory, command: r.command, runId: level.runId });
                    } else if (level.kind === "command" && r.runId && onOpenRun) {
                      onOpenRun(r.runId);
                    }
                  }}
                >
                  <td className="step-cell" title={r.label}><code>{r.label}</code></td>
                  <td className="step-cell">{level.kind === "category" ? r.command : (r.parentStep ?? "—")}</td>
                  <td>{level.kind === "command" ? (r.source ?? "—") : r.count}</td>
                  <td>{r.avgS < 10 ? `${r.avgS.toFixed(1)}s` : seconds(r.avgS)}</td>
                  <td><strong>{r.totalS < 10 ? `${r.totalS.toFixed(1)}s` : seconds(r.totalS)}</strong></td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

function Dashboard() {
  const location = useLocation();
  const navigate = useNavigate();
  const { id, sha } = useParams();
  const [period, setPeriod] = useState("30");
  const [lane, setLane] = useState<NativeLane>("ios-simulator");
  const [skin, setSkin] = useState<Skin>("tamagui");
  const [selectedJourney, setSelectedJourney] = useState<string>("all");
  const [selectedReactScreen, setSelectedReactScreen] = useState<string>("tamil-review");
  const [interaction, setInteraction] = useState<string>("reveal");
  const [ciChartMode, setCiChartMode] = useState<"breakdown" | "time" | "cache">("breakdown");
  const [wallWorkflowFilter, setWallWorkflowFilter] = useState<string>("all");
  const [wallExplorerLevel, setWallExplorerLevel] = useState<WallExplorerLevel>({ kind: "root", view: "runs" });
  const [drillTarget, setDrillTarget] = useState<DrillTarget>({ kind: "phase", phase: "setupJobS" });
  const [screenChartMetric, setScreenChartMetric] = useState<"frames" | "react">("frames");
  const [timedScreen, setTimedScreen] = useState<string | null>(null);
  const [screenFilter, setScreenFilter] = useState<string>("all");
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const [ciWorkflowFilter, setCiWorkflowFilter] = useState<string>("all");
  const [ciJobFilter, setCiJobFilter] = useState<string>("all");
  const [ciStatusFilter, setCiStatusFilter] = useState<"all" | "failing">("all");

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
  const completed = runs.filter((run) => run.conclusion === "success" || run.conclusion === "failure");
  const successful = completed.filter((run) => run.conclusion === "success").length;
  const active = runs.filter((run) => run.status !== "completed").length;
  const timings = useMemo(() => new Map(snapshot?.runs.map((run) => [run.runId, run])), [snapshot]);
  const activityRuns = useMemo(
    () => runs.filter((run) => !sha || run.head_sha === sha).sort((a, b) => priority(a) - priority(b)),
    [runs, sha],
  );

  // Determine active view from route
  const activeTab: "overview" | "ci" | "screens" | "runs" =
    location.pathname.startsWith("/ci") ? "ci"
      : location.pathname.startsWith("/screens") ? "screens"
        : location.pathname.startsWith("/run") ? "runs"
          : "overview";

  // CI trend series
  const recentTimings = useMemo(
    () => (snapshot?.runs ?? [])
      .filter((r) => r.recordedAt && Date.parse(r.recordedAt) >= since)
      .sort((a, b) => Date.parse(a.recordedAt!) - Date.parse(b.recordedAt!)),
    [snapshot, since],
  );
  const scopedRunIds = useMemo(() => new Set(activityRuns.map((r) => String(r.id))), [activityRuns]);
  const wallWorkflows = useMemo(
    () => [...new Set(recentTimings.map((r) => r.workflow).filter((w): w is string => Boolean(w)))].sort(),
    [recentTimings],
  );
  const wallWorkflowSeries = useMemo<TrendSeries[]>(() => {
    const activeWfs = wallWorkflowFilter === "all" ? wallWorkflows : [wallWorkflowFilter];
    return activeWfs.map((wf, idx) => ({
      name: wf,
      color: workflowColors[idx % workflowColors.length],
      area: activeWfs.length === 1,
      points: recentTimings
        .filter((r) => r.workflow === wf && r.wallSeconds != null)
        .map<[number, number]>((r) => [Date.parse(r.recordedAt!), r.wallSeconds! / 60]),
    }));
  }, [recentTimings, wallWorkflows, wallWorkflowFilter]);
  const wallBreakdowns = useMemo(() => {
    const candidates = [...recentTimings]
      .filter((r) => (!sha || scopedRunIds.has(r.runId)) && (wallWorkflowFilter === "all" || r.workflow === wallWorkflowFilter))
      .reverse();
    const out = [];
    for (const r of candidates) {
      const b = buildWallTimeBreakdown(r, snapshot?.jobs ?? [], snapshot?.slowSteps ?? []);
      if (b) out.push(b);
      if (out.length >= 8) break;
    }
    return out;
  }, [recentTimings, snapshot, sha, scopedRunIds, wallWorkflowFilter]);
  const wallPhaseShareSummary = useMemo(() => {
    if (!wallBreakdowns.length) return null;
    const totalWall = wallBreakdowns.reduce((s, b) => s + b.wallS, 0);
    if (!totalWall) return null;
    const checkoutPct = Math.round((wallBreakdowns.reduce((s, b) => s + b.checkoutS, 0) / totalWall) * 100);
    const setupPct = Math.round((wallBreakdowns.reduce((s, b) => s + b.setupJobS, 0) / totalWall) * 100);
    const depsPct = Math.round((wallBreakdowns.reduce((s, b) => s + b.installDepsS + b.cacheS, 0) / totalWall) * 100);
    const workPct = Math.round((wallBreakdowns.reduce((s, b) => s + b.buildTestsS, 0) / totalWall) * 100);
    const queueOtherPct = Math.max(0, 100 - checkoutPct - setupPct - depsPct - workPct);
    return `Checkout ${checkoutPct}% · Setup Job ${setupPct}% · Deps & Cache ${depsPct}% · Build & Tests ${workPct}% · Other & Queue ${queueOtherPct}% = 100%`;
  }, [wallBreakdowns]);
  const setupStages = useMemo(() => summarizeSetupByStage(wallBreakdowns), [wallBreakdowns]);
  const setupStageBars = useMemo<BarGroup[]>(
    () => setupStages.slice(0, 8).map((s) => ({
      label: s.stage,
      values: [
        { name: "Checkout", value: Number(s.avgCheckoutS.toFixed(1)), color: "#d2a8ff" },
        { name: "Setup Job", value: Number(s.avgSetupJobS.toFixed(1)), color: "#9575ff" },
        { name: "Install Deps", value: Number(s.avgInstallDepsS.toFixed(1)), color: "#78b7ff" },
        { name: "Cache", value: Number(s.avgCacheS.toFixed(1)), color: "#5ce1e6" },
      ],
    })),
    [setupStages],
  );
  const buildCacheSeries = useMemo<[number, number][]>(
    () => recentTimings.filter((r) => r.cacheAttempts).map((r) => [Date.parse(r.recordedAt!), ((r.cacheHits ?? 0) / r.cacheAttempts!) * 100]),
    [recentTimings],
  );
  const nxReplaySeries = useMemo<[number, number][]>(
    () => recentTimings.filter((r) => r.nxTotal).map((r) => [Date.parse(r.recordedAt!), ((r.nxHits ?? 0) / r.nxTotal!) * 100]),
    [recentTimings],
  );

  const relevantCommands = useMemo(
    () => resolveCommandRecords({ snapshot, runIds: sha ? scopedRunIds : new Set() }),
    [snapshot, sha, scopedRunIds],
  );
  const relevantNxTasks = useMemo(
    () => (snapshot?.nxTasks ?? []).filter((t) => !sha || scopedRunIds.has(t.runId)),
    [snapshot, sha, scopedRunIds],
  );

  // Aggregate CI metrics across visible runs
  const scopedRuns = sha ? activityRuns : runs;
  const scopedTimings = useMemo(
    () => scopedRuns.map((r) => timings.get(String(r.id))).filter((t): t is Timing => Boolean(t)),
    [scopedRuns, timings],
  );
  const fallbackTimings = scopedTimings.length ? scopedTimings : recentTimings.slice(-20);
  const cacheAgg = fallbackTimings.reduce((acc, t) => ({
    hits: acc.hits + (t.cacheHits ?? 0),
    attempts: acc.attempts + (t.cacheAttempts ?? 0),
    nxHits: acc.nxHits + (t.nxHits ?? 0),
    nxTotal: acc.nxTotal + (t.nxTotal ?? 0),
  }), { hits: 0, attempts: 0, nxHits: 0, nxTotal: 0 });
  const avgEff = avg(fallbackTimings.map((t) => t.parallelEfficiency));
  const avgWall = avg(fallbackTimings.map((t) => t.wallSeconds));
  const avgQueue = avg(fallbackTimings.map((t) => t.queueSeconds));
  const avgRunner = avg(fallbackTimings.map((t) => t.runnerSeconds));
  const avgPeak = avg(fallbackTimings.map((t) => t.peakJobs));
  const latestRun = activityRuns.find((r) => r.status === "completed") ?? activityRuns[0];
  const latestTiming = latestRun ? timings.get(String(latestRun.id)) : fallbackTimings.at(-1);

  // Failure list scoped to commit or latest 10 runs
  const relevantJobs = useMemo(
    () => (snapshot?.jobs ?? []).filter((j) => !sha || scopedRunIds.has(j.runId)),
    [snapshot, sha, scopedRunIds],
  );
  const relevantSteps = useMemo(
    () => (snapshot?.slowSteps ?? []).filter((s) => !sha || scopedRunIds.has(s.runId)),
    [snapshot, sha, scopedRunIds],
  );
  const relevantNxMisses = useMemo(
    () => (snapshot?.nxMisses ?? []).filter((m) => !sha || scopedRunIds.has(m.runId)),
    [snapshot, sha, scopedRunIds],
  );

  const jobHealthSummaries = useMemo(
    () => groupJobHealth({
      jobs: relevantJobs,
      slowSteps: relevantSteps,
      nxMisses: relevantNxMisses,
      runs: snapshot?.runs ?? [],
    }),
    [relevantJobs, relevantSteps, relevantNxMisses, snapshot],
  );
  const jobWorkflows = useMemo(
    () => [...new Set(jobHealthSummaries.flatMap((j) => j.workflows))].sort(),
    [jobHealthSummaries],
  );
  const workflowScopedJobs = useMemo(
    () => jobHealthSummaries.filter((j) =>
      (ciWorkflowFilter === "all" || j.workflows.includes(ciWorkflowFilter))
      && (ciStatusFilter === "all" || j.failed > 0),
    ),
    [jobHealthSummaries, ciWorkflowFilter, ciStatusFilter],
  );
  const visibleJobSummaries = useMemo(
    () => ciJobFilter === "all" ? workflowScopedJobs : workflowScopedJobs.filter((j) => j.job === ciJobFilter),
    [workflowScopedJobs, ciJobFilter],
  );

  // Aggregated cache layers across recent runs
  const aggregatedLayers = useMemo(() => {
    const map = new Map<string, CacheLayer>();
    for (const row of snapshot?.cacheLayers ?? []) {
      if (sha && !scopedRunIds.has(row.runId)) continue;
      const cur = map.get(row.layer) ?? { ...row, hits: 0, misses: 0, puts: 0, errors: 0, bytes: 0, avgGetMs: null, maxGetMs: null, avgPutMs: null };
      cur.hits += row.hits;
      cur.misses += row.misses;
      cur.puts += row.puts;
      cur.errors += row.errors;
      cur.bytes += row.bytes;
      if (row.maxGetMs != null) cur.maxGetMs = Math.max(cur.maxGetMs ?? 0, row.maxGetMs);
      if (row.avgGetMs != null) cur.avgGetMs = cur.avgGetMs == null ? row.avgGetMs : (cur.avgGetMs + row.avgGetMs) / 2;
      if (row.avgPutMs != null) cur.avgPutMs = cur.avgPutMs == null ? row.avgPutMs : (cur.avgPutMs + row.avgPutMs) / 2;
      map.set(row.layer, cur);
    }
    return [...map.values()].sort((a, b) => (b.hits + b.misses + b.puts) - (a.hits + a.misses + a.puts));
  }, [snapshot, sha, scopedRunIds]);

  const aggregatedNxMisses = useMemo(() => {
    const map = new Map<string, { job: string | null; reason: string; count: number }>();
    for (const row of snapshot?.nxMisses ?? []) {
      if (sha && !scopedRunIds.has(row.runId)) continue;
      const jobLabel = row.job ? parseJobName(row.job).job : null;
      const key = `${jobLabel ?? ""}::${row.reason}`;
      const cur = map.get(key) ?? { job: jobLabel, reason: row.reason, count: 0 };
      cur.count += row.count;
      map.set(key, cur);
    }
    return [...map.values()].sort((a, b) => b.count - a.count);
  }, [snapshot, sha, scopedRunIds]);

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

  const native = nativeLabels[lane];
  const journeyFrames = periodFrames.filter((f) => f.lane === lane && f.metric === native.metric && f.journey === activeJourney);
  const frameVersion = journeyFrames[0]?.journeyVersion;
  const frameTrendPoints: [number, number][] = journeyFrames
    .filter((p) => p.journeyVersion === frameVersion)
    .map<[number, number]>((p) => [Date.parse(p.recordedAt), p.value])
    .sort(([a], [b]) => a - b);

  const frameMedianMs = median(
    screenMatrix.map((s) => (lane === "ios-simulator" ? s.iosGapMs : s.androidP95Ms)).filter((v): v is number => v != null),
  );
  const nativeMeasuredCount = screenMatrix.filter((s) => s.iosGapMs != null || s.androidP95Ms != null).length;
  const reactMeasuredCount = screenMatrix.filter((s) => s.tamaguiCommits != null || s.orcaCommits != null).length;
  const maxReactCommits = Math.max(0, ...screenMatrix.map((s) => Math.max(s.tamaguiCommits ?? 0, s.orcaCommits ?? 0)));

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

  const workflowBreakdown = useMemo(() => {
    const map = new Map<string, { workflow: string; count: number; walls: number[]; runners: number[]; queues: number[]; hits: number; attempts: number }>();
    for (const t of fallbackTimings) {
      const wf = t.workflow ?? "other";
      const cur = map.get(wf) ?? { workflow: wf, count: 0, walls: [], runners: [], queues: [], hits: 0, attempts: 0 };
      cur.count += 1;
      if (t.wallSeconds != null) cur.walls.push(t.wallSeconds);
      if (t.runnerSeconds != null) cur.runners.push(t.runnerSeconds);
      if (t.queueSeconds != null) cur.queues.push(t.queueSeconds);
      cur.hits += t.cacheHits ?? 0;
      cur.attempts += t.cacheAttempts ?? 0;
      map.set(wf, cur);
    }
    return [...map.values()].sort((a, b) => (avg(b.walls) ?? 0) - (avg(a.walls) ?? 0));
  }, [fallbackTimings]);

  const inspectRunId = id ?? selectedRunId ?? (latestRun ? String(latestRun.id) : snapshot?.runs[0]?.runId ?? "");

  const stats = [
    {
      icon: Activity,
      label: "Workflows",
      value: runs.length ? `${active} active` : "—",
      meta: `${completed.length} finished · ${activityRuns.filter((r) => r.conclusion === "failure").length} failed`,
      color: "mint",
    },
    {
      icon: CheckCircle2,
      label: "Success rate",
      value: completed.length ? percent(successful / completed.length) : "—",
      meta: `${successful} passed · ${completed.length} total`,
      color: "lilac",
    },
    {
      icon: Clock3,
      label: "Wall & Parallelism",
      value: seconds(latestTiming?.wallSeconds ?? (latestRun ? activityDuration(latestRun) : null)),
      meta: `Eff ${avgEff != null ? percent(avgEff) : "—"} · Queue sum ${seconds(avgQueue)} · Peak ${avgPeak != null ? avgPeak.toFixed(1) : "—"}j`,
      color: "amber",
    },
    {
      icon: Database,
      label: "Cache & Nx Replay",
      value: cacheAgg.attempts ? ratioPct(cacheAgg.hits, cacheAgg.attempts) : ratioPct(cacheAgg.nxHits, cacheAgg.nxTotal),
      meta: `Build ${cacheAgg.hits}/${cacheAgg.attempts} · Nx ${ratioPct(cacheAgg.nxHits, cacheAgg.nxTotal)} (${cacheAgg.nxHits}/${cacheAgg.nxTotal})`,
      color: "mint",
    },
    {
      icon: MonitorSmartphone,
      label: "App Native Frames",
      value: frameMedianMs != null ? `${frameMedianMs.toFixed(1)} ms` : "—",
      meta: `${nativeMeasuredCount} screen${nativeMeasuredCount === 1 ? "" : "s"} · ${native.name}`,
      color: "rose",
    },
    {
      icon: Layers3,
      label: "App React Commits",
      value: reactMeasuredCount ? `${reactMeasuredCount} screens` : "—",
      meta: reactMeasuredCount ? `Peak ${maxReactCommits} commits · Tamagui & Orca` : "Awaiting React metrics",
      color: "lilac",
    },
  ];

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
            </nav>
          </div>
          <div className="top-actions">
            <span className="live"><i />{preview ? "Recorded preview" : runPoll.unavailable ? "Refresh delayed" : "Auto-refresh"}</span>
            <a href={snapshotUrl} className="icon-link" aria-label="Download metrics JSON" title="Download metrics JSON"><ArrowDownToLine size={17} /></a>
            <a href={`https://github.com/${repository}/actions`} className="button top-github">GitHub Actions <ArrowUpRight size={14} /></a>
          </div>
        </div>
      </header>

      <main>
        <motion.section className="intro" initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.35 }}>
          <div>
            <p className="eyebrow"><GitBranch size={14} /> MOBILE LEARNING APP <span>/</span> {sha ? `COMMIT ${sha.slice(0, 7).toUpperCase()}` : "DEV"}</p>
            <h1>{activeTab === "ci" ? "CI Pipeline & Cache Health" : activeTab === "screens" ? "App Screen Performance" : activeTab === "runs" ? "Run & Job Inspector" : "Dev Pipeline Health"}</h1>
            <p>
              {sha ? <>Scoped to commit <code>{sha.slice(0, 7)}</code> · <Link className="run-link" to="/">Show all commits</Link></>
                : "Current run status, failures, bottlenecks and cache evidence. App benchmarks and historical diagnostics have their own views."}
            </p>
          </div>
          {activeTab !== "overview" && activeTab !== "ci" ? <Tabs label="Historical date range" value={period} options={[["7", "7 days"], ["14", "14 days"], ["30", "30 days"]]} onChange={setPeriod} /> : null}
        </motion.section>

        {(snapshotUnavailable || runPoll.unavailable) && (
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
            <details className="panel">
              <summary>Historical diagnostics · all workflows</summary>
              <Tabs label="Historical date range" value={period} options={[["7", "7 days"], ["14", "14 days"], ["30", "30 days"]]} onChange={setPeriod} />
              <p>Includes retired pipeline layouts. These aggregates are not the current pipeline baseline.</p>
            <section className="stats" aria-label="Key metrics">
              {stats.map(({ icon: Icon, label, value, meta, color }, index) => (
                <motion.article className="stat" key={label} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.3, delay: index * 0.03 }}>
                  <div className={`stat-icon ${color}`}><Icon size={17} /></div>
                  <p>{label}</p>
                  <strong>{value}</strong>
                  <small>{meta}</small>
                </motion.article>
              ))}
            </section>

            <FailureAlerts jobs={relevantJobs} runs={allRuns} nxTasks={relevantNxTasks} />

            <LanesPanel />

            <CostPanel />

            <div className="charts">
              <section className="panel">
                <div className="panel-heading">
                  <div>
                    <h2>{ciChartMode === "breakdown" ? "Where wall time went" : ciChartMode === "time" ? "Wall time by pipeline" : "Cache & Nx replay rate"}</h2>
                    <p>{ciChartMode === "breakdown" ? (wallPhaseShareSummary ?? "Click bars or categories to drill into subcategories and commands") : ciChartMode === "time" ? "Each pipeline plotted separately (minutes)" : "Build cache hits vs Nx task replays"}</p>
                  </div>
                  <Tabs label="CI chart mode" value={ciChartMode} options={[["breakdown", "Breakdown"], ["time", "Pipelines"], ["cache", "Cache %"]]} onChange={setCiChartMode} />
                </div>
                {ciChartMode === "breakdown" ? (
                  <WallTimeExplorerBody
                    level={wallExplorerLevel}
                    onChange={setWallExplorerLevel}
                    commands={relevantCommands}
                    breakdowns={wallBreakdowns}
                    nxTasks={relevantNxTasks}
                    height={215}
                    onOpenRun={(rid) => { void navigate(`/run/${rid}`); }}
                  />
                ) : ciChartMode === "time" ? (
                  <Trend
                    unit="min"
                    empty="Awaiting CI run profiles."
                    series={wallWorkflowSeries}
                  />
                ) : (
                  <Trend
                    unit="%"
                    max={100}
                    empty="Awaiting CI cache & Nx events."
                    series={[
                      { name: "Build cache %", color: "#6ee7c0", points: buildCacheSeries, area: true },
                      { name: "Nx replay %", color: "#b4a1ff", points: nxReplaySeries },
                    ]}
                  />
                )}
              </section>

              <section className="panel">
                <div className="panel-heading">
                  <div>
                    <h2>App screens overview</h2>
                    <p>{screenChartMetric === "frames" ? "Frame latency across checked screens (ms)" : "Settled React commits by screen"}</p>
                  </div>
                  <Tabs label="Screen chart" value={screenChartMetric} options={[["frames", "Frames"], ["react", "Commits"]]} onChange={setScreenChartMetric} />
                </div>
                {screenChartMetric === "frames" ? (
                  <BarCompare groups={frameBarGroups} unit="ms" height={207} empty="Awaiting native frame measurements." />
                ) : (
                  <BarCompare groups={reactBarGroups} unit="" height={207} empty="Awaiting React screen commit measurements." />
                )}
              </section>
            </div>

            <div className="charts">
              <section className="panel">
                <div className="panel-heading">
                  <div><h2><Sparkles size={17} /> Optimization suggestions</h2><p>Evidence-backed workflow &amp; app findings</p></div>
                </div>
                {snapshot?.suggestions.length ? (
                  <ul className="suggestions">
                    {snapshot.suggestions.slice(0, 6).map((s) => (
                      <li key={s.runId}>
                        {s.text} <Link to={`/run/${s.runId}`}>Current run</Link> · <Link to={`/run/${s.baselineRunId}`}>Baseline</Link>
                      </li>
                    ))}
                  </ul>
                ) : <p className="table-empty">No suggestions have been published.</p>}
              </section>

              <section className="panel">
                <div className="panel-heading">
                  <div>
                    <h2><HardDrive size={17} /> {aggregatedLayers.length ? "Cache layers & miss summary" : "Workflow timing & cache by pipeline"}</h2>
                    <p>{aggregatedLayers.length ? "Aggregated across recent ledger runs" : "Average wall, runner, queue & cache hit rate"}</p>
                  </div>
                  <Link className="run-link" to="/ci">Full CI breakdown <ArrowUpRight size={13} /></Link>
                </div>
                {aggregatedLayers.length ? (
                  <div className="table-scroll">
                    <table>
                      <thead><tr><th>Layer</th><th>Hit rate</th><th>Hits / Miss</th><th>Errors</th><th>Avg Get</th></tr></thead>
                      <tbody>
                        {aggregatedLayers.slice(0, 6).map((l) => (
                          <tr key={l.layer}>
                            <td><code>{l.layer}</code></td>
                            <td>{ratioPct(l.hits, l.hits + l.misses)}</td>
                            <td>{l.hits} / {l.misses}</td>
                            <td className={l.errors ? "rose" : undefined}>{l.errors}</td>
                            <td>{l.avgGetMs != null ? `${Math.round(l.avgGetMs)} ms` : "—"}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                ) : workflowBreakdown.length ? (
                  <div className="table-scroll">
                    <table>
                      <thead><tr><th>Workflow</th><th>Runs</th><th>Avg Wall</th><th>Avg Runner</th><th>Queue</th><th>Cache</th></tr></thead>
                      <tbody>
                        {workflowBreakdown.map((w) => (
                          <tr key={w.workflow}>
                            <td><code>{w.workflow}</code></td>
                            <td>{w.count}</td>
                            <td>{seconds(avg(w.walls))}</td>
                            <td>{seconds(avg(w.runners))}</td>
                            <td>{seconds(avg(w.queues))}</td>
                            <td>{ratioPct(w.hits, w.attempts)}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                ) : <p className="table-empty">Workflow breakdown appears once runs are recorded.</p>}
              </section>
            </div>

            {jobHealthSummaries.length > 0 && (
              <section className="panel">
                <div className="panel-heading">
                  <div>
                    <h2>Job health snapshot</h2>
                    <p>Split by CI job across recent runs</p>
                  </div>
                  <Link className="run-link" to="/ci">Inspect every job <ArrowUpRight size={13} /></Link>
                </div>
                <div className="job-card-grid">
                  {jobHealthSummaries.slice(0, 6).map((j) => (
                    <article className="job-mini-card" key={j.job}>
                      <div className="failure-head">
                        <div>
                          <Link
                            className="run-link"
                            to="/ci"
                            onClick={() => {
                              setCiWorkflowFilter("all");
                              setCiStatusFilter("all");
                              setCiJobFilter(j.job);
                            }}
                          >
                            {j.job} <ArrowUpRight size={12} />
                          </Link>
                          <p className="failure-meta">
                            {j.passed}/{j.runsCount} passed · Median {seconds(j.medianSecs)}
                          </p>
                        </div>
                        <Status item={{ conclusion: j.latestConclusion }} />
                      </div>
                      <div className="job-badge-row">
                        <span>Cache {j.cacheAttempts ? `${ratioPct(j.cacheHits, j.cacheAttempts)} (${j.cacheHits}/${j.cacheAttempts})` : "—"}</span>
                        <span>Nx {j.nxTotal ? `${ratioPct(j.nxHits, j.nxTotal)} (${j.nxHits}/${j.nxTotal})` : "—"}</span>
                        <span>CPU {j.cpuAvg != null ? `${Math.round(j.cpuAvg)}%` : "—"}</span>
                      </div>
                    </article>
                  ))}
                </div>
              </section>
            )}

            <section className="panel activity">
              <div className="panel-heading">
                <div><h2>Workflow activity</h2><p>Click a workflow to inspect its jobs, cache layers, slowest steps, and failures.</p></div>
                <span className="counter">{activityRuns.length} workflows</span>
              </div>
              <RunsTable runs={activityRuns} timings={timings} />
            </section>
            </details>
          </div>
        )}

        {activeTab === "ci" && (
          <div className="stack">
            <CurrentPipeline runs={allRuns} snapshot={snapshot} sha={sha} />
            <CostPanel />
            <details className="panel">
              <summary>Historical diagnostics · all workflows</summary>
              <Tabs label="Historical date range" value={period} options={[["7", "7 days"], ["14", "14 days"], ["30", "30 days"]]} onChange={setPeriod} />
              <p>Includes retired pipeline layouts. These aggregates are not the current pipeline baseline.</p>
            <section className="stats">
              <article className="stat">
                <div className="stat-icon mint"><Timer size={17} /></div>
                <p>Avg wall time</p>
                <strong>{seconds(avgWall)}</strong>
                <small>Runner avg {seconds(avgRunner)}</small>
              </article>
              <article className="stat">
                <div className="stat-icon amber"><Clock3 size={17} /></div>
                <p>Queue sum (all jobs)</p>
                <strong>{seconds(avgQueue)}</strong>
                <small>Sum across avg {avgPeak != null ? avgPeak.toFixed(1) : "—"} parallel jobs</small>
              </article>
              <article className="stat">
                <div className="stat-icon lilac"><Zap size={17} /></div>
                <p>Parallel efficiency</p>
                <strong>{avgEff != null ? percent(avgEff) : "—"}</strong>
                <small>Critical path {latestTiming?.criticalPathJob ?? "—"}</small>
              </article>
              <article className="stat">
                <div className="stat-icon mint"><Database size={17} /></div>
                <p>Build cache hit rate</p>
                <strong>{ratioPct(cacheAgg.hits, cacheAgg.attempts)}</strong>
                <small>{cacheAgg.hits} hits · {cacheAgg.attempts - cacheAgg.hits} misses</small>
              </article>
              <article className="stat">
                <div className="stat-icon lilac"><Cpu size={17} /></div>
                <p>Nx task replay</p>
                <strong>{ratioPct(cacheAgg.nxHits, cacheAgg.nxTotal)}</strong>
                <small>{cacheAgg.nxHits} replayed · {cacheAgg.nxTotal - cacheAgg.nxHits} ran</small>
              </article>
              <article className="stat">
                <div className="stat-icon rose"><AlertTriangle size={17} /></div>
                <p>Jobs tracked</p>
                <strong>{jobHealthSummaries.length}</strong>
                <small>{jobHealthSummaries.filter((j) => j.failed > 0).length} with failures · {new Set(relevantJobs.map((j) => j.runId)).size} runs</small>
              </article>
            </section>

            <div className="charts">
              <section className="panel">
                <div className="panel-heading">
                  <div>
                    <h2>Where wall time went (100% of Wall)</h2>
                    <p>{wallPhaseShareSummary ?? "Interactive breakdown from categories down to exact CI commands"}</p>
                  </div>
                </div>
                <WallTimeExplorerBody
                  level={wallExplorerLevel}
                  onChange={(next) => {
                    setWallExplorerLevel(next);
                    if (next.kind === "category" || next.kind === "subcategory" || next.kind === "command") {
                      const mapped: WallPhaseId =
                        next.category === "checkout" ? "checkoutS"
                          : next.category === "setup" ? "setupJobS"
                            : next.category === "install" ? "installDepsS"
                              : next.category === "cache" ? "cacheS"
                                : next.category === "build" || next.category === "test" ? "buildTestsS"
                                  : "otherShortS";
                      setDrillTarget({ kind: "phase", phase: mapped });
                    }
                  }}
                  commands={relevantCommands}
                  breakdowns={wallBreakdowns}
                  nxTasks={relevantNxTasks}
                  height={235}
                  onOpenRun={(rid) => { void navigate(`/run/${rid}`); }}
                />
              </section>
              <section className="panel">
                <div className="panel-heading">
                  <div>
                    <h2>Wall time by pipeline</h2>
                    <p>{wallWorkflowFilter === "all" ? "Each pipeline plotted on its own series (minutes)" : `${wallWorkflowFilter} wall duration trend (minutes)`}</p>
                  </div>
                </div>
                {wallWorkflows.length > 1 && (
                  <div className="pill-row">
                    <button type="button" className={wallWorkflowFilter === "all" ? "pill active" : "pill"} onClick={() => setWallWorkflowFilter("all")}>All</button>
                    {wallWorkflows.map((wf) => (
                      <button key={wf} type="button" className={wallWorkflowFilter === wf ? "pill active" : "pill"} onClick={() => setWallWorkflowFilter(wf)}>{wf}</button>
                    ))}
                  </div>
                )}
                <Trend
                  unit="min"
                  empty="Awaiting CI run profiles."
                  series={wallWorkflowSeries}
                />
              </section>
            </div>

            <div className="charts">
              <section className="panel">
                <div className="panel-heading">
                  <div>
                    <h2>Setup, checkout &amp; deps by critical stage</h2>
                    <p>Average seconds spent per critical-path job on git checkout, hosted-setup, test deps, and cache</p>
                  </div>
                </div>
                <BarCompare
                  groups={setupStageBars}
                  unit="s"
                  height={225}
                  stacked
                  empty="Awaiting critical-path stage timings."
                  onBarClick={(idx) => {
                    const st = setupStages[idx];
                    if (st) setDrillTarget({ kind: "stage", stage: st.stage });
                  }}
                />
              </section>
              <section className="panel">
                <div className="panel-heading">
                  <div>
                    <h2>Where setup &amp; checkout repeats</h2>
                    <p>Per-stage averages along the critical path (click any row to inspect composite sub-steps)</p>
                  </div>
                </div>
                {setupStages.length ? (
                  <div className="table-scroll">
                    <table className="table-compact">
                      <thead>
                        <tr><th>Stage</th><th>×</th><th>Checkout</th><th>Setup</th><th>Install</th><th>Cache</th><th>Job</th><th>Overhead</th></tr>
                      </thead>
                      <tbody>
                        {setupStages.map((s) => (
                          <tr
                            key={s.stage}
                            className={`clickable-row${drillTarget.kind === "stage" && drillTarget.stage === s.stage ? " row-active" : ""}`}
                            onClick={() => setDrillTarget({ kind: "stage", stage: s.stage })}
                          >
                            <td><code>{s.stage}</code></td>
                            <td>{s.runs}</td>
                            <td>{seconds(s.avgCheckoutS)}</td>
                            <td>{seconds(s.avgSetupJobS)}</td>
                            <td>{seconds(s.avgInstallDepsS)}</td>
                            <td>{seconds(s.avgCacheS)}</td>
                            <td>{seconds(s.avgJobS)}</td>
                            <td>{s.overheadPct != null ? `${s.overheadPct}%` : "—"}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                ) : <p className="table-empty">Critical-path stage setup details appear once step timings load.</p>}
              </section>
            </div>

            <WallDrilldown
              target={drillTarget}
              onSelect={setDrillTarget}
              breakdowns={wallBreakdowns}
              runs={snapshot?.runs ?? []}
              jobs={relevantJobs}
              slowSteps={relevantSteps}
              subSteps={snapshot?.subSteps ?? []}
            />

            <div className="charts">
              <section className="panel">
                <div className="panel-heading"><div><h2>Cache &amp; Nx replay trends</h2><p>Hit rate percentage per run</p></div></div>
                <Trend
                  unit="%"
                  max={100}
                  empty="Awaiting cache telemetry."
                  series={[
                    { name: "Build cache %", color: "#6ee7c0", points: buildCacheSeries, area: true },
                    { name: "Nx replay %", color: "#b4a1ff", points: nxReplaySeries },
                  ]}
                />
              </section>
              <section className="panel">
                <div className="panel-heading"><div><h2>Pipeline time &amp; concurrency</h2><p>Average wall vs total runner compute &amp; queue sum per workflow</p></div></div>
                {workflowBreakdown.length ? (
                  <div className="table-scroll">
                    <table>
                      <thead><tr><th>Workflow</th><th>Runs</th><th>Avg Wall</th><th>Runner sum</th><th>Queue sum</th><th>Cache</th></tr></thead>
                      <tbody>
                        {workflowBreakdown.map((w) => (
                          <tr key={w.workflow}>
                            <td><code>{w.workflow}</code></td>
                            <td>{w.count}</td>
                            <td>{seconds(avg(w.walls))}</td>
                            <td>{seconds(avg(w.runners))}</td>
                            <td>{seconds(avg(w.queues))}</td>
                            <td>{ratioPct(w.hits, w.attempts)}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                ) : <p className="table-empty">Workflow summary appears once runs are recorded.</p>}
              </section>
            </div>

            <div className="charts">
              <section className="panel">
                <div className="panel-heading"><div><h2>Cache layers</h2><p>Hits, misses, saves, errors &amp; latencies</p></div></div>
                {aggregatedLayers.length ? (
                  <div className="table-scroll">
                    <table>
                      <thead><tr><th>Layer</th><th>Hit %</th><th>Hits</th><th>Misses</th><th>Puts</th><th>Errors</th><th>Avg Get</th><th>Max Get</th><th>Size</th></tr></thead>
                      <tbody>
                        {aggregatedLayers.map((l) => (
                          <tr key={l.layer}>
                            <td><code>{l.layer}</code></td>
                            <td>{ratioPct(l.hits, l.hits + l.misses)}</td>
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
                ) : <p className="table-empty">No cache layer rows recorded yet.</p>}
              </section>

              <section className="panel">
                <div className="panel-heading"><div><h2>Nx miss reasons</h2><p>Why Nx ran tasks instead of replaying</p></div></div>
                {aggregatedNxMisses.length ? (
                  <div className="table-scroll">
                    <table>
                      <thead><tr><th>Job / Stage</th><th>Reason</th><th>Tasks</th></tr></thead>
                      <tbody>
                        {aggregatedNxMisses.map((m, idx) => (
                          <tr key={`${m.job ?? "all"}-${m.reason}-${idx}`}>
                            <td>{m.job ?? "all"}</td>
                            <td><code>{m.reason}</code></td>
                            <td>{m.count}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                ) : <p className="table-empty">No Nx miss reasons recorded yet.</p>}
              </section>
            </div>

            <section className="panel">
              <div className="panel-heading">
                <div>
                  <h2>Health by job</h2>
                  <p>Each CI job has its own panel for cache hits, Nx replay, CPU/memory, slowest steps, and failure causes.</p>
                </div>
                <Tabs
                  label="Job status filter"
                  value={ciStatusFilter}
                  options={[["all", `All (${jobHealthSummaries.length})`], ["failing", `Failing (${jobHealthSummaries.filter((j) => j.failed > 0).length})`]]}
                  onChange={(v) => {
                    setCiStatusFilter(v);
                    setCiJobFilter("all");
                  }}
                />
              </div>
              {jobWorkflows.length > 0 && (
                <div className="pill-row">
                  <button
                    type="button"
                    className={ciWorkflowFilter === "all" ? "pill active" : "pill"}
                    onClick={() => {
                      setCiWorkflowFilter("all");
                      setCiJobFilter("all");
                    }}
                  >
                    All workflows
                  </button>
                  {jobWorkflows.map((wf) => (
                    <button
                      key={wf}
                      type="button"
                      className={ciWorkflowFilter === wf ? "pill active" : "pill"}
                      onClick={() => {
                        setCiWorkflowFilter(wf);
                        setCiJobFilter("all");
                      }}
                    >
                      {wf}
                    </button>
                  ))}
                </div>
              )}
              {workflowScopedJobs.length > 1 && (
                <div className="pill-row">
                  <button
                    type="button"
                    className={ciJobFilter === "all" ? "pill active" : "pill"}
                    onClick={() => setCiJobFilter("all")}
                  >
                    All jobs ({workflowScopedJobs.length})
                  </button>
                  {workflowScopedJobs.map((j) => (
                    <button
                      key={j.job}
                      type="button"
                      className={ciJobFilter === j.job ? "pill active" : "pill"}
                      onClick={() => setCiJobFilter(j.job)}
                    >
                      {j.job}{j.failed > 0 ? ` · ${j.failed} fail` : ""}
                    </button>
                  ))}
                </div>
              )}
              {!visibleJobSummaries.length && <p className="table-empty">No job telemetry matches the current filter.</p>}
            </section>

            {visibleJobSummaries.length > 0 && (
              <div className="job-split-stack">
                {visibleJobSummaries.map((summary) => (
                  <JobHealthCard key={summary.job} summary={summary} nxTasks={relevantNxTasks} />
                ))}
              </div>
            )}
            </details>
          </div>
        )}

        {activeTab === "screens" && (
          <div className="stack">
            <div className="charts">
              <section className="panel">
                <div className="panel-heading">
                  <div><h2>Native frame benchmark</h2><p>{journeyLabel(activeJourney)} · {native.name} · {native.title}</p></div>
                  <Tabs<NativeLane> label="Native platform" value={lane} options={[["ios-simulator", "iOS"], ["android", "Android"]]} onChange={setLane} />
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
  if (preview) {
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
