import { describe, expect, it } from "vitest";
import { budgets } from "./budgets";
import { compare } from "./compare";
import { mostRepeated, slowest } from "./rank";
import type { Stat, Summary } from "./types";

const ev = (name: string, durationMs: number) => ({ t: 0, durationMs, name, error: false });
const stat = (avg: number, jank = 0): Stat => ({ avg, min: avg, p95: avg, max: avg, jank });
const summary = (over: Partial<Summary> = {}): Summary => ({ samples: 10, jsFps: stat(60), uiFps: stat(0), cpu: stat(10), memMb: stat(100), commits: 100, renders: 100, renderMs: 50, top: [], ...over });

describe("ranking", () => {
  it("given commits with different counts when ranked then they group under one name", () => {
    const events = [ev("react.commit ×3 · 5 renders · 2 ms", 20), ev("react.commit ×1 · 1 renders · 1 ms", 5), ev("GET /a", 300)];
    expect(mostRepeated(events)[0]).toMatchObject({ name: "react.commit", count: 2 });
    expect(slowest(events)[0]).toMatchObject({ name: "GET /a", maxMs: 300 });
  });
});

describe("budgets", () => {
  it("given jank and stalls when checked then those budgets fail and the healthy one passes", () => {
    const list = budgets(summary({ jsFps: stat(50, 4) }), [ev("js.stall", 80), ev("js.stall", 90), ev("js.stall", 70), ev("js.stall", 60)]);
    expect(list.filter((b) => !b.ok).map((b) => b.label)).toEqual(["JS fps (avg)", "JS jank frames", "JS stalls over 50 ms"]);
    expect(list.find((b) => b.label === "CPU % (avg)")?.ok).toBe(true);
  });
});

describe("compare", () => {
  it("given a lower cpu and the same fps when compared then cpu is better and fps is flat", () => {
    const deltas = compare(summary(), summary({ cpu: stat(5) }));
    expect(deltas.find((d) => d.label === "CPU % (avg)")?.better).toBe(true);
    expect(deltas.find((d) => d.label === "JS fps (avg)")?.better).toBeNull();
  });
});
