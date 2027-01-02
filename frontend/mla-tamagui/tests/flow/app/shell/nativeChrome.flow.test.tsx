import {
  act,
  navigationTheme,
  renderHook,
  setLiquidGlass, flowSkin } from '@lib/flow-test-harness';
import {
  useNativeHeaderStore,
  usePresetThemeStore,
} from '@lib/tamagui-design-system';
import { DarkTheme, DefaultTheme } from 'expo-router';
import { Appearance, Platform } from 'react-native';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import {
  observeNativeChrome,
  useNavigationTheme,
} from '@feature/shell';

import { appWithRoot } from '../../appWithRoot';

const realOS = Platform.OS;
const setPlatform = (os: 'web' | 'ios' | 'android') => {
  (Platform as { OS: string }).OS = os;
};

// react-native-web's Appearance has no setColorScheme, so a recorder stands where the native module is.
type Chrome = { setColorScheme?: (scheme: 'light' | 'dark' | 'auto') => void };
const chrome = Appearance as unknown as Chrome;
let recorded: ('light' | 'dark' | 'auto')[] = [];
let stopObserving: (() => void) | undefined;
const theme = {
  getSnapshot: () => usePresetThemeStore.getState().themeMode,
  subscribe: usePresetThemeStore.subscribe,
};

function settings(values: {
  native?: boolean;
  mode?: 'system' | 'light' | 'dark';
}) {
  act(() => {
    if (values.native !== undefined)
      useNativeHeaderStore.setState({ enabled: values.native });
    if (values.mode !== undefined)
      usePresetThemeStore.setState({ themeMode: values.mode });
  });
}

function nativePath() {
  setPlatform('ios');
  setLiquidGlass(true);
}

beforeEach(() => {
  recorded = [];
  chrome.setColorScheme = (scheme) => {
    recorded.push(scheme);
  };
  settings({ native: false, mode: 'system' });
});

afterEach(() => {
  stopObserving?.();
  stopObserving = undefined;
  setPlatform(realOS as 'web');
});

describe.runIf(flowSkin === 'tamagui')('the OS chrome follows the app only while the native bar is in play', () => {
  it('Given iOS, the setting on and Dark chosen, When the bridge mounts, Then the OS was told dark', () => {
    // Given the native path with the person's choice Dark
    nativePath();
    settings({ native: true, mode: 'dark' });

    // When the bridge mounts
    stopObserving = observeNativeChrome(theme);

    // Then the OS was told dark
    expect(recorded).toEqual(['dark']);
  });

  it('Given the native path and System chosen, When the bridge mounts, Then the OS was handed its own decision back', () => {
    // Given the native path with System chosen
    nativePath();
    settings({ native: true, mode: 'system' });

    // When the bridge mounts
    stopObserving = observeNativeChrome(theme);

    // Then auto was recorded: the OS decides
    expect(recorded).toEqual(['auto']);
  });

  it('Given the bridge mounted on the native path, When the choice flips to Light, Then it records again', () => {
    // Given the bridge on Dark
    nativePath();
    settings({ native: true, mode: 'dark' });
    stopObserving = observeNativeChrome(theme);

    // When Light is chosen
    settings({ mode: 'light' });

    // Then the OS was told light after dark
    expect(recorded).toEqual(['dark', 'light']);
  });

  it('Given the bridge mounted on the native path, When the setting is turned off, Then the OS is given its decision back', () => {
    // Given the bridge on Dark
    nativePath();
    settings({ native: true, mode: 'dark' });
    stopObserving = observeNativeChrome(theme);

    // When the setting is turned off
    settings({ native: false });

    // Then auto was recorded last
    expect(recorded).toEqual(['dark', 'auto']);
  });

  it.each([
    ['the setting is off', () => nativePath()],
    [
      'the platform is android',
      () => {
        setPlatform('android');
        setLiquidGlass(true);
        settings({ native: true });
      },
    ],
    [
      'the platform is web',
      () => {
        setPlatform('web');
        setLiquidGlass(true);
        settings({ native: true });
      },
    ],
  ])(
    'Given %s, When the bridge mounts and the choice changes, Then the OS is never told',
    (_name, spoil) => {
      // Given a path that is not the native one
      spoil();
      settings({ mode: 'dark' });

      // When the bridge mounts and the choice changes
      stopObserving = observeNativeChrome(theme);
      settings({ mode: 'light' });

      // Then nothing was recorded
      expect(recorded).toEqual([]);
    }
  );
});

describe.runIf(flowSkin === 'tamagui')('the navigator theme', () => {
  it.each([
    ['on the native path', () => nativePath(), true],
    ['on the web', () => setPlatform('web'), false],
  ])(
    'Given Dark chosen %s, When the theme is read and Light is chosen, Then it is the dark one and then the light one',
    (_name, platform, native) => {
      // Given Dark
      platform();
      settings({ native, mode: 'dark' });

      // When the theme is read
      const { result } = renderHook(() => useNavigationTheme());

      // Then dark
      expect(result.current).toBe(DarkTheme);

      // When Light is chosen
      settings({ mode: 'light' });

      // Then light
      expect(result.current).toBe(DefaultTheme);
    }
  );

  it('Given the web build with Dark chosen, When the root layout renders, Then a screen without a background of its own stands on the dark theme', async () => {
    // Given Dark chosen on web
    settings({ mode: 'dark' });

    // When the root renders
    await appWithRoot.render('/');

    // Then the navigator got react-navigation's dark theme
    expect(navigationTheme()).toBe(DarkTheme);
  });
});
