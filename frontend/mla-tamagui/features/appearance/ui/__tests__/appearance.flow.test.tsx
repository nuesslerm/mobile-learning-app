import type { ComponentType } from 'react';
import {
  act,
  createFlowApp,
  flowSkin,
  screen,
  waitFor,
} from '@lib/flow-test-harness';
import { DESIGN_LABELS, registerSkinSwitchHandler, resetSkinSelection } from '@lib/skin';
import { afterEach, describe, expect, it, vi } from 'vitest';

const app = createFlowApp({
  routes: import.meta.glob<{ default: ComponentType }>('../../../../app/**/*.tsx'),
  routesRoot: '../../../../app/',
  includeRootLayout: true,
});

describe('AppearanceSettingsScreen', () => {
  afterEach(() => {
    registerSkinSwitchHandler(null);
    act(() => resetSkinSelection(flowSkin));
  });

  it('Given a multi-skin dev/lab build, When a user picks the other skin on Appearance, Then it shows the new skin on the same page', async () => {
    const onSwitch = vi.fn();
    registerSkinSwitchHandler(onSwitch);

    const session = await app.render('/settings/appearance');
    await waitFor(() => {
      expect(screen.getByTestId('AppearanceSettingsScreen')).toBeTruthy();
    });

    expect(screen.getByTestId('AppearanceSettingsScreen-DesignName').textContent).toBe(
      DESIGN_LABELS[flowSkin]
    );
    expect(screen.getByTestId('AppearanceSettingsScreen-SkinControl')).toBeTruthy();

    const targetSkin = flowSkin === 'orca' ? 'tamagui' : 'orca';
    await session.tap(`AppearanceSettingsScreen-SkinControl-${targetSkin}`);

    expect(onSwitch).toHaveBeenCalledWith(targetSkin);
    expect(screen.getByTestId('AppearanceSettingsScreen-DesignName').textContent).toBe(DESIGN_LABELS[targetSkin]);
  });
});
