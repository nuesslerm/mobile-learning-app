import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (file: string) => readFileSync(new URL(file, import.meta.url));
const json = (file: string) => JSON.parse(read(file).toString());
const hash = (data: Buffer) => createHash("sha256").update(data).digest("hex");
const tasks = json("cases.json");
const inputs = json("acquisition.json");
const pilot = json("../pilot.json");

test("Given the six pilot cases, when expanding Chrome and Firefox, then no local controls count as live pages", () => {
  const cases = [...pilot.cases, ...tasks];
  assert.equal(new Set(cases.map(item => item.id)).size, 30);
  assert.equal(cases.length, 30);
  assert.equal(inputs.set.length, 28);
  assert.equal(inputs.preflight.length, 5);
  for (const [category, count] of Object.entries({leetcode: 7, competitive: 4, notes: 4, feature: 3, debug: 3, tests: 3})) {
    assert.equal(tasks.filter((row: {category: string}) => row.category === category).length, count);
  }
  for (const item of cases) {
    assert.equal(item.source, "live");
    assert.ok(["leetcode.com", "cses.fi", "docs.google.com", "www.typescriptlang.org"].includes(new URL(item.url).hostname));
    if (item.file) assert.equal(hash(read(item.file)), item.sha256);
  }
  const keys = inputs.set.map((x: {browser: string, case: string}) => x.browser + "/" + x.case);
  for (const row of tasks) {
    assert.ok(keys.includes("chrome/" + row.id));
    assert.ok(row.useful && row.accept);
    assert.ok(row.steps[0].facts && row.steps[1].facts);
    assert.equal(row.steps[0].route, "root");
    assert.ok(row.vectors?.length || row.checks || row.reference);
  }
  for (const id of ["tree", "focus", "join", "page"]) assert.ok(keys.includes("firefox/" + id));
});

test("Given two views per window, when comparing three capture modes, then each timed press retains both channel boundaries where requested", () => {
  const ids = new Set();
  for (const item of [...inputs.set, ...inputs.preflight]) {
    const {width, height, scale, builtIn} = item.frame;
    assert.deepEqual([width, height, scale, builtIn], [1512, 950, 2, true]);
    for (const video of [item.recording, item.firstRecording]) {
      if (video?.file) assert.equal(hash(read(video.file)), video.sha256);
    }
    assert.equal(item.steps.length, 2);
    for (const view of item.steps) {
      for (const mode of ["ax", "image", "hybrid"]) {
        const sample = view[mode];
        assert.ok(!ids.has(sample.id));
        ids.add(sample.id);
        const channels = mode === "hybrid" ? ["ax", "image"] : [mode];
        assert.deepEqual(sample.delivered, channels);
        assert.ok(sample.at > 0 && sample.payloadBytes > 0);
        for (const type of channels) {
          const data = sample[type];
          if (inputs.set.includes(item)) {
            const start = sample.us[type + ".start"];
            const end = sample.us[type + ".end"];
            assert.ok(0 <= start && start <= end && end <= sample.us.ready);
          } else {
            assert.ok(sample.us.written > 0 && sample.us.ready === undefined);
          }
          if (data.file) {
            const bytes = read(data.file);
            assert.equal(hash(bytes), data.sha256);
            if (type === "image") {
              assert.deepEqual([bytes.readUInt32BE(16), bytes.readUInt32BE(20)], [3024, 1900]);
            } else {
              assert.equal(JSON.parse(bytes.toString()).blocks.length, data.blocks);
            }
          }
        }
      }
    }
    const [first, second] = item.steps;
    assert.equal(first.image.image.sha256 === second.image.image.sha256, item.case === "dice");
  }
  assert.equal(ids.size, 198);
});

const contexts: Record<string, [string, string]> = {
  bucket: ["class Gate", "// Our gateway"],
  plan: ["function waves", "const app:"],
  join: ["class Downloads", "// From the profile"],
  cart: ["function shares", "// Checkout trace"],
  page: ["function page", "// A production"],
  pool: ["async function pool", "// Test fixture"],
};

function verify(id: string, name: string, edits: string[][], expected?: string) {
  test(`Given ${id}, when running the ${name} version, then the contract ${expected ? "detects " + expected : "passes"}`, () => {
    let source = read("problems/" + id + ".ts.txt").toString();
    if (id === "chunks") source = source.split("// Current smoke test")[0];
    if (contexts[id]) {
      const [start, end] = contexts[id];
      source = source.slice(0, source.indexOf(end));
      if (!expected) source = source.slice(0, source.indexOf(start)) + read("checks/" + id + ".reference.ts.txt");
    }
    for (const [before, after] of edits) {
      assert.equal(source.split(before).length, 2);
      source = source.replace(before, after);
    }
    const result = spawnSync(process.execPath, [
      "--permission", "--experimental-transform-types", "--input-type=module-typescript", "-"
    ], {
      input: source + "\n" + read("checks/" + id + ".ts.txt"),
      encoding: "utf8", env: {}, timeout: 5000,
    });
    assert.ifError(result.error);
    assert.equal(result.status, expected ? 1 : 0, result.stderr);
    if (expected) {
      const failure = result.stderr.split("\n").find(line => /^(?:AssertionError|Error):? /.test(line));
      assert.ok(failure?.includes(expected), result.stderr);
    }
  });
}

for (const item of tasks) if (item.file) verify(item.id, "reference", []);
for (const item of json("controls.json")) verify(item.task, item.name, item.edits, item.expect);
