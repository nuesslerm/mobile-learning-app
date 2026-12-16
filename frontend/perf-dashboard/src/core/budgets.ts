import type { TraceEvent, Summary } from "./types";

export interface Budget {
  label: string;
  value: string;
  limit: string;
  ok: boolean;
}

/** The numbers worth a look first: each is a measured value against a fixed budget. */
export function budgets(summary: Summary, events: TraceEvent[]): Budget[] {
  const stalls = events.filter((e) => e.name.startsWith("js.stall")).length;
  const perCommit = summary.commits > 0 ? summary.renderMs / summary.commits : 0;
  const list: Budget[] = [
    { label: "JS fps (avg)", value: summary.jsFps.avg.toFixed(1), limit: "≥ 55", ok: summary.jsFps.avg >= 55 },
    { label: "JS jank frames", value: String(summary.jsFps.jank), limit: "0", ok: summary.jsFps.jank === 0 },
    { label: "JS stalls over 50 ms", value: String(stalls), limit: "≤ 3", ok: stalls <= 3 },
    { label: "Render ms per commit", value: perCommit.toFixed(2), limit: "≤ 1", ok: perCommit <= 1 },
    { label: "CPU % (avg)", value: summary.cpu.avg.toFixed(1), limit: "≤ 30", ok: summary.cpu.avg <= 30 },
  ];
  if (summary.uiFps.max > 0) list.splice(1, 0, { label: "UI fps (avg)", value: summary.uiFps.avg.toFixed(1), limit: "≥ 55", ok: summary.uiFps.avg >= 55 });
  return list;
}
