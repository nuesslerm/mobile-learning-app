import { Platform } from 'react-native';

import { computeDockBottomPadding, computeDockScrollPaddingBottom } from '../core/dockInset';

export function dockBottomPadding(bottomInset: number): number {
  return computeDockBottomPadding(bottomInset, Platform.OS);
}

export function dockScrollPaddingBottom(bottomInset: number): number {
  return computeDockScrollPaddingBottom(bottomInset, Platform.OS);
}
