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

test("Given a design example and its declaration, when both Readers reopen chat then the saved model matches the revision", () => {
  const identities = new Set<string>();
  const scores = new Map<string, number>();
  const runs = json("review/worker-journeys.json");
  for (const run of runs) {
    const key = [run.service, run.platform, run.browser].join("/");
    assert.ok(!scores.has(key));
    assert.match(run.run, /^run-[a-f0-9]{16}$/);
    assert.ok(run.duration > 0);
    assert.match(run.checkout, /^[a-f0-9]{40}$/);
    const input = source.find((item: { browser: string; case: string }) =>
      item.case === "workers" && item.browser === run.browser);
    assert.equal(run.steps.length, 2);
    for (const [i, step] of run.steps.entries()) {
      const expected = input.steps[i][run.browser === "chrome" ? "hybrid" : "image"];
      assert.equal(step.source, expected.id);
      assert.equal(step.mode, run.browser === "chrome" ? "hybrid" : "screenshot");
      assert.equal(step.image, expected.image.sha256);
      assert.equal(step.ax, expected.ax?.sha256 ?? null);
      assert.notEqual(step.capture, step.source);
      assert.ok(!identities.has(step.capture));
      identities.add(step.capture);
      assert.equal(step.receipt, step.capture);
      assert.match(step.answer, /^[a-f0-9]{64}$/);
    }
    assert.equal(run.steps[1].previous, run.steps[0].receipt);
    assert.equal(run.history, run.steps[1].answer);
    assert.equal(run.chat, run.history);
    assert.equal(Object.keys(run.checks).length, 9);
    scores.set(key, Object.values(run.checks).filter(Boolean).length);
  }
  for (const browser of ["chrome", "firefox"]) {
    for (const platform of ["web", "ios"]) {
      assert.equal(scores.get("cbec8302a/" + platform + "/" + browser), 9);
      assert.equal(scores.get("20403406a/" + platform + "/" + browser), platform === "web" && browser === "firefox" ? 7 : 9);
    }
  }
  const first = runs.filter((run: { service: string }) => run.service === "cbec8302a");
  const times = (platform: string, key: string) => first
    .filter((run: { platform: string }) => run.platform === platform)
    .map((run: Record<string, string>) => Date.parse(run[key]));
  assert.ok(Math.max(...times("ios", "finish")) < Math.min(...times("web", "start")));
  assert.equal(identities.size, 24);
  const latest = runs.filter((run: { service: string }) => run.service === "43016214c");
  assert.equal(latest.length, 4);
  for (const run of latest) {
    assert.equal(scores.get([run.service, run.platform, run.browser].join("/")), 9);
    const expected = run.platform === "ios"
      ? run.browser === "chrome" ? "str" : "str = 'module'"
      : run.browser === "chrome" ? "Literal['module']" : "Literal['classic', 'module']";
    assert.deepEqual(run.initialFields, { name: "str", type: expected });
    for (const step of run.steps) assert.ok(step.observedMs > 0 && step.observedMs < 30_000);
  }
});

test("Given the same Firefox fares, when comparing both Readers, then both presses are accounted for and the saved answer survives", () => {
  const runs = json("review/flight-release.json");
  const pair = source.find((item: {case: string; browser: string}) =>
    item.case === "flight" && item.browser === "firefox");
  const presses = new Set<string>();
  const deadlines = new Set<string>();
  const recordings = new Set<string>();
  const comparisons = [
    ["43016214c", "ios"],
    ["31615d547", "ios"], ["31615d547", "web"],
    ["04d21c555", "ios"], ["04d21c555", "web"],
  ];
  for (const [service, client] of comparisons) {
    const group = runs.filter((run: {service: string; client: string}) =>
      run.service === service && run.client === client);
    assert.deepEqual(group.map((row: {mode: string}) => row.mode).sort(), ["ax", "hybrid", "screenshot"]);
    for (const row of group) {
      assert.match(row.videoHash, /^[a-f0-9]{64}$/);
      recordings.add(row.run);
      assert.equal(row.steps.length, 2);
      for (const [index, step] of row.steps.entries()) {
        const input = pair.steps[index][row.mode === "screenshot" ? "image" : row.mode];
        assert.equal(step.acquired, input.id);
        assert.notEqual(step.id.toLowerCase(), input.id.toLowerCase());
        presses.add(step.id);
        assert.equal(step.repeat, step.id !== step.receipt);
        if (step.repeat) {
          assert.equal(index, 1);
          assert.equal(step.receipt, row.steps[0].receipt);
          assert.equal(step.answer, row.steps[0].answer);
          assert.equal(step.solutionCalls, 0);
          assert.equal(step.solverFinishedMs, null);
        } else {
          assert.ok(step.solutionCalls > 0);
          if (step.status === "failed") {
            assert.ok(step.outcomes.includes("deadline"));
            deadlines.add(step.id);
            if (step.programChecks[0] === "no code") {
              assert.equal(step.solverFinishedMs, null);
              assert.deepEqual(step.outcomes, ["deadline", "deadline"]);
            } else if (index === 0) {
              assert.deepEqual(step.missing, ["Walkthrough"]);
              assert.deepEqual(step.programChecks, ["pass", "pass", "pass", "pass"]);
            } else {
              assert.deepEqual(step.missing, ["Code"]);
              assert.deepEqual(step.programChecks, ["pass", "pass", "pass", "wrong output"]);
              assert.ok(step.outcomes.includes("finished"));
            }
            continue;
          }
          assert.ok(step.solverFinishedMs > 0 && step.solverFinishedMs <= step.observedMs);
        }
        assert.equal(step.status, "complete");
        assert.deepEqual(step.programChecks, ["pass", "pass", "pass", "pass"]);
      }
      const saved = row.steps.filter((step: {status: string}) => step.status === "complete");
      assert.equal(row.chatHash, saved.at(-1)?.answer ?? null);
    }
  }
  assert.deepEqual(deadlines, new Set([
    "7C54BABD-8761-4DAF-9587-C0FA0476DF9C",
    "A1117C62-1E67-4E00-A831-5ABBC918A022",
    "B35EDF59-48FE-4411-BEB0-B1F38BB03256",
    "178F4987-C063-40CD-A1DD-5AEC2D41B329",
  ]));
  assert.equal(runs.length, 15);
  assert.equal(presses.size, 30);
  assert.equal(recordings.size, 15);
  for (const revision of ["31615d547", "04d21c555"]) {
    const times = (client: string, field: string) => runs.filter((run: {client: string; service: string}) =>
      run.service === revision && run.client === client).map((run: Record<string, string>) => Date.parse(run[field]));
    assert.ok(Math.max(...times("ios", "finished")) < Math.min(...times("web", "started")));
  }
});
