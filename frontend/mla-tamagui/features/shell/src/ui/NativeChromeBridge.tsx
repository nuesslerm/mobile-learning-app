import { useNativeHeaderPath, useNativeHeaderStore } from '@lib/navigation';
import { useThemeMode } from '@lib/skin/ui';
import { DarkTheme, DefaultTheme, type Theme } from 'expo-router';
import { Appearance, Platform, useColorScheme } from 'react-native';

import { navigationThemeFor, observeChromeScheme } from './nativeChromeTheme';

export function useResolvedScheme(): 'light' | 'dark' {
  const themeMode = useThemeMode();
  const systemScheme = useColorScheme();
  if (themeMode === 'system') return systemScheme === 'dark' ? 'dark' : 'light';
  return themeMode;
}

/** The value for the navigator's ThemeProvider. */
export function useNavigationTheme(): Theme {
  const active = useNativeHeaderPath();
  const scheme = useResolvedScheme();
  return navigationThemeFor(active, scheme, {
    light: DefaultTheme,
    dark: DarkTheme,
  });
}

export function observeNativeChrome(theme: {
  getSnapshot(): ReturnType<typeof useThemeMode>;
  subscribe(listener: () => void): () => void;
}): () => void {
  if (Platform.OS !== 'ios') return () => undefined;
  return observeChromeScheme(
    () => useNativeHeaderStore.getState().enabled,
    useNativeHeaderStore.subscribe,
    theme.getSnapshot,
    theme.subscribe,
    (scheme) => Appearance.setColorScheme(scheme),
  );
}
