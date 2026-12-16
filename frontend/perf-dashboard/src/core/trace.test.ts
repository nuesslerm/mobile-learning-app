import { describe, expect, it } from "vitest";
import { eventsInSecond, fractionAt, frameOf, inFrame, kindOf, merge, sampleIndexAt } from "./trace";

const ev = (t: number, durationMs = 10) => ({ t, durationMs, name: "GET /x", error: false });

describe("trace axis", () => {
  const times = Array.from({ length: 60 }, (_, i) => 100_000 + i * 1000);
  const frame = frameOf(times)!;

  it("given 60 samples when an event happened during the second a sample covers then it maps to that sample", () => {
    expect(sampleIndexAt(times[10]! - 500, frame, 60)).toBe(10);
  });

  it("given fewer samples than the window when an event is older than the first sample then it maps to no sample", () => {
    const f = frameOf(times.slice(0, 5))!;
    expect(sampleIndexAt(f.startMs + 100, f, 5)).toBeNull();
  });

  it("given a span that ended before the window when filtered then it is dropped", () => {
    expect(inFrame([ev(frame.startMs - 5000), ev(frame.startMs + 5000)], frame)).toHaveLength(1);
  });

  it("given the window edges when placed then fractions run 0 to 1", () => {
    expect([fractionAt(frame.startMs, frame), fractionAt(frame.endMs, frame)]).toEqual([0, 1]);
  });

  it("given events out of order when merged then they are sorted by start", () => {
    expect(merge([ev(5)], [ev(2)]).map((e) => e.t)).toEqual([2, 5]);
  });

  it("given event names when classified then each lands on its track", () => {
    expect(["GET /api/x", "ui.screen.home", "react.commit ×3 · 9 renders · 2.0 ms", "js.stall"].map(kindOf)).toEqual(["request", "screen", "commit", "stall"]);
  });

  it("given a second at index 2 when events are asked for then those overlapping it are returned", () => {
    const t = [1000, 2000, 3000];
    expect(eventsInSecond([ev(1200), ev(2500), ev(2900, 300)], t, 2).map((e) => e.t)).toEqual([2500, 2900]);
  });
});
