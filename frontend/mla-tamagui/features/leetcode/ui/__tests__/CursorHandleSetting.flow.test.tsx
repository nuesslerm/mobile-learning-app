import { screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { app } from '../../../../tests/flow/app';
import { forgetLoggedLines, loggedLines } from '../../../../tests/flow/loggedLines';
import { useCursorHandleSettingStore } from '../../state/editor/cursorHandleSettingStore';
import { DEFAULT_CURSOR_HANDLE } from '../../domain/editor-settings/defaults';

/** react-native-web puts the testID on the switch's box: the control is the input inside it. */
const theSwitch = (testID: string) => screen.getByTestId(testID).querySelector('input')!;

// reset before the screen mounts: a store write while a screen is still mounted is an update outside act
beforeEach(() => {
  process.env.EXPO_PUBLIC_LEETCODE_CURSOR_PAD = '1';
});
afterEach(() => {
  delete process.env.EXPO_PUBLIC_LEETCODE_CURSOR_PAD;
});

beforeEach(() => useCursorHandleSettingStore.setState({ cursorHandle: DEFAULT_CURSOR_HANDLE }));

describe('the cursor handle setting on the problem list', () => {
  it('given the list, when the person flips the switch, then the tap is logged and the setting is on', async () => {
    await forgetLoggedLines();
    await app.render('/leetcode/settings');
    expect(screen.getByTestId('LeetcodeListCursorHandleRow')).toBeTruthy();
    expect(useCursorHandleSettingStore.getState().cursorHandle).toBe(false);

    await userEvent.click(theSwitch('LeetcodeListCursorHandle'));
    await waitFor(() => expect(useCursorHandleSettingStore.getState().cursorHandle).toBe(true));

    expect(useCursorHandleSettingStore.getState().cursorHandle).toBe(true);
    const taps = await loggedLines('leetcode.list.cursor_handle_tap');
    expect(taps[0]?.context).toMatchObject({ cursorHandle: true });
  });

  it('given the handle on, when the person flips the switch, then the setting is off again', async () => {
    useCursorHandleSettingStore.setState({ cursorHandle: true });
    await app.render('/leetcode/settings');

    await userEvent.click(theSwitch('LeetcodeListCursorHandle'));

    await waitFor(() => expect(useCursorHandleSettingStore.getState().cursorHandle).toBe(false));
  });

  it('given the list, when it is shown, then the switch is off until the person turns the handle on', async () => {
    await app.render('/leetcode/settings');

    expect((theSwitch('LeetcodeListCursorHandle') as HTMLInputElement).checked).toBe(false);
  });
});
