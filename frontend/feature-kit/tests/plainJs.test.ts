import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '..', '..', '..');
const { allowed } = JSON.parse(readFileSync(path.join(here, '..', 'plain-js-allowlist.json'), 'utf8')) as {
  allowed: { path: string; tool: string }[];
};

const tracked = (): string[] =>
  execFileSync('git', ['ls-files', 'frontend'], { cwd: root, encoding: 'utf8' })
    .split('\n')
    .filter((file) => /\.(js|jsx|cjs|mjs)$/.test(file));

const covers = (pattern: string, file: string): boolean =>
  pattern.startsWith('*') ? file.endsWith(pattern.slice(1)) : pattern.endsWith('/') ? file.startsWith(pattern) : file === pattern;

describe('plain JavaScript under frontend/', () => {
  it('Given a tracked .js/.cjs/.mjs file, when it is not on the allowlist, then it is a new plain-JS file to convert to TypeScript', () => {
    const stray = tracked().filter((file) => !allowed.some((entry) => covers(entry.path, file)));
    assert.deepEqual(stray, [], 'convert these to .ts/.mts/.cts, or add an allowlist entry naming the tool that forces JavaScript');
  });

  it('Given an allowlist entry, when no tracked file matches it any more, then the entry is stale and must go', () => {
    const files = tracked();
    const stale = allowed.filter((entry) => !files.some((file) => covers(entry.path, file))).map((entry) => entry.path);
    assert.deepEqual(stale, []);
  });

  it('Given an allowlist entry, when it is read, then it names the tool that forces JavaScript', () => {
    assert.deepEqual(allowed.filter((entry) => entry.tool.trim().length < 12), []);
  });
});
