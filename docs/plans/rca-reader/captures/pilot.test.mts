import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";

import controls from "./checks/controls.json" with { type: "json" };
import pilot from "./pilot.json" with { type: "json" };

const { cases, browsers, window } = pilot;
const read = (file: string) => readFileSync(new URL(file, import.meta.url));

test("Given a pilot manifest, when planning the two browsers, then each has six live two-view tasks", () => {
  assert.deepEqual(browsers, ["chrome", "firefox"]);
  assert.equal(cases.length, 6);
  assert.equal(new Set(cases.map((item) => item.category)).size, 6);
  assert.deepEqual([window.width, window.height, window.scale], [1512, 950, 2]);
  assert.deepEqual(window.pngPixels, [window.width * window.scale, window.height * window.scale]);
  for (const item of cases) {
    assert.equal(new URL(item.url).protocol, "https:");
    assert.equal(item.source, "live");
    assert.deepEqual(item.steps.map((step) => step.id), [item.id + "/1", item.id + "/2"]);
    for (const step of item.steps) {
      assert.ok(step.view && step.routing && step.facts.length && step.answerCheck);
    }
    assert.ok(item.expected.length && item.checks.length);
    if (item.authoredSource) {
      assert.equal(createHash("sha256").update(read(item.authoredSource)).digest("hex"), item.sha256);
    }
  }
});

test("Given a grid, when infection advances one simultaneous round, then the expected time is reproducible", () => {
  const oranges = cases.find((item) => item.id === "oranges");
  assert.ok(oranges);
  for (const input of oranges.checks) {
    assert.ok(typeof input === "object" && "grid" in input);
    const { grid, minutes } = input;
    const field = structuredClone(grid);
    let elapsed = 0;
    while (field.some((row) => row.includes(1))) {
      const changes: [number, number][] = [];
      field.forEach((row, i) => row.forEach((value, j) => {
        if (value === 1 && [field[i - 1]?.[j], field[i + 1]?.[j], row[j - 1], row[j + 1]].includes(2)) {
          changes.push([i, j]);
        }
      }));
      if (!changes.length) {
        elapsed = -1;
        break;
      }
      for (const [i, j] of changes) field[i][j] = 2;
      elapsed++;
    }
    assert.equal(elapsed, minutes);
  }
});

test("Given tiny directed graphs, when enumerating simple paths and discounted edges, then the expected fares match", () => {
  const flight = cases.find((item) => item.id === "flight");
  assert.ok(flight);
  for (const input of flight.checks) {
    assert.ok(typeof input === "object" && "flights" in input);
    const { n, flights, price } = input;
    function cheapest(city: number, seen: Set<number>, cost: number, saving: number): number {
      if (city === n) return cost - saving;
      const options = flights.filter(([from, to]) => from === city && !seen.has(to));
      return Math.min(...options.map(([, to, fare]) =>
        cheapest(to, new Set([...seen, to]), cost + fare, Math.max(saving, Math.ceil(fare / 2)))
      ));
    }
    assert.equal(cheapest(1, new Set([1]), 0, 0), price);
  }
});

if (process.env.B1_WINDOWS) {
  for (const browser of browsers) {
    for (const item of cases) {
      test(`Given ${item.id} in ${browser}, when capturing both views, then each PNG has the native dimensions and a different hash`, () => {
        const hashes = item.steps.map((step) => {
          const image = readFileSync(`${process.env.B1_WINDOWS}/${browser}/${step.id}.png`);
          assert.equal(image.subarray(0, 8).toString("hex"), "89504e470d0a1a0a");
          assert.equal(image.toString("ascii", 12, 16), "IHDR");
          assert.deepEqual([image.readUInt32BE(16), image.readUInt32BE(20)], window.pngPixels);
          return createHash("sha256").update(image).digest("hex");
        });
        assert.notEqual(hashes[0], hashes[1]);
      });
    }
  }
}

for (const { id, task, base, changes, expectedFailure } of controls) {
  const outcome = expectedFailure ? "fail at " + expectedFailure : "pass";
  test(`Given ${task}, when running ${id}, then the answer checks ${outcome}`, () => {
    let source = read(`problems/${task}.ts.txt`).toString();
    const parent = controls.find((candidate) => candidate.id === base);
    if (base) assert.equal(parent?.task, task);
    for (const [before, after] of [...(parent?.changes ?? []), ...changes]) {
      assert.equal(source.split(before).length, 2, "Each edit must match exactly once");
      source = source.replace(before, after);
    }
    const result = spawnSync(process.execPath, [
      "--permission", "--experimental-transform-types", "--input-type=module-typescript", "-"
    ], {
      input: source + "\n" + read(`checks/${task}.ts.txt`).toString(),
      encoding: "utf8",
      env: {},
      timeout: 5000,
    });
    assert.ifError(result.error);
    assert.equal(result.status, expectedFailure ? 1 : 0, result.stderr);
    if (expectedFailure) {
      const error = result.stderr.split("\n").find((line) => /^(?:AssertionError \[ERR_ASSERTION\]|Error): /.test(line));
      assert.equal(error?.split(": ")[1], expectedFailure, result.stderr);
    }
  });
}
