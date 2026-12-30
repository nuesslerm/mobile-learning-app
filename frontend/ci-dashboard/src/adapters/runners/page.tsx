import * as ToggleGroup from "@radix-ui/react-toggle-group";
import { ArrowUpRight } from "lucide-react";
import { useCallback, useMemo } from "react";
import { Link, useParams, useSearchParams } from "react-router";

import { seconds } from "../../core/contracts";
import { hasPreviousRun, groupsOf, pickRunner, waterfall, type AxisStart, type RunnersDetail, type RunnersIndex, type RunSummary } from "../../core/runners";
import { repository, usePolling } from "../data";
import { BudgetReport } from "./budgets";
import { readRunners, readRunnersIndex } from "./data";
import { RunnerPanel } from "./runner-panel";
import { RunnersTable } from "./table";
import { Legend, RunnerWaterfall } from "./waterfall";

function Status({ conclusion }: { conclusion: string | null }) {
  const value = conclusion ?? "in_progress";
  return <span className={`status status-${value}`}><i />{value.replaceAll("_", " ")}</span>;
}

function RunPicker({ runs, active }: { runs: RunSummary[]; active: string }) {
  return (
    <nav className="run-picker" aria-label="Recent runs">
      {runs.map((run) => (
        <Link key={run.runId} to={`/runners/${run.runId}`} className={`run-pick${run.runId === active ? " active" : ""}`} aria-current={run.runId === active ? "page" : undefined}>
          <span className="run-pick-top">
            <code>{run.sha.slice(0, 7)}</code>
            <Status conclusion={run.conclusion} />
            <span className="run-pick-wall">{seconds(run.wallS)}</span>
          </span>
          <span className="run-pick-title" title={run.title}>{run.title}</span>
          <span className="run-pick-meta">{run.runners} runners · {run.budgetsOver ? `${run.budgetsOver} of ${run.budgetsTotal} budgets over` : `${run.budgetsTotal} budgets met`}</span>
        </Link>
      ))}
    </nav>
  );
}

function Summary({ detail }: { detail: RunnersDetail }) {
  const { run } = detail;
  const otherS = Math.max(0, run.runnerS - run.setupS - run.testS - run.postS);
  const parts: [string, number][] = [["queue", run.queueS], ["setup", run.setupS], ["tests", run.testS], ["post", run.postS], ...(otherS >= 1 ? [["other", otherS] as [string, number]] : [])];
  return (
    <p className="run-summary">
      <strong>{detail.runners.length} runners</strong> · <strong>{seconds(run.runnerS)}</strong> of runner time
      {parts.map(([label, value]) => <span key={label}> · {label} <strong>{seconds(value)}</strong></span>)}
      <span className="sep" />
      idle <strong>{seconds(run.idleS)}</strong> · saturated <strong>{seconds(run.saturatedS)}</strong>
      <span className="sep" />
      <a className="run-link" href={`https://github.com/${repository}/actions/runs/${run.runId}`}>Run {run.runId} <ArrowUpRight size={13} /></a>
    </p>
  );
}

function RunReport({ runId, runs }: { runId: string; runs: RunSummary[] | null }) {
  const read = useCallback((signal: AbortSignal) => readRunners(runId, signal), [runId]);
  const { value: detail, unavailable } = usePolling(read, 600_000);
  const [params, setParams] = useSearchParams();
  const from: AxisStart = params.get("axis") === "first-job" ? "first-job" : "run";
  const layout = useMemo(() => (detail ? waterfall(detail, from) : null), [detail, from]);
  if (!detail || !layout) {
    return <p className="table-empty">{unavailable ? `The runner report of run ${runId} is not published.` : "Loading the runner report…"}</p>;
  }
  const runner = pickRunner(detail, params.get("runner"));
  const update = (key: string, value: string) => setParams((prev) => { const next = new URLSearchParams(prev); next.set(key, value); return next; }, { replace: true });
  const select = (job: string) => update("runner", job);
  const selectAndShow = (job: string) => {
    select(job);
    document.getElementById("runner-panel")?.scrollIntoView({ behavior: "smooth", block: "start" });
  };
  return (
    <>
      <Summary detail={detail} />
      <BudgetReport budgets={detail.budgets} hasPrevious={hasPreviousRun(runs, detail.run.startedAt)} />
      <section className="panel" aria-label="Runner waterfall">
        <div className="panel-heading">
          <div><h2>Runner waterfall</h2><p>Time since the {from === "run" ? "run started" : "first runner started"}. Each bar is one runner split into its steps; the strip under it is its CPU, one cell per {detail.thresholds.sampleS} s sample.</p></div>
          <ToggleGroup.Root
            className="tabs"
            type="single"
            aria-label="Time axis starts at"
            value={from}
            onValueChange={(next) => { if (next === "run" || next === "first-job") update("axis", next); }}
          >
            <ToggleGroup.Item value="run">From the run start</ToggleGroup.Item>
            <ToggleGroup.Item value="first-job">From the first runner</ToggleGroup.Item>
          </ToggleGroup.Root>
        </div>
        <Legend thresholds={detail.thresholds} />
        <RunnerWaterfall layout={layout} selected={runner?.job ?? null} onSelect={select} />
      </section>
      {runner && <RunnerPanel key={runner.job} runner={runner} thresholds={detail.thresholds} />}
      <RunnersTable runners={detail.runners} groups={groupsOf(detail)} selected={runner?.job ?? null} onSelect={selectAndShow} />
    </>
  );
}

function Runs({ index, unavailable, runId, active }: { index?: RunnersIndex; unavailable: boolean; runId?: string; active?: string }) {
  if (index) return index.runs.length ? <RunPicker runs={index.runs} active={active ?? ""} /> : <p className="table-empty">No recent run has published a runner report yet.</p>;
  if (!unavailable) return <p className="table-empty">Loading runs…</p>;
  return runId ? null : <p className="table-empty">Runner reports are not published for this build.</p>;
}

export function RunnersPage() {
  const { runId } = useParams();
  const { value: index, unavailable } = usePolling(readRunnersIndex, 600_000);
  const active = runId ?? index?.runs[0]?.runId;
  return (
    <div className="stack runners">
      <Runs index={index} unavailable={unavailable ?? false} runId={runId} active={active} />
      {active ? <RunReport key={active} runId={active} runs={index?.runs ?? null} /> : null}
    </div>
  );
}
