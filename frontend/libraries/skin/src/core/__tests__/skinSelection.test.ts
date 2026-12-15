import { afterEach, describe, expect, it, vi } from 'vitest';

import {
  availableSkinsForBuild,
  defaultSkinForEnv,
  DESIGN_LABELS,
  getBootSkin,
  registerSkinSwitchHandler,
  resetSkinSelection,
  switchAppSkin,
} from '../skinSelection';

describe('skinSelection', () => {
  afterEach(() => {
    registerSkinSwitchHandler(null);
    resetSkinSelection('tamagui');
  });

  it('Given raw env values, When defaultSkinForEnv runs, Then it selects orca only for explicit orca', () => {
    expect(defaultSkinForEnv(undefined)).toBe('tamagui');
    expect(defaultSkinForEnv('tamagui')).toBe('tamagui');
    expect(defaultSkinForEnv('orca')).toBe('orca');
  });

  it('Given build flags, When availableSkinsForBuild runs, Then multi-skin is available only in dev or lab builds', () => {
    expect(availableSkinsForBuild({ dev: true, deviceLab: false, buildSkin: 'tamagui' })).toEqual(['tamagui', 'orca', 'rn', 'shadcn']);
    expect(availableSkinsForBuild({ dev: false, deviceLab: true, buildSkin: 'orca' })).toEqual(['tamagui', 'orca', 'rn', 'shadcn']);
    expect(availableSkinsForBuild({ dev: false, deviceLab: false, buildSkin: 'tamagui' })).toEqual(['tamagui']);
    expect(availableSkinsForBuild({ dev: false, deviceLab: false, buildSkin: 'orca' })).toEqual(['orca']);
  });

  it('Given a switch handler, When switchAppSkin chooses a new skin, Then it updates selection and invokes the handler', async () => {
    const handler = vi.fn();
    registerSkinSwitchHandler(handler);
    expect(DESIGN_LABELS).toEqual({ tamagui: 'App', orca: 'Orca', rn: 'React Native', shadcn: 'shadcn' });
    expect(getBootSkin()).toBe('tamagui');

    await switchAppSkin('orca');

    expect(getBootSkin()).toBe('orca');
    expect(handler).toHaveBeenCalledWith('orca');
  });

  it('Given the same skin is already selected, When switchAppSkin is called, Then it does not write the selection again', async () => {
    const handler = vi.fn();
    registerSkinSwitchHandler(handler);

    await switchAppSkin('tamagui');

    expect(handler).not.toHaveBeenCalled();
  });

  it('Given a failed write, when trying two skin changes in order, then the failed skin is never applied and the next succeeds', async () => {
    const error = new Error('Storage unavailable');
    const handler = vi.fn(async (next) => {
      expect(getBootSkin()).toBe('tamagui');
      if (next === 'orca') throw error;
    });
    registerSkinSwitchHandler(handler);

    const failed = switchAppSkin('orca');
    const success = switchAppSkin('rn');

    await expect(failed).rejects.toBe(error);
    await success;
    expect(getBootSkin()).toBe('rn');
  });
});
