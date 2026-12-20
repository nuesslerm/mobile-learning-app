// @vitest-environment jsdom
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, expect, it, vi } from "vitest";
import { groupBudgets, waterfall } from "../core/runners";
import { readRunners, readRunnersIndex } from "./runners/data";

const fixtures = join(dirname(fileURLToPath(import.meta.url)), "../testing/runners");
const fixture = (file: string) => readFileSync(join(fixtures, file), "utf8");

afterEach(() => vi.unstubAllGlobals());

it("Given the published runner index, when the Runners page loads, then it reads ci/runners/index.json and lists the recorded run first", async () => {
  const fetch = vi.fn().mockResolvedValue(new Response(fixture("index.json")));
  vi.stubGlobal("fetch", fetch);
  const { signal } = new AbortController();

  const index = await readRunnersIndex(signal);

  expect(fetch).toHaveBeenCalledWith(expect.stringMatching(/\/ci\/runners\/index\.json$/), { signal, cache: "no-cache" });
  expect(index.runs[0]).toMatchObject({ runId: "50445268937", sha: expect.stringMatching(/^[0-9a-f]{40}$/), conclusion: "failure" });
  expect(index.runs[0]!.budgetsOver).toBeLessThanOrEqual(index.runs[0]!.budgetsTotal);
});

it("Given the recorded run 50445268937, when its runner file is read, then every runner, budget and sampled runner parses", async () => {
  const fetch = vi.fn().mockResolvedValue(new Response(fixture("50445268937.json")));
  vi.stubGlobal("fetch", fetch);
  const { signal } = new AbortController();

  const detail = await readRunners("50445268937", signal);

  expect(fetch).toHaveBeenCalledWith(expect.stringMatching(/\/ci\/runners\/50445268937\.json$/), { signal, cache: "no-cache" });
  expect(detail.runners.find((r) => r.job === "rust-flow 16/29")).toMatchObject({ lane: "rust-flow", shard: 16, of: 29, cores: 4 });
  expect(detail.runners.filter((r) => r.samples).every((r) => r.samples!.cpu.length === r.samples!.t.length)).toBe(true);
  const groups = groupBudgets(detail.budgets);
  expect(groups.attention.length + groups.within.length + groups.unmeasured.length).toBe(detail.budgets.length);
  expect(waterfall(detail).rows.filter((r) => r.kind === "runner")).toHaveLength(detail.runners.length);
});

it("Given a document of another schema or a path-like id, when read, then the runner file is refused", async () => {
  vi.stubGlobal("fetch", vi.fn().mockResolvedValue(Response.json({ ok: true, schema: "ci-runners/2", runners: [] })));
  const { signal } = new AbortController();

  await expect(readRunners("50445268937", signal)).rejects.toThrow("ci-runners/1");
  await expect(readRunners("../metrics.v1", signal)).rejects.toThrow("not a run id");
});
