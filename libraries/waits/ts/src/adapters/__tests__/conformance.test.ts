import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

import { parseDuration, retry, waitUntil } from '../../index';

type Case = {
  name: string;
  op: 'until' | 'retry' | 'duration';
  text?: string;
  what: string;
  withinMs?: number;
  attempts?: number;
  firstMs?: number;
  longestMs?: number;
  script: number[];
  expect: { ok: boolean; calls?: number; last?: number; message?: string; ms?: number };
};

const cases: Case[] = JSON.parse(readFileSync(fileURLToPath(new URL('../../../../cases.json', import.meta.url)), 'utf8'));

describe('waits conformance (libraries/waits/cases.json)', () => {
  for (const c of cases) {
    it(`Given the shared case "${c.name}", when run, then the outcome is the one the spec names`, async () => {
      if (c.op === 'duration') {
        const ms = parseDuration(c.text ?? '');
        expect(ms !== undefined).toBe(c.expect.ok);
        if (c.expect.ms !== undefined) expect(ms).toBe(c.expect.ms);
        return;
      }
      let calls = 0;
      const next = () => c.script[Math.min(calls++, c.script.length - 1)];
      const outcome =
        c.op === 'until'
          ? await waitUntil(c.what, { deadlineMs: c.withinMs ?? 0 }, () => (next() === 0 ? true : undefined)).then(
              () => ({ ok: true, message: '' }),
              (error: Error) => ({ ok: false, message: error.message }),
            )
          : await retry(c.what, { firstMs: c.firstMs ?? 1, longestMs: c.longestMs ?? 1, attempts: c.attempts ?? 1 }, async () => {
              const code = next();
              if (code !== 0) throw new Error(String(code));
            }).then(
              () => ({ ok: true, message: '' }),
              (error: Error) => ({ ok: false, message: error.message }),
            );
      expect(outcome.ok).toBe(c.expect.ok);
      if (c.expect.calls !== undefined) expect(calls).toBe(c.expect.calls);
      if (c.expect.message !== undefined) expect(outcome.message).toBe(c.expect.message);
    });
  }
});
