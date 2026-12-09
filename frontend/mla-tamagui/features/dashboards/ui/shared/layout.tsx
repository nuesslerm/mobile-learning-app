import type { ReactNode } from 'react';
import { useWindowDimensions, View } from 'react-native';

/** From this width a screen has room for a table and a side panel; below it, one column. */
export const WIDE_MIN = 768;
const MAX_WIDTH = 1200;

export function useWide(): boolean {
  return useWindowDimensions().width >= WIDE_MIN;
}

/** Keeps a desktop page at a readable width, centred. */
export function PageColumn({ children }: { children: ReactNode }) {
  return <View style={{ width: '100%', maxWidth: MAX_WIDTH, alignSelf: 'center' }}>{children}</View>;
}
