import type { ScreenHeaderProps } from '@lib/skin';
import { useAppearancePreference } from '@lib/skin';

import { ScreenHeader } from './chrome';

/** What the app shell needs of the skin outside any screen: a header as navigator options, the chosen mode, the stores a debugger shows. */
export function useScreenHeaderOptions(props: ScreenHeaderProps): Record<string, unknown> {
  return { header: () => <ScreenHeader {...props} /> };
}

/** The pick the coding agent keeps (dark until it is changed), so the shell's native chrome follows it. */
export function useThemeMode(): 'light' | 'dark' | 'system' {
  return useAppearancePreference().preference;
}

export const debugStores: Record<string, unknown> = {};
