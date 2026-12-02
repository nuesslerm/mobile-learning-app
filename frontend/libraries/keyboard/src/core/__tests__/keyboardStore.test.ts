import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@lib/logging', () => ({ Logger: { info: vi.fn(), warn: vi.fn(), error: vi.fn(), debug: vi.fn() } }));

import { useKeyboardStore } from '../keyboardStore';

describe('keyboard store', () => {
  beforeEach(() => {
    useKeyboardStore.getState().setKeyboardHidden();
  });

  it('given a hidden keyboard, when it is shown at a height with a transition, then the store holds that height, duration and easing', () => {
    useKeyboardStore.getState().setKeyboardShown(336, { duration: 120, easing: 'keyboard' });

    expect(useKeyboardStore.getState()).toMatchObject({ visible: true, height: 336, duration: 120, easing: 'keyboard' });
  });

  it('given a shown keyboard, when it is hidden without a transition, then height is zero and the default duration returns', () => {
    useKeyboardStore.getState().setKeyboardShown(336, { duration: 120, easing: 'keyboard' });

    useKeyboardStore.getState().setKeyboardHidden();

    expect(useKeyboardStore.getState()).toMatchObject({ visible: false, height: 0, duration: 250, easing: null });
  });
});
