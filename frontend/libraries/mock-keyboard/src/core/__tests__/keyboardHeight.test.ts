import { describe, expect, it } from 'vitest';

import { MOCK_KEYBOARD_HEIGHT } from '../keyboardHeight.js';

describe('the mock keyboard height', () => {
  it('given the viewer reserves room for the keyboard, when the height is read, then it is the 270px the viewer styles assume', () => {
    expect(MOCK_KEYBOARD_HEIGHT).toBe(270);
  });
});
