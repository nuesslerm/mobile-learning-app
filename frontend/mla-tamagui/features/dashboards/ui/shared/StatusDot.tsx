import { useSkinTheme } from '@lib/skin';
import { View } from 'react-native';

export type DotStatus = 'failure' | 'cancelled' | 'success' | 'other';

export function dotStatusOf(conclusion: string | null): DotStatus {
  return conclusion === 'failure' || conclusion === 'cancelled' || conclusion === 'success' ? conclusion : 'other';
}

/** A run's or a step's outcome as a small dot, read aloud as the word. */
export function StatusDot({ status, size = 8, testID }: { status: DotStatus; size?: number; testID?: string }) {
  const { colors } = useSkinTheme();
  const color = { failure: colors.statusRed, cancelled: colors.statusAmber, success: colors.statusGreen, other: colors.inkFaint }[status];
  return <View testID={testID} accessible accessibilityLabel={status} style={{ width: size, height: size, borderRadius: size / 2, backgroundColor: color }} />;
}
