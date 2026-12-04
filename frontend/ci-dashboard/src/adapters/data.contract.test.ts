// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest";
import { readSnapshot } from "./data";

afterEach(() => vi.unstubAllGlobals());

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
