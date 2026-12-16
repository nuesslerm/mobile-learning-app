import type { Summary } from "./types";

export interface Delta {
  label: string;
  before: number;
  after: number;
  /** after − before; a rise is good when `higherIsBetter`. */
  change: number;
  better: boolean | null;
}

const rows: { label: string; pick: (s: Summary) => number; higherIsBetter: boolean }[] = [
  { label: "JS fps (avg)", pick: (s) => s.jsFps.avg, higherIsBetter: true },
  { label: "UI fps (avg)", pick: (s) => s.uiFps.avg, higherIsBetter: true },
  { label: "CPU % (avg)", pick: (s) => s.cpu.avg, higherIsBetter: false },
  { label: "Memory MB (avg)", pick: (s) => s.memMb.avg, higherIsBetter: false },
  { label: "Commits per sample", pick: (s) => (s.samples ? s.commits / s.samples : 0), higherIsBetter: false },
  { label: "Render ms per sample", pick: (s) => (s.samples ? s.renderMs / s.samples : 0), higherIsBetter: false },
];

/** Baseline against current; a change under 2% of the baseline counts as no change. */
export function compare(before: Summary, after: Summary): Delta[] {
  return rows.map(({ label, pick, higherIsBetter }) => {
    const b = pick(before);
    const a = pick(after);
    const change = a - b;
    const flat = Math.abs(change) <= Math.abs(b) * 0.02;
    return { label, before: b, after: a, change, better: flat ? null : higherIsBetter ? change > 0 : change < 0 };
  });
}
