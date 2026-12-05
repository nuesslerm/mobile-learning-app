import { createContext, useContext, useSyncExternalStore } from 'react';
import { Appearance, Platform, useColorScheme, type ColorSchemeName } from 'react-native';

/** The theme a device asks for; "system" follows the device's own setting. */
export type AppearancePreference = 'system' | 'light' | 'dark';

export interface AppearancePreferenceValue {
  preference: AppearancePreference;
  /** Picks a theme; whoever owns the preference persists it. */
  select: (preference: AppearancePreference) => void;
}

const AppearancePreferenceContext = createContext<AppearancePreferenceValue>({
  preference: 'system',
  select: () => undefined,
});

export const AppearancePreferenceContextProvider = AppearancePreferenceContext.Provider;

/** The device's theme choice, or the default when nobody owns one. */
export function useAppearancePreference(): AppearancePreferenceValue {
  return useContext(AppearancePreferenceContext);
}

// Static web exports render light; keep initial hydrateRoot (including lazy route chunks) on 'light' until
// useSyncExternalStore attaches post-hydration listeners, so React commits real DOM style updates.
let clientSubscribed = false;
const webListeners = new Set<() => void>();
let appearanceSub: ReturnType<typeof Appearance.addChangeListener> | null = null;

function notifyWebListeners() {
  for (const fn of webListeners) fn();
}

function subscribeWebColorScheme(listener: () => void) {
  webListeners.add(listener);
  if (!appearanceSub) appearanceSub = Appearance.addChangeListener(notifyWebListeners);
  if (!clientSubscribed) {
    clientSubscribed = true;
    queueMicrotask(notifyWebListeners);
  }
  return () => {
    webListeners.delete(listener);
  };
}

function getClientWebScheme(): ColorSchemeName {
  return clientSubscribed ? (Appearance.getColorScheme() ?? 'light') : 'light';
}

const exportedScheme = () => 'light' as const;

function useWebColorScheme() {
  return useSyncExternalStore(subscribeWebColorScheme, getClientWebScheme, exportedScheme);
}

/** `useColorScheme()` that hydrates cleanly from static web exports before adopting the browser preference. */
export const useHydratedColorScheme = Platform.OS === 'web' ? useWebColorScheme : useColorScheme;
