import { screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { beforeEach, describe, expect, it } from 'vitest';

import { app } from '../../../../tests/flow/app';
import { forgetLoggedLines, loggedLines } from '../../../../tests/flow/loggedLines';
import { useBlockViewSettingStore } from '../../state/blockViewSettingStore';
import { DEFAULT_BLOCK_VIEW } from '../../domain/editor-settings/defaults';

/** react-native-web puts the testID on the switch's box: the control is the input inside it. */
const theSwitch = (testID: string) => screen.getByTestId(testID).querySelector('input')!;

// reset before the screen mounts: a store write while a screen is still mounted is an update outside act
beforeEach(() => useBlockViewSettingStore.setState({ blockView: DEFAULT_BLOCK_VIEW }));

describe('the block view setting on the problem list', () => {
  it('given the list, when the person flips the switch, then the tap is logged and the setting is on', async () => {
    await forgetLoggedLines();
    await app.render('/leetcode/settings');
    expect(screen.getByTestId('LeetcodeListBlockViewRow')).toBeTruthy();
    expect(useBlockViewSettingStore.getState().blockView).toBe(false);

    await userEvent.click(theSwitch('LeetcodeListBlockView'));
    await waitFor(() => expect(useBlockViewSettingStore.getState().blockView).toBe(true));

    const taps = await loggedLines('leetcode.list.block_view_tap');
    expect(taps[0]?.context).toMatchObject({ blockView: true });
  });

  it('given the block view on, when the person flips the switch, then the setting is off again', async () => {
    useBlockViewSettingStore.setState({ blockView: true });
    await app.render('/leetcode/settings');

    await userEvent.click(theSwitch('LeetcodeListBlockView'));

    await waitFor(() => expect(useBlockViewSettingStore.getState().blockView).toBe(false));
  });

  it('given the list, when it is shown, then the switch is off and the row is labelled as experimental', async () => {
    await app.render('/leetcode/settings');

    expect((theSwitch('LeetcodeListBlockView') as HTMLInputElement).checked).toBe(false);
    expect(screen.getByTestId('LeetcodeListBlockViewLabel').textContent).toBe('Blocks (experimental)');
  });
});
