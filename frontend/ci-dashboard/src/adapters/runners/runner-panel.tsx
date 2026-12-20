import type { EChartsCoreOption } from "echarts/core";
import { useReducedMotion } from "motion/react";
import { useMemo, useState } from "react";

import { seconds } from "../../core/contracts";
import { phaseColor, sampleSeries, spanBars, tickLabel, type Runner, type Span, type Thresholds } from "../../core/runners";
import { EChart } from "../chart";
import { stepLabel } from "./waterfall";

const SERIES = [
  { column: "cpu", name: "CPU %", color: "#6ee7c0", axis: 0, unit: "%" },
  { column: "iowait", name: "iowait %", color: "#f3c878", axis: 0, unit: "%" },
  { column: "memMb", name: "Memory MB", color: "#b4a1ff", axis: 1, unit: "MB" },
  { column: "load1", name: "load1", color: "#78b7ff", axis: 2, unit: "" },
] as const;
const MEM_STEP_MB = 4000;
const mb = (v: number) => Math.round(v).toLocaleString("en");
const AXIS = { axisLine: { lineStyle: { color: "#2b3240" } }, axisLabel: { color: "#a3adbf", fontSize: 11 }, nameTextStyle: { color: "#8c96ab", fontSize: 10 } };

function chartOption(runner: Runner, thresholds: Thresholds, reduced: boolean): EChartsCoreOption {
  const lifetime = Math.max(1, runner.endedAt - runner.startedAt);
  const areas = runner.steps
    .filter((s) => s.phase !== "queue" && s.endedAt - s.startedAt >= 1)
    .map((s) => {
      const wide = (s.endedAt - s.startedAt) / lifetime > 0.07;
      const name = stepLabel(s.name);
      return [
        { name: wide ? (name.length > 22 ? `${name.slice(0, 21)}…` : name) : "", xAxis: s.startedAt - runner.startedAt, itemStyle: { color: `${phaseColor(s.phase)}1f`, borderColor: `${phaseColor(s.phase)}55`, borderWidth: 0.5 } },
        { xAxis: s.endedAt - runner.startedAt },
      ];
    });
  return {
    animation: !reduced,
    grid: { top: 30, right: 104, bottom: 56, left: 46 },
    legend: { bottom: 0, left: 0, itemWidth: 12, itemHeight: 3, textStyle: { color: "#a3adbf", fontSize: 11 } },
    tooltip: {
      trigger: "axis", renderMode: "richText", backgroundColor: "#191e2a", borderColor: "#323949", textStyle: { color: "#e7ebf8", fontSize: 12 },
      axisPointer: { type: "line", lineStyle: { color: "#4a5263" } },
    },
    xAxis: {
      type: "value", min: 0, max: lifetime, ...AXIS, splitLine: { show: false },
      axisLabel: { ...AXIS.axisLabel, formatter: (s: number) => tickLabel(Math.round(s)) },
    },
    yAxis: [
      { type: "value", min: 0, max: 100, ...AXIS, axisLabel: { ...AXIS.axisLabel, formatter: "{value}%" }, splitLine: { lineStyle: { color: "#232a37", type: "dashed" } } },
      {
        type: "value", min: 0, ...(runner.memTotalMb ? { max: Math.ceil(runner.memTotalMb / MEM_STEP_MB) * MEM_STEP_MB, interval: MEM_STEP_MB } : {}), name: "MB", position: "right",
        ...AXIS, axisLabel: { ...AXIS.axisLabel, formatter: (v: number) => mb(v) }, splitLine: { show: false },
      },
      { type: "value", min: 0, name: "load", position: "right", offset: 54, ...AXIS, splitLine: { show: false } },
    ],
    series: SERIES.map((s, i) => ({
      name: s.name, type: "line", yAxisIndex: s.axis, showSymbol: false, connectNulls: false,
      data: sampleSeries(runner, s.column),
      lineStyle: { color: s.color, width: i === 0 ? 1.8 : 1.2 }, itemStyle: { color: s.color },
      tooltip: { valueFormatter: (v: number | null) => (v == null ? "—" : `${s.axis === 1 ? mb(Number(v)) : Number(v).toFixed(s.axis === 0 ? 0 : 2)}${s.unit ? ` ${s.unit}` : ""}`) },
      areaStyle: i === 0 ? { color: { type: "linear", x: 0, y: 0, x2: 0, y2: 1, colorStops: [{ offset: 0, color: "#6ee7c033" }, { offset: 1, color: "#6ee7c000" }] } } : undefined,
      ...(i === 0 ? {
        markArea: { silent: true, label: { color: "#a3adbf", fontSize: 10, position: "top", distance: 4 }, data: areas },
        markLine: {
          silent: true, symbol: "none",
          label: { color: "#8c96ab", fontSize: 10, position: "insideStartTop", formatter: "{b}" },
          data: [
            { name: `idle < ${thresholds.idleCpuPct}%`, yAxis: thresholds.idleCpuPct, lineStyle: { color: "#8c96ab", type: "dashed", width: 1 } },
            { name: `saturated > ${thresholds.saturatedCpuPct}%`, yAxis: thresholds.saturatedCpuPct, lineStyle: { color: "#ff6a4d", type: "dashed", width: 1 } },
          ],
        },
      } : {}),
    })),
  };
}

const OUTCOME_COLOR: Record<string, string> = { ran: "#6ee7c0", hit: "#5ce1e6", failed: "#ff8a8a", running: "#f3c878" };
const MAX_BARS = 24;

function Spans({ title, runner, spans }: { title: string; runner: Runner; spans: Span[] }) {
  const [all, setAll] = useState(false);
  const bars = spanBars(runner, spans);
  const shown = all || bars.length <= MAX_BARS ? bars : [...bars].sort((a, b) => (b.ms ?? 0) - (a.ms ?? 0)).slice(0, MAX_BARS).sort((a, b) => a.left - b.left);
  if (!bars.length) return null;
  return (
    <div className="spans">
      <p className="spans-title">{title} <span>· {bars.length}{shown.length < bars.length ? `, the ${shown.length} longest shown` : ""}</span></p>
      <ul>
        {shown.map((b, i) => (
          <li key={`${b.name}-${i}`} title={`${b.name} · ${b.outcome} · ${((b.ms ?? 0) / 1000).toFixed(1)}s`}>
            <span className="spans-name">{b.name}</span>
            <span className="spans-track"><i style={{ left: `${b.left}%`, width: `${b.width}%`, background: OUTCOME_COLOR[b.outcome] ?? "#8c96ab" }} /></span>
            <span className={`spans-ms${b.outcome === "failed" ? " bad" : ""}`}>{b.outcome === "hit" ? "hit" : seconds((b.ms ?? 0) / 1000)}</span>
          </li>
        ))}
      </ul>
      {bars.length > MAX_BARS && <button type="button" className="raw-toggle" onClick={() => setAll((v) => !v)}>{all ? "Show the longest" : `Show all ${bars.length}`}</button>}
    </div>
  );
}

const fixed = (v: number | null, digits = 0, unit = "") => (v == null ? "—" : `${v.toFixed(digits)}${unit}`);

function Facts({ runner }: { runner: Runner }) {
  const facts: [string, string][] = [
    ["Cores", fixed(runner.cores)],
    ["CPU avg / p95", runner.cpuAvg == null ? "—" : `${fixed(runner.cpuAvg, 0, "%")} / ${fixed(runner.cpuP95, 0, "%")}`],
    ["Idle", runner.idleS == null ? "—" : seconds(runner.idleS)],
    ["Saturated", runner.saturatedS == null ? "—" : seconds(runner.saturatedS)],
    ["Memory peak", runner.memPeakMb == null ? "—" : `${mb(runner.memPeakMb)}${runner.memTotalMb == null ? "" : ` of ${mb(runner.memTotalMb)}`} MB`],
    ["Swap peak", fixed(runner.swapPeakMb, 0, " MB")],
    ["Load max", fixed(runner.load1Max, 2)],
    ["PSI CPU max", fixed(runner.psiCpuMax, 1, "%")],
    ["iowait avg", fixed(runner.iowaitAvg, 1, "%")],
    ["Read / write", runner.readMb == null ? "—" : `${mb(runner.readMb)} / ${mb(runner.writeMb ?? 0)} MB`],
  ];
  return (
    <dl className="facts">
      {facts.map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}
    </dl>
  );
}

export function RunnerPanel({ runner, thresholds }: { runner: Runner; thresholds: Thresholds }) {
  const reduced = useReducedMotion() ?? false;
  const option = useMemo(() => chartOption(runner, thresholds, reduced), [runner, thresholds, reduced]);
  return (
    <section className="panel runner-panel" id="runner-panel" aria-label={`Runner ${runner.job}`}>
      <div className="panel-heading">
        <div>
          <h2>{runner.job} <span className={`status status-${runner.conclusion ?? "unknown"}`}><i />{runner.conclusion ?? "unknown"}</span></h2>
          <p>{runner.runner} · {seconds(runner.secs)} on the runner{runner.queuedS ? ` after ${seconds(runner.queuedS)} in the queue` : ""} · {runner.steps.filter((s) => s.phase !== "queue").length} steps</p>
        </div>
      </div>
      {runner.samples
        ? <div className="runner-chart"><EChart option={option} height={300} label={`CPU, iowait, memory and load of ${runner.job} over its ${seconds(runner.secs)}`} /></div>
        : <p className="table-empty">This runner sent no samples, so its CPU and memory over time are unknown.</p>}
      <div className="runner-detail">
        <div>
          <Spans title="Units" runner={runner} spans={runner.units} />
          <Spans title="Nx tasks" runner={runner} spans={runner.tasks} />
          {!runner.units.length && !runner.tasks.length && <p className="table-empty">No units or Nx tasks were recorded on this runner.</p>}
        </div>
        <Facts runner={runner} />
      </div>
    </section>
  );
}
