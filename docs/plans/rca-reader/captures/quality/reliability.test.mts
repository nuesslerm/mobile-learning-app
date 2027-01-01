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

test("Given provider usage, when estimating cost then missing prices stay unknown", () => {
  const calls = samples.flatMap((row: { attempts: unknown[] }) => row.attempts);
  const known = calls.filter((call: { reported_cost: number | null }) => call.reported_cost !== null);
  assert.equal(known.length, 22);
  assert.equal(calls.length, 71);
  const total = known.reduce((sum: number, call: { reported_cost: number }) => sum + call.reported_cost, 0);
  assert.equal(total.toFixed(6), "0.035792");
});

test("Given successful harness runs, when scoring programs then keep repeated failures and timeouts", () => {
  const rows = json("signatures.json");
  const baseline = [...json("../comparison/hosted.json").samples, ...json("../expanded/results.json").samples];
  const passed = [0, 0];
  const keys = new Set();
  for (const row of rows) {
    const source = baseline.find(sample => sample.tag === row.prior);
    assert.equal(source.step, row.step);
    assert.equal(source.mode, row.mode);
    assert.equal(row.harness.verdict, "pass");
    keys.add([source.browser, source.case, row.mode, row.step].join("/"));
    if (row.stress?.result === "pass") {
      assert.deepEqual(row.checks, ["pass", "pass", "pass", "pass"]);
      passed[row.step - 1]++;
    } else assert.ok(row.status === "failed" || row.checks.some((s: string) => s.includes("deque")));
  }
  assert.equal(rows.length, 12);
  assert.equal(keys.size, 12);
  assert.deepEqual(passed, [4, 5]);
});

const designRuns = json("design-results.json");

test("Given design trials, when reviewing the benchmark then never count a saved answer as a visible success", () => {
  const cases = new Map<string, number[]>();
  for (const row of designRuns) {
    const input = inputs.find((item: { browser: string; case: string }) =>
      item.browser === row.browser && item.case === "workers");
    const mode = row.browser === "chrome" ? "hybrid" : "image";
    assert.equal(row.acquisition, input.steps[row.press - 1][mode].id);
    const key = row.run ?? [row.trial, row.browser].join("/");
    cases.set(key, [...(cases.get(key) ?? []), row.press]);
    assert.match(row.service, /^[0-9a-f]{9}$/);
    if (row.run) assert.match(row.run, /^run-[a-f0-9]{16}$/);
    if (row.receiptCheck) {
      assert.ok(row.run);
      assert.equal(row.status, "complete");
      assert.ok(row.baseComplete);
    }
    if (row.checks) {
      assert.match(row.codeSha256, /^[0-9a-f]{64}$/);
      assert.equal(row.press, 2);
    }
  }
  for (const pair of cases.values()) assert.deepEqual(pair, [1, 2]);
  assert.equal(designRuns.length, 44);
  assert.ok(designRuns.some((r: { baseComplete: boolean; status: string; receiptCheck: boolean }) => r.baseComplete && r.status === "failed" && !r.receiptCheck));
});

test("Given an eight second classification, when the backup is overdue then it starts as soon as the route is confirmed", () => {
  const delays = new Map<string, number[]>();
  for (const r of designRuns) {
    if (r.press !== 2 || !["identity", "clearclock", "confirmed"].includes(r.trial)) continue;
    const route = r.routeAttempts.find((c: { provider_finished: boolean }) => c.provider_finished);
    if (!route || !r.attempts[1] || route.end_ms < 5000) continue;
    const delay = r.attempts[1].start_ms - route.end_ms;
    delays.set(r.trial, [...(delays.get(r.trial) ?? []), delay]);
  }
  assert.equal(delays.get("identity")?.length, 4);
  assert.ok(delays.get("identity")?.every(delay => delay > 4500));
  assert.deepEqual(delays.get("clearclock"), [196, 194]);
  assert.ok(delays.get("confirmed")?.every(delay => delay >= 0 && delay < 1500));
});

const attempts = json("attempts.json");

test("Given a working model, when no text arrives then activity alone cannot count as a response", () => {
  let silentDeadlines = 0;
  let unknownCosts = 0;
  for (const row of attempts) {
    const input = inputs.find((item: { browser: string; case: string }) =>
      item.browser === row.browser && item.case === "workers");
    const mode = row.browser === "chrome" ? "hybrid" : "image";
    assert.equal(row.acquisition, input.steps[row.press - 1][mode].id);
    assert.ok(row.attempts.length > 0);
    for (const call of [...row.attempts, ...row.routeAttempts]) {
      if (call.reported_cost === null) unknownCosts++;
      if (call.first_activity_ms != null) {
        assert.ok(call.first_activity_ms >= call.start_ms);
        assert.ok(call.first_activity_ms <= call.end_ms);
        if (call.first_ms != null) assert.ok(call.first_ms >= call.first_activity_ms);
        else if (call.outcome === "deadline") silentDeadlines++;
      }
      if (call.first_ms != null) assert.ok(call.first_ms <= call.end_ms);
      if (call.outcome === "cancelled") assert.equal(call.provider_finished, false);
    }
    if (row.checks) assert.match(row.codeSha256, /^[0-9a-f]{64}$/);
    if (row.receiptCheck) {
      assert.match(row.run, /^run-[a-f0-9]{16}$/);
      assert.equal(row.status, "complete");
    }
  }
  assert.ok(silentDeadlines > 0);
  assert.ok(unknownCosts > 0);
});

test("Given apparently correct revisions, when checking ownership then a repeated default still fails review", () => {
  const prior = attempts.filter((row: { trial: string; press: number }) => row.trial === "connected" && row.press === 2);
  assert.equal(prior.length, 2);
  for (const row of prior) {
    assert.equal(Object.keys(row.checks).length, 9);
    assert.ok(Object.values(row.checks).every(Boolean));
    assert.equal(row.structure.singleOwnerPerChoice, false);
  }
  const hosted = attempts.filter((row: { trial: string }) => row.trial === "scopedlive");
  assert.equal(hosted.length, 8);
  assert.ok(hosted.every((row: { receiptCheck: boolean }) => row.receiptCheck));
  assert.equal(hosted.filter((row: { checks?: Record<string, boolean> }) =>
    row.checks && Object.values(row.checks).every(Boolean)).length, 1);
});

test("Given a scrolled proposal, when routing drops new evidence then a reused receipt cannot count as a revision", () => {
  const followup = (trial: string) => attempts.find((r: { trial: string; browser: string; press: number }) =>
    r.trial === trial && r.browser === "chrome" && r.press === 2);
  const ignored = followup("retained");
  const delivered = followup("pagechange");
  assert.equal(ignored.acquisition, delivered.acquisition);
  assert.equal(ignored.reusedReceipt, true);
  assert.equal(delivered.reusedReceipt, false);
  assert.equal(delivered.status, "complete");
  assert.equal(Object.keys(delivered.checks).length, 9);
  assert.ok(Object.values(delivered.checks).every(Boolean));
});

test("Given two Flight timeouts, when scoring the first press then separate runnable code from a blank answer", () => {
  const trials = json("backup-python.json");
  const first = trials.filter((r: { trial: string; task: string; press: number }) =>
    r.trial === "retainedcode" && r.task === "flight" && r.press === 1);
  assert.equal(first.length, 2);
  assert.ok(first.every((r: { status: string }) => r.status === "failed"));
  assert.equal(first.filter((r: { codeSha256: string | null }) => r.codeSha256 === null).length, 1);
  assert.deepEqual(first.find((r: { codeSha256: string | null }) => r.codeSha256 !== null).checks, Array(4).fill("pass"));
  for (const row of trials) {
    if (row.codeSha256) assert.match(row.codeSha256, /^[0-9a-f]{64}$/);
    if (row.reusedReceipt) {
      const earlier = trials.find((x: typeof row) => x.trial === row.trial && x.browser === row.browser && x.task === row.task && x.press === 1);
      assert.equal(row.codeSha256, earlier.codeSha256);
    }
  }
});

test("Given two views of a design, when checking the revision then keep first-view guesses separate", () => {
  const cases = json("defaults.json");
  assert.equal(cases.length, 16);
  for (const row of cases) {
    const input = inputs.find((item: { browser: string; case: string }) =>
      item.browser === row.browser && item.case === "workers");
    const mode = row.browser === "chrome" ? "hybrid" : "image";
    assert.deepEqual(row.source, input.steps.map((s: Record<string, { id: string }>) => s[mode].id));
    assert.equal(row.status.length, 2);
    assert.equal(row.digest.length, 2);
    for (const hash of row.digest) assert.match(hash, /^[0-9a-f]{64}$/);
    if (row.executionExit === 0) assert.equal(Object.keys(row.checks).length, 9);
    else assert.equal(row.checks, null);
  }
  const hosted = cases.filter((r: { client: string }) => r.client !== "local-api");
  assert.equal(hosted.length, 4);
  for (const row of hosted) {
    assert.match(row.run, /^run-[a-f0-9]{16}$/);
    assert.ok(Object.values(row.checks).every(Boolean));
  }
  assert.equal(hosted.filter((r: { firstTypeDefaults: string[] }) => r.firstTypeDefaults.length).length, 3);
});

test("Given identical recorded flights and grids, when scoring a fix then keep failures and reused answers on the correct press", () => {
  const cases = json("fares.json");
  assert.equal(cases.length, 24);
  for (const [index, row] of cases.entries()) {
    const input = inputs.find((item: { browser: string; case: string }) =>
      item.browser === row.browser && item.case === row.task);
    const mode = row.mode === "screenshot" ? "image" : row.mode;
    assert.equal(row.source, input.steps[row.press - 1][mode].id);
    assert.equal(row.source, cases[index % 12].source);
    assert.equal(row.press, (index % 2) + 1);
    if (row.retained) {
      assert.equal(row.press, 2);
      assert.equal(row.code, cases[index - 1].code);
      assert.deepEqual(row.checks, cases[index - 1].checks);
    }
    if (row.code) assert.equal(row.checks.length, row.task === "flight" ? 4 : 5);
  }
  assert.equal(cases[0].checks[0], "ValueError");
  assert.equal(cases[4].status, "failed");
  assert.equal(cases[4].code, null);
  assert.deepEqual(cases[12].checks, Array(4).fill("pass"));
});

test("Given a failed AX answer, when replaying the same follow-up then account for the shared budget and partial recovery", () => {
  const cases = json("recovery.json");
  const source = inputs.find((item: { browser: string; case: string }) =>
    item.browser === "firefox" && item.case === "oranges").steps[1].ax.id;
  assert.equal(cases.length, 3);
  for (const row of cases) {
    assert.equal(row.source, source);
    assert.equal(row.calls.length, 2);
    const [primary, backup] = row.calls;
    assert.equal(primary.backup, false);
    assert.equal(backup.backup, true);
    assert.ok(primary.startMs < 100);
    assert.ok(backup.startMs >= 5000);
    assert.equal(primary.characters, backup.characters);
    assert.equal(backup.result, "deadline");
    assert.equal(row.status, "failed");
    assert.ok(row.missing.includes("Example"));
  }
  assert.ok(cases[1].calls[0].characters < cases[0].calls[0].characters);
  assert.deepEqual(cases[1].checks, ["no code"]);
  assert.deepEqual(cases[2].checks, Array(5).fill("pass"));
  assert.match(cases[2].code, /^[0-9a-f]{64}$/);
});

test("Given the same six pairs, when comparing routes then separate retained results and missing receipts from fresh solutions", () => {
  const cases = json("routes.json");
  assert.equal(cases.length, 36);
  for (const [index, row] of cases.entries()) {
    const input = inputs.find((item: { browser: string; case: string }) =>
      item.browser === row.browser && item.case === row.task);
    const mode = row.mode === "screenshot" ? "image" : row.mode;
    assert.equal(row.source, input.steps[row.press - 1][mode].id);
    assert.equal(row.source, cases[index % 12].source);
    assert.equal(row.press, (index % 2) + 1);
    if (row.retained) {
      assert.equal(row.press, 2);
      assert.equal(row.code, cases[index - 1].code);
      assert.deepEqual(row.checks, cases[index - 1].checks);
    }
    if (row.status === "no receipt") {
      assert.equal(row.code, null);
      assert.deepEqual(row.checks, []);
    } else if (row.code) {
      assert.equal(row.checks.length, row.task === "flight" ? 4 : 5);
    }
  }
  assert.equal(cases[4].checks[3], "wrong output");
  assert.equal(cases[10].checks[0], "wrong output");
  assert.deepEqual(cases[16].checks, Array(4).fill("pass"));
  assert.deepEqual(cases[22].checks, Array(5).fill("pass"));
  assert.equal(cases[23].status, "no receipt");
  assert.deepEqual(cases[35].checks, Array(5).fill("pass"));
});

test("Given the same captures, when checking transcription order then measure fresh code separately from retained answers", () => {
  const cases = json("transcription.json");
  const receipts = new Map<string, { digest: string | null; checks: string[] }>();
  let retained = 0;
  let deferred = 0;
  for (const row of cases) {
    const input = inputs.find((item: { browser: string; case: string }) =>
      item.browser === row.browser && item.case === row.task);
    const mode = row.mode === "screenshot" ? "image" : row.mode;
    assert.equal(row.source, input.steps[row.press - 1][mode].id);
    const key = [row.trial, row.task, row.browser, row.mode].join("/");
    if (row.press === 1) {
      assert.ok(!receipts.has(key));
      receipts.set(key, row);
    } else {
      assert.equal(row.press, 2);
      assert.ok(receipts.has(key));
    }
    for (const ms of Object.values(row.delta_ms)) {
      if (ms !== null) assert.ok(typeof ms === "number" && ms >= 0 && ms <= row.settled_ms);
    }
    if (row.retained) {
      retained++;
      assert.equal(row.press, 2);
      assert.equal(row.delta_ms.code, null);
      assert.equal(row.digest, receipts.get(key)!.digest);
      assert.deepEqual(row.checks, receipts.get(key)!.checks);
    }
    const { code, sources } = row.delta_ms;
    if (code !== null && sources !== null && sources > code) deferred++;
    if (row.digest) assert.match(row.digest, /^[0-9a-f]{64}$/);
    else assert.deepEqual(row.checks, ["no code"]);
  }
  assert.equal(receipts.size * 2, cases.length);
  assert.ok(retained > 0 && deferred > 0);
});

test("Given two image allocations, when comparing both presses then match source bytes and verify actual model input sizes", () => {
  const allocations = new Map<string, Set<string>>();
  for (const row of json("pixels.json")) {
    if (row.trial === "couponcheck") continue;
    const source = inputs.find((item: { browser: string; case: string }) =>
      item.browser === row.browser && item.case === row.task).steps[row.press - 1].image;
    assert.equal(row.source, source.id);
    assert.equal(row.mode, "screenshot");
    const variants = allocations.get(row.source) ?? new Set<string>();
    assert.ok(!variants.has(row.trial));
    variants.add(row.trial);
    allocations.set(row.source, variants);
    if (!row.retained) assert.ok(row.calls.some((call: { role: string }) => call.role === "solution"));
    for (const call of row.calls) {
      if (call.role !== "solution" || call.repair) continue;
      const full = call.backup === (row.trial === "pixelcheck");
      assert.deepEqual(call.images.at(-1), full ? [3024, 1900] : [1512, 950]);
    }
  }
  assert.equal(allocations.size, 8);
  for (const trials of allocations.values()) assert.deepEqual(trials, new Set(["pixelcheck", "originalcheck"]));
});

test("Given a sample call before a declaration, when scoring the model then distinguish inferred choices from defaults", () => {
  const cases = json("declarations.json");
  const pairings = new Set<string>();
  let guessedDefaults = 0;
  let earlyLiterals = 0;
  for (const row of cases) {
    const input = inputs.find((item: { browser: string; case: string }) =>
      item.browser === row.browser && item.case === "workers");
    const mode = row.browser === "chrome" ? "hybrid" : "image";
    assert.deepEqual(row.source, input.steps.map((s: Record<string, { id: string }>) => s[mode].id));
    const key = [row.trial, row.client, row.browser].join("/");
    assert.ok(!pairings.has(key));
    pairings.add(key);
    assert.deepEqual(row.status, ["complete", "complete"]);
    assert.ok(row.revised && row.firstCodeParsed);
    assert.equal(row.executionExit, 0);
    assert.equal(Object.keys(row.checks).length, 9);
    assert.ok(Object.values(row.checks).every(Boolean));
    if (row.trial.startsWith("cuelearn")) {
      assert.deepEqual(row.firstTypeDefaults, []);
      if (row.firstLiteralTypes.length) earlyLiterals++;
    } else if (row.firstTypeDefaults.length) {
      guessedDefaults++;
    }
  }
  assert.equal(pairings.size, 10);
  assert.equal(guessedDefaults, 3);
  assert.equal(earlyLiterals, 3);
});

test("Given an unavailable primary, when checking completed backups then keep semantic failures separate", () => {
  const sources = [...inputs, ...json("../expanded/acquisition.json").set];
  const seen = new Set<string>();
  let passed = 0;
  let checks = 0;
  let correct = 0;
  for (const row of json("reserve.json")) {
    const source = sources.find(item => item.browser + "-" + item.case === row.case);
    assert.equal(row.source, source.steps[0][row.mode === "screenshot" ? "image" : row.mode].id);
    assert.ok(!seen.has(row.source));
    seen.add(row.source);
    assert.equal(row.provider, "minimax/MiniMax-M3");
    assert.equal(row.variant, "none");
    assert.ok(row.backup && row.valid && row.status === "complete");
    assert.ok(row.start >= 5000 && row.start < row.end && row.end <= row.checked && row.checked <= 30000);
    assert.match(row.program, /^[a-f0-9]{64}$/);
    assert.ok(row.checks.length > 0);
    const count = row.checks.filter((check: string) => check === "pass").length;
    if (count === row.checks.length) passed++;
    checks += row.checks.length;
    correct += count;
  }
  assert.deepEqual([seen.size, passed, correct, checks], [14, 12, 52, 61]);
});

test("Given the same six first presses, when the alternate gets extra guidance then report losses alongside recoveries", () => {
  const prior = json("reserve.json");
  const count = (row: { checks: string[] }) => row.checks.filter(value => value === "pass").length;
  const changes = new Map<string, number>();
  for (const row of json("reserve-instructions.json")) {
    const before = prior.find((attempt: { source: string }) => attempt.source === row.source);
    assert.deepEqual([row.case, row.mode, row.checks.length], [before.case, before.mode, before.checks.length]);
    assert.ok(row.backup && row.valid && row.provider === before.provider && row.variant === before.variant);
    assert.ok(row.start >= 5000 && row.start < row.end && row.end <= row.checked && row.checked <= 30000);
    assert.ok(!changes.has(row.source));
    changes.set(row.source, count(row) - count(before));
  }
  assert.deepEqual([...changes.values()].sort((a, b) => a - b), [-2, -1, 0, 0, 4, 5]);
});

test("Given a declaration on another page, when judging revisions then retain missing fields and timed-out backups", () => {
  const keys = new Set<string>();
  const scores: Record<string, number[]> = {};
  for (const row of json("design-revision.json")) {
    const source = inputs.find((item: { browser: string; case: string }) =>
      item.browser === row.browser && item.case === "workers");
    const mode = row.browser === "chrome" ? "hybrid" : "image";
    assert.deepEqual(row.source, source.steps.map((step: Record<string, { id: string }>) => step[mode].id));
    const key = [row.trial, row.client, row.browser].join("/");
    assert.ok(!keys.has(key));
    keys.add(key);
    assert.ok(row.revised && row.status[0] === "complete");
    if (row.trial === "cuelive") assert.match(row.run, /^run-[a-f0-9]{16}$/);
    if (!row.checks) assert.equal(row.status[1], "failed");
    else {
      assert.equal(row.status[1], "complete");
      assert.equal(row.executionExit, 0);
      assert.equal(Object.keys(row.checks).length, 9);
    }
    (scores[row.trial] ??= []).push(row.checks ? Object.values(row.checks).filter(Boolean).length : 0);
  }
  for (const values of Object.values(scores)) values.sort();
  assert.deepEqual(scores, { cuelive: [7, 9, 9, 9], splitdeclarations: [0, 9], callscreen: [9, 9] });
});

test("Given shared quota exhaustion, when comparing plans then count failed submissions and refused follow-ups", () => {
  const scores: Record<string, number[]> = {};
  for (const row of json("provider-plans.json")) {
    const source = inputs.find((item: { browser: string; case: string }) =>
      item.browser === row.browser && item.case === "workers");
    const mode = row.browser === "chrome" ? "hybrid" : "image";
    const count = row.secondReceipt === false ? 1 : 2;
    assert.deepEqual(row.source, source.steps.slice(0, count).map((step: Record<string, { id: string }>) => step[mode].id));
    assert.equal(row.status.length, count);
    assert.equal(row.ms.length, count);
    if (row.trial === "calllive") assert.match(row.run, /^run-[a-f0-9]{16}$/);
    if (row.checks) {
      assert.deepEqual(row.status, ["complete", "complete"]);
      assert.equal(row.executionExit, 0);
      assert.equal(Object.keys(row.checks).length, 9);
    } else if (count === 2) assert.deepEqual(row.status, ["failed", "failed"]);
    else assert.equal(row.status[0], row.trial === "defaults" ? "complete" : "failed");
    (scores[row.trial] ??= []).push(row.checks ? Object.values(row.checks).filter(Boolean).length : 0);
  }
  for (const values of Object.values(scores)) values.sort();
  assert.deepEqual(scores, { calllive: [0, 4, 9, 9], defaults: [0], defaultsgo: [0], defaultsgoeffort: [9, 9], crossplan: [0, 9] });
});

test("Given a longer trial window, when scoring a press then separate late answers, timeouts and reused results", () => {
  const rows = json("completion-window.json");
  const seen = new Set<string>();
  const late: number[] = [];
  for (const row of rows) {
    const key = [row.browser, row.case, row.mode, row.step].join("/");
    const input = inputs.find((item: { browser: string; case: string }) =>
      item.browser === row.browser && item.case === row.case);
    assert.ok([30, 45].includes(row.limit));
    assert.equal(row.source, input.steps[row.step - 1][row.mode === "screenshot" ? "image" : row.mode].id);
    assert.ok(!seen.has(row.limit + key));
    seen.add(row.limit + key);
    assert.equal(row.reuse, row.id !== row.receipt);
    if (row.reuse) {
      assert.equal(row.step, 2);
      assert.equal(row.solutionMs, null);
      assert.ok(rows.some((prior: { id: string }) => prior.id === row.receipt));
    } else if (row.status === "complete") {
      assert.ok(row.firstMs > 0 && row.firstMs <= row.codeMs && row.codeMs <= row.solutionMs);
      assert.ok(row.solutionMs <= row.limit * 1000);
      if (row.solutionMs > 30000) {
        assert.equal(row.case, "flight");
        assert.deepEqual(row.checks, ["pass", "pass", "pass", "pass"]);
        late.push(row.firstMs > 30000 ? 0 : row.codeMs > 30000 ? 1 : 2);
      }
    } else {
      assert.ok(row.calls.some((call: { outcome: string }) => call.outcome === "deadline"));
    }
  }
  assert.equal(seen.size, 16);
  assert.deepEqual(late.sort(), [0, 1, 2]);
});

test("Given a call before its declaration, when the first model sees only the example then preserve open field types", () => {
  const trials = json("evidence-kind.json");
  const samples = new Set<string>();
  for (const row of trials) {
    const input = inputs.find((item: { browser: string; case: string }) =>
      item.browser === row.browser && item.case === "workers");
    const mode = row.browser === "chrome" ? "hybrid" : "image";
    assert.deepEqual(row.source, input.steps.map((step: Record<string, { id: string }>) => step[mode].id));
    const key = row.series + "/" + row.browser;
    assert.ok(!samples.has(key));
    samples.add(key);
    if (row.series === "bullets") {
      assert.deepEqual(row.fields, { name: "str", type: "str" });
      assert.deepEqual(row.statuses, ["complete", "complete"]);
      assert.equal(row.checks, 9);
    } else if (row.series === "basis") {
      assert.ok(row.statuses.includes("failed"));
    } else {
      assert.match(row.fields.type, /^Literal\[/);
    }
  }
  assert.equal(samples.size, 8);
  assert.ok(samples.has("bullets/chrome") && samples.has("bullets/firefox"));
});
