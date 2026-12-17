// @vitest-environment jsdom
import { performance as userTiming } from "node:perf_hooks";
import { afterEach, expect, it, vi } from "vitest";
import { readJson, readSnapshot } from "./data";
import { installDashboardTracing } from "./tracing";

const traces = () => userTiming.getEntriesByType("measure").filter((entry) => entry.name.startsWith("ci-dashboard.http.")) as PerformanceMeasure[];

afterEach(() => {
  vi.unstubAllGlobals();
  for (const entry of traces()) userTiming.clearMeasures(entry.name);
});

it("Given a published snapshot, when the dashboard refreshes, then it reads the v1 JSON path", async () => {
  const snapshot = {
    ok: true,
    schemaVersion: 1,
    runs: [],
    jobs: [],
    cacheLayers: [],
    nxMisses: [],
    slowSteps: [],
    tests: [],
    frames: [],
    react: [],
    suggestions: [],
  };
  const fetch = vi.fn().mockResolvedValue(new Response(JSON.stringify(snapshot)));
  vi.stubGlobal("fetch", fetch);
  const { signal } = new AbortController();
  await expect(readSnapshot(signal)).resolves.toEqual(snapshot);
  expect(fetch).toHaveBeenCalledWith(expect.stringMatching(/\/metrics\.v1\.json$/), { signal, cache: "no-cache" });
});

it("Given a working endpoint and two HTTP failures, when read, then User Timing records the result, duration and trace IDs", async () => {
  const fetch = vi.fn()
    .mockResolvedValueOnce(Response.json({ ok: true }))
    .mockResolvedValueOnce(new Response(null, { status: 429 }))
    .mockRejectedValueOnce(new TypeError("connection closed"));
  vi.stubGlobal("fetch", fetch);
  installDashboardTracing(userTiming);
  const { signal } = new AbortController();
  const url = "https://example.test/metrics.v1.json?filter=private";

  await expect(readJson(url, signal)).resolves.toEqual({ ok: true });
  await expect(readJson(url, signal)).rejects.toThrow("Request failed (429)");
  await expect(readJson(url, signal)).rejects.toThrow("connection closed");
  expect(fetch).toHaveBeenLastCalledWith(url, { signal, cache: "no-cache" });

  const entries = traces();
  expect(entries.map(({ detail }) => [detail.outcome, detail.status])).toEqual([["ok", 200], ["error", 429], ["error", undefined]]);
  for (const { detail, duration } of entries) {
    expect(detail).toMatchObject({ name: expect.stringMatching(/\/metrics\.v1\.json$/), traceId: expect.stringMatching(/^[a-f0-9]{32}$/), spanId: expect.stringMatching(/^[a-f0-9]{16}$/) });
    expect(duration).toBeGreaterThanOrEqual(0);
  }
});

it("Given repeated dashboard refreshes, when traces are recorded, then only the latest 64 remain", async () => {
  vi.stubGlobal("fetch", vi.fn(() => Promise.resolve(Response.json({}))));
  installDashboardTracing(userTiming);
  const { signal } = new AbortController();
  await readJson("/first.json", signal);
  await Promise.all(Array.from({ length: 64 }, () => readJson("/latest.json", signal)));

  expect(traces()).toHaveLength(64);
  expect(traces().every(({ detail }) => detail.name.endsWith("/latest.json"))).toBe(true);
});
