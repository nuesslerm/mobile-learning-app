import type { ScreenHeaderProps } from '@lib/skin';

import { ScreenHeader } from './chrome';

/** What the app shell needs of the skin outside any screen: a header as navigator options, the chosen mode, the stores a debugger shows. */
export function useScreenHeaderOptions(props: ScreenHeaderProps): Record<string, unknown> {
  return { header: () => <ScreenHeader {...props} /> };
}

// Orca follows the device: its own appearance choice lives inside the coding agent.
export function useThemeMode(): 'light' | 'dark' | 'system' {
  return 'system';
}

export const debugStores: Record<string, unknown> = {};
