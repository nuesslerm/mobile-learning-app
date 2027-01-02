import assert from 'node:assert/strict';
import { test } from 'node:test';
import { runWorker } from './worker.mts';

async function work(jobs) {
  const left = Object.keys(jobs);
  const seen = { tried: [], slept: [], dead: [] };
  const result = await runWorker({
    queue: { next: async () => left.shift() },
    run: async (job) => { seen.tried.push(job); const error = jobs[job].shift(); if (error) throw error; },
    dead: { add: async (job, why) => { seen.dead.push([job, why]); } },
    sleep: async (ms) => { seen.slept.push(ms); },
  });
  return { ...seen, result };
}

test('a job that fails twice is done at the third try', async () => {
  assert.deepEqual(await work({ a: [new Error('1'), new Error('2')] }), { tried: ['a', 'a', 'a'], slept: [100, 200], dead: [], result: { done: 1, dead: 0 } });
});
test('a job that fails three times is dead and the next one runs', async () => {
  assert.deepEqual(await work({ a: [new Error('1'), new Error('2'), new Error('3')], b: [] }), { tried: ['a', 'a', 'a', 'b'], slept: [100, 200], dead: [['a', '3']], result: { done: 1, dead: 1 } });
});
test('a permanent error is not tried again', async () => {
  assert.deepEqual(await work({ a: [Object.assign(new Error('gone'), { permanent: true })] }), { tried: ['a'], slept: [], dead: [['a', 'gone']], result: { done: 0, dead: 1 } });
});
