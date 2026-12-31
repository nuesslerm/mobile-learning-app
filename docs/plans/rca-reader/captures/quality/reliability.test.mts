import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const json = (file: string) => JSON.parse(readFileSync(new URL(file, import.meta.url), "utf8"));
const samples = json("reliability.json");
const inputs = json("../comparison/acquisition.json").set;

test("Given the Workers captures, when counting one press then each run has the matching ordered pair", () => {
  const groups = new Map<string, number[]>();
  for (const row of samples) {
    const input = inputs.find((item: { browser: string; case: string }) =>
      item.browser === row.browser && item.case === "workers");
    const mode = row.browser === "chrome" ? "hybrid" : "screenshot";
    assert.equal(row.mode, mode);
    assert.equal(row.acquisition, input.steps[row.press - 1][mode === "hybrid" ? mode : "image"].id);
    if (row.platform === "local-api") assert.equal(row.run, null);
    else assert.match(row.run, /^run-[a-f0-9]{16}$/);
    const key = row.run ?? row.trial;
    groups.set(key, [...(groups.get(key) ?? []), row.press]);
  }
  assert.equal(groups.size, 18);
  for (const pair of groups.values()) assert.deepEqual(pair, [1, 2]);
});

test("Given competing solution attempts, when summarizing then retain empty answers and both calls", () => {
  const counts: Record<string, number[]> = {};
  for (const row of samples) {
    const name = row.trial.replace(/[12]$/, "");
    const group = counts[name] ??= [0, 0, 0];
    group[0]++;
    group[1] += Number(row.status === "complete");
    group[2] += row.attempts.length;
    if (row.answerBytes) assert.match(row.sha256, /^[a-f0-9]{64}$/);
    else {
      assert.equal(row.status, "failed");
      assert.equal(row.sha256, null);
    }
    assert.ok([1, 2].includes(row.attempts.length));
    for (const call of row.attempts) {
      assert.equal(call.repair, false);
      assert.ok(0 <= call.start_ms && call.start_ms <= call.end_ms && call.end_ms < 31000);
      if (call.first_ms !== null) assert.ok(call.start_ms <= call.first_ms && call.first_ms <= call.end_ms);
    }
  }
  assert.deepEqual(counts, {
    models9: [8, 6, 16], overlap: [8, 6, 16], shortdraft: [8, 2, 16],
    preflight: [4, 3, 7], complement: [4, 2, 8], diverse: [4, 3, 8],
  });
});
