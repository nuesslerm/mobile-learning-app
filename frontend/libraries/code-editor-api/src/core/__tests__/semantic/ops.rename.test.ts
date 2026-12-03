import { describe, expect, it } from 'vitest';

import { lezerSnapshot } from '../../../testing/__tests__/support/lezerPlain';
import { outcomeOf, previewOf } from '../../../testing/__tests__/support/semanticPlan';
import type { Language, Step } from '../../..';

const rename = (at: number, to: string, expect?: string): Step => ({ op: 'renameSymbol', at, to, ...(expect === undefined ? {} : { expect }) });

const CASES: readonly (readonly [Language, string])[] = [
  ['python', 'def f(right):\n    left = 0\n    s = "right"  # right\n    while left < right:\n        left += 1\n    return right\n'],
  ['javascript', 'function f(right) {\n  let left = 0;\n  const s = "right"; // right\n  while (left < right) {\n    left += 1;\n  }\n  return right;\n}\n'],
  ['cpp', 'int f(int right) {\n  int left = 0;\n  const char* s = "right"; // right\n  while (left < right) {\n    left += 1;\n  }\n  return right;\n}\n'],
];

describe('renameSymbol on the installed grammars', () => {
  it.each(CASES)('given %s code with a name used five times and spelled again in a string and a comment, when it is renamed, then the uses change and the string and the comment stay', async (language, text) => {
    const outcome = outcomeOf(await previewOf(lezerSnapshot, language, text, [rename(text.indexOf('right'), 'high')]));

    expect(typeof outcome === 'string' && outcome).toBe(text.replace(/\bright\b/g, (found, at: number) => (text.slice(Math.max(0, at - 1), at) === '"' || text.slice(Math.max(0, at - 3), at) === '// ' || text.slice(Math.max(0, at - 2), at) === '# ' ? found : 'high')));
  });

  it.each(CASES)('given %s code, when the position is on a space between two tokens, then it is refused as not on a name and nothing is rewritten', async (language, text) => {
    const at = text.indexOf('=') + 1;

    expect(outcomeOf(await previewOf(lezerSnapshot, language, text, [rename(at, 'high')]))).toMatchObject({ code: 'not-a-node', reason: 'not-an-identifier' });
  });

  it('given python code, when the expected name is not the one at the position, then it is a text mismatch', async () => {
    const [, text] = CASES[0]!;

    expect(outcomeOf(await previewOf(lezerSnapshot, 'python', text, [rename(text.indexOf('left'), 'high', 'right')]))).toMatchObject({ code: 'text-mismatch' });
  });

  it('given a call that renames a name to itself, when it is planned, then the text is unchanged', async () => {
    const [, text] = CASES[0]!;

    expect(outcomeOf(await previewOf(lezerSnapshot, 'python', text, [rename(text.indexOf('left'), 'left')]))).toBe(text);
  });
});
