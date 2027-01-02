import type { ReactNode } from 'react';
import { View } from 'react-native';

export const LABEL_W = 320;

/** A label and its stretch of the time axis: side by side on a desktop, one over the other on a phone. */
export function Track({ label, height, compact, children }: { label: ReactNode; height: number; compact: boolean; children?: ReactNode }) {
  return (
    <View style={{ flexDirection: compact ? 'column' : 'row', alignItems: compact ? 'stretch' : 'center' }}>
      <View style={compact ? undefined : { width: LABEL_W }}>{label}</View>
      <View style={compact ? { height } : { flex: 1, height }}>{children}</View>
    </View>
  );
}
