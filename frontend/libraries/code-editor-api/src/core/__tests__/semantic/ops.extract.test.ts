import { describe, expect, it } from 'vitest';

import { lezerSnapshot } from '../../../testing/__tests__/support/lezerPlain';
import { between, outcomeOf, previewOf } from '../../../testing/__tests__/support/semanticPlan';
import type { Language, Step } from '../../..';

const extract = (node: ReturnType<typeof between>, name = 'extracted'): Step => ({ op: 'extractNode', node, name });

const PY = 'def f(x):\n    if x:\n        a = 1\n        b = 2\n    return b\n';
const JS = 'function f(x) {\n  if (x) {\n    a = 1;\n    b = 2;\n  }\n  return b;\n}\n';
const CPP = 'int f(int x) {\n  if (x) {\n    a = 1;\n    b = 2;\n  }\n  return b;\n}\n';

const EXPECTED: readonly (readonly [Language, string, string, string, string])[] = [
  ['python', PY, 'a = 1', 'b = 2', 'def f(x):\n    if x:\n        def extracted():\n            a = 1\n            b = 2\n        extracted()\n    return b\n'],
  ['javascript', JS, 'a = 1;', 'b = 2;', 'function f(x) {\n  if (x) {\n    function extracted() {\n        a = 1;\n        b = 2;\n    }\n    extracted();\n  }\n  return b;\n}\n'],
  ['cpp', CPP, 'a = 1;', 'b = 2;', 'int f(int x) {\n  if (x) {\n    auto extracted = [&]() {\n        a = 1;\n        b = 2;\n    };\n    extracted();\n  }\n  return b;\n}\n'],
];

describe('extractNode on the installed grammars', () => {
  it.each(EXPECTED)('given %s code, when two statements are extracted, then they become a local function and its call at the same place', async (language, text, first, last, expected) => {
    expect(outcomeOf(await previewOf(lezerSnapshot, language, text, [extract(between(text, first, last))]))).toBe(expected);
  });

  it('given python code, when a range that is no statement is extracted, then it is refused and nothing is applied', async () => {
    const reply = await previewOf(lezerSnapshot, 'python', PY, [extract({ from: PY.indexOf('x:'), to: PY.indexOf('x:') + 2 })]);

    expect(outcomeOf(reply)).toMatchObject({ code: 'not-a-node' });
  });
});
