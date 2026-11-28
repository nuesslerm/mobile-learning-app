import { describe, expect, it } from 'vitest';

import { valueEcho } from '../editor/valueEcho';

describe("the editor's value and its own echo", () => {
  it('given the editor holds a newer text, when an older text it reported is rendered late, then it is not written back and the newer one is still awaited', () => {
    // Given the editor reported "return " and then "return 3", and holds "return 3"
    const pending = ['return ', 'return 3'];

    // When React renders "return " after the "3" was typed
    const echo = valueEcho('return ', 'return 3', pending);

    // Then nothing is written (the "3" stays), and only "return 3" is still expected back
    expect(echo).toEqual({ write: false, pending: ['return 3'] });
  });

  it('given a value the editor never reported, when it is rendered, then it is written and nothing older is awaited', () => {
    // Given the editor holds what it reported
    // When the screen sets a text of its own (a reset to the starter code)
    const echo = valueEcho('class Solution {}', 'return 3', ['return ', 'return 3']);

    // Then it is written into the editor
    expect(echo).toEqual({ write: true, pending: [] });
  });

  it('given React has caught up with the editor, when the same text is rendered, then nothing is written and nothing is awaited', () => {
    expect(valueEcho('return 37', 'return 37', ['return 3', 'return 37'])).toEqual({ write: false, pending: [] });
  });

  it('given a text typed twice, when its later report is rendered, then the texts before it are no longer awaited', () => {
    // Given the editor reported "a", "ab", "a" (a delete) and holds "ac"
    const echo = valueEcho('a', 'ac', ['a', 'ab', 'a', 'ac']);

    // Then the render stands for the latest "a": only "ac" is still expected
    expect(echo).toEqual({ write: false, pending: ['ac'] });
  });
});
