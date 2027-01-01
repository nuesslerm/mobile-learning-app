// Laid next to every hidden check.mts. A check says what must hold; the process fails when one thing does not.
import { spawnSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';

const broken = [];
process.on('exit', () => {
  if (broken.length === 0) return;
  process.stdout.write(`${broken.join('\n')}\n`);
  process.exitCode = 1;
});

export function must(what, holds) {
  if (!holds) broken.push(what);
}

export const read = (file) => (existsSync(file) ? readFileSync(file, 'utf8') : '');
export const answer = read('answer.txt');

/** The JSON in the answer: the last fenced block, else everything between the first and the last bracket. */
export function answeredJson() {
  const fenced = [...answer.matchAll(/```(?:json)?\s*\n([\s\S]*?)```/g)].at(-1)?.[1];
  const bare = answer.slice(Math.max(answer.search(/[[{]/), 0), Math.max(answer.lastIndexOf('}'), answer.lastIndexOf(']')) + 1);
  try {
    return JSON.parse(fenced ?? bare);
  } catch {
    return undefined;
  }
}

export const node = (...args) => spawnSync(process.execPath, ['--no-warnings', ...args], { encoding: 'utf8', timeout: 20_000 });

/** The test file passes on the code as it is and fails on each broken copy of it in `mutants/`. */
export function catchesMutants(testFile, target) {
  const good = read(target);
  const first = node('--test', '--test-reporter=tap', testFile);
  const failures = first.stdout.split('\n').filter((line) => /^\s*(not ok|error:)/.test(line));
  must(`${testFile} does not pass on the working code: ${first.error?.message ?? failures.join(' ')}`, first.status === 0);
  must(`${testFile} holds no test`, /^# pass [1-9]/m.test(first.stdout));
  for (const mutant of readdirSync('mutants')) {
    writeFileSync(target, read(`mutants/${mutant}`));
    must(`${testFile} passes although the code is broken: ${mutant}`, node('--test', testFile).status !== 0);
  }
  writeFileSync(target, good);
}
