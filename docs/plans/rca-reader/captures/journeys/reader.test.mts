import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (file: string) => readFileSync(new URL(file, import.meta.url));
const json = (file: string) => JSON.parse(read(file).toString());
const source = json("../comparison/acquisition.json").set;
const names = ["simulator", "web"];
const captures = new Set<string>();

for (const name of names) {
  const report = json(name + "/results.json");
  const byCase = new Map<string, typeof report.runs[number]>();
  const key = (row: {browser: string, case: string}) => row.browser + "/" + row.case;

  test(`Given the pilot windows, when replayed on ${name}, then every press uses the original bytes with a fresh ID`, () => {
    const modes = new Set();
    for (const row of report.runs) {
      const pair = source.find((item: {browser: string, case: string}) => key(item) === key(row));
      assert.ok(pair);
      assert.deepEqual(row.original, pair.recording);
      modes.add(row.mode);
      byCase.set(key(row), row);
      assert.equal(row.steps.length, 2);
      for (const [index, step] of row.steps.entries()) {
        const input = pair.steps[index][row.mode === "screenshot" ? "image" : row.mode];
        assert.equal(step.acquisition, input.id);
        assert.deepEqual(step.sha256, {
          ...(input.ax && { ax: input.ax.sha256 }),
          ...(input.image && { image: input.image.sha256 }),
        });
        assert.notEqual(step.capture, input.id);
        assert.ok(!captures.has(step.capture));
        captures.add(step.capture);
        assert.equal(step.question, row.problem);
        assert.ok(step.settledMs >= step.commandMs);
        assert.ok(step.observedMs >= step.settledMs);
      }
      const [first, next] = row.steps;
      assert.equal(first.capture, first.receipt);
      assert.equal(first.receipt, row.problem);
      assert.deepEqual(first.sourceIds, [first.capture]);
      assert.ok(next.sequence > first.sequence);
      if (next.receipt === first.receipt) {
        assert.deepEqual(next.sourceIds, first.sourceIds);
        assert.equal(next.firstDeltaMs, null);
        assert.equal(next.readerSha256, first.readerSha256);
      } else {
        assert.equal(next.previous, first.receipt);
        assert.equal(next.receipt, next.capture);
        assert.deepEqual(next.sourceIds, [first.capture, next.capture]);
      }
    }
    assert.deepEqual(modes, new Set(["ax", "screenshot", "hybrid"]));
    const expected = name === "simulator" ?
      source.filter((item: {case: string}) => ["flight", "oranges", "workers"].includes(item.case)) :
      source.filter((item: {case: string}) => ["flight", "oranges"].includes(item.case));
    assert.deepEqual([...byCase.keys()].sort(), expected.map(key).sort());
  });

  test(`Given both views on ${name}, when chat reopens, then each selected revision matches the saved answer`, () => {
    const latest = new Map<string, typeof report.runs[number]>();
    for (const row of report.runs) {
      if (row.checks) {
        latest.set(key(row) + "/" + row.mode, row);
        assert.equal(row.checks.length, 2);
        for (const [index, check] of row.checks.entries()) {
          assert.equal(check.press, row.steps[index].capture);
          assert.equal(check.answerSha256, row.steps[index].readerSha256);
          assert.equal(check.vectors, row.case === "flight" ? 4 : 5);
          assert.ok(check.passes >= 0 && check.passes <= check.vectors);
        }
      }
      const file = read(name + "/" + row.clip.file);
      assert.equal(createHash("sha256").update(file).digest("hex"), row.clip.sha256);
      assert.equal(row.harness.verdict, "pass");
      assert.match(row.harness.runId, /^run-[a-f0-9]+$/);
      assert.equal(row.chat.historySha256, row.chat.projectionSha256);
      if (row.chat.opened) {
        assert.ok(row.chat.frameSha256);
        assert.ok(row.chat.projectionSha256);
        assert.equal(row.chat.projectionSha256, row.steps[1].readerSha256);
      }
      assert.equal(row.passed, row.chat.opened && row.steps.every((step: {status: string}) => step.status === "complete"));
    }
    assert.deepEqual([...latest.keys()].sort(), [
      "chrome/flight/hybrid", "chrome/flight/screenshot", "chrome/oranges/ax",
      "firefox/flight/ax", "firefox/oranges/hybrid",
    ]);
    for (const row of latest.values()) {
      assert.ok(row.chat.opened, key(row));
      assert.ok(row.chat.answerVisible, key(row));
      assert.ok(row.passed);
      assert.equal(row.steps[1].status, "complete");
      assert.ok(row.steps[1].characters > 0);
    }
  });
}

test("Given the Python journeys, when Reader changes devices, then the channels and routing agree", () => {
  const simulator = json("simulator/results.json").runs;
  for (const web of json("web/results.json").runs) {
    const paired = simulator.findLast((item: typeof web) =>
      item.case === web.case && item.browser === web.browser && item.mode === web.mode);
    assert.ok(paired);
    assert.notEqual(paired.thread, web.thread);
    assert.equal(web.harness.metricsPosted, true);
    for (const [index, step] of web.steps.entries()) {
      assert.deepEqual(step.sha256, paired.steps[index].sha256);
      assert.equal(step.receipt === step.capture,
        paired.steps[index].receipt === paired.steps[index].capture);
      assert.equal(step.previous == null, paired.steps[index].previous == null);
      assert.equal(web.checks[index].programSha256, web.originalChecks[index].programSha256);
      assert.equal(web.checks[index].passes, web.checks[index].vectors);
    }
  }
});

test("Given the compact flight answer, when replayed, then the recordings follow the original clock and the answer survives chat", () => {
  const result = json("cues/results.json");
  const pair = result.hosted.find((r: { name: string }) => r.name === "chrome-flight");
  assert.ok(result.chat.reader);
  assert.equal(result.chat.reader, result.chat.history);
  assert.equal(pair.checks.length, 2);
  assert.ok(pair.checks.every((item: { passes: number }) => item.passes === 4));
  for (const target of ["iphone", "web"]) {
    const report = json("cues/" + target + "/report.json");
    const trace = json("cues/" + target + "/rca.json");
    const clip = read("cues/" + target + "/run.mp4");
    assert.equal(createHash("sha256").update(clip).digest("hex"), result.clips[target + ".mp4"]);
    for (const span of trace.spans) {
      assert.ok(span.endMs >= span.startMs && span.endMs <= report.durationS * 1000);
    }
    if (target === "iphone") {
      const starts = trace.spans.filter((s: {kind: string}) => s.kind === "capture");
      const ends = trace.spans.filter((s: {kind: string}) => s.kind === "settle");
      assert.equal(starts[0].startMs, trace.originMs);
      for (const [i, press] of pair.evidence.entries()) {
        assert.equal(ends[i].startMs - starts[i].startMs, press.settledMs);
      }
    }
  }
});
