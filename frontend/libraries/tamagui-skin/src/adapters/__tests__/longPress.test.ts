import { describe, expect, it, vi } from 'vitest';

import { longPress } from '../longPress';

describe('long press props', () => {
  it('given no opener, when asked, then there are no props', () => {
    expect(longPress(undefined, 'Open')).toEqual({});
  });

  it('given an opener without a label on a phone, when asked, then it is a plain long press', () => {
    const open = vi.fn();

    expect(longPress(open, undefined, 'ios')).toEqual({ onLongPress: open });
  });

  it('given a label on a phone, when the screen reader fires the long-press action, then the opener runs; other actions do nothing', () => {
    const open = vi.fn();
    const props = longPress(open, 'Open menu', 'ios') as { accessibilityActions: unknown[]; onAccessibilityAction: (e: { nativeEvent: { actionName: string } }) => void };

    props.onAccessibilityAction({ nativeEvent: { actionName: 'activate' } });
    props.onAccessibilityAction({ nativeEvent: { actionName: 'longpress' } });

    expect(props.accessibilityActions).toEqual([{ name: 'longpress', label: 'Open menu' }]);
    expect(open).toHaveBeenCalledTimes(1);
  });

  it('given the web, when the context menu is asked for, then the default is prevented and the opener runs', () => {
    const open = vi.fn();
    const preventDefault = vi.fn();

    (longPress(open, undefined, 'web') as { onContextMenu: (e: { preventDefault: () => void }) => void }).onContextMenu({ preventDefault });

    expect([preventDefault.mock.calls.length, open.mock.calls.length]).toEqual([1, 1]);
  });
});
