import { describe, expect, it } from 'vitest';

import { CM6_BUNDLE_JS } from '../cm6Bundle';

// A feature that grows the page raises this in the same commit with a decision; a trim lowers it.
// Allow 433 more characters for the opt-in input timing probe, and 132 for finishing the parse before a typed key,
// and 2,151 for the renameSymbol and extractNode steps (decision 2 Dec: the voice edits run through the editor API, which now has both),
// and 241 for placing the caret of a tap itself (issue 119: CodeMirror ignores the mouse events after a touch, and typing that began before the
// browser moved the caret landed at the start of the code).
const BUDGET_CHARS = 666_480;

describe('the editor bundle size', () => {
  it('given the committed CodeMirror bundle, when its length is read, then it is within the budget', () => {
    expect(CM6_BUNDLE_JS.length).toBeLessThanOrEqual(BUDGET_CHARS);
  });
});
