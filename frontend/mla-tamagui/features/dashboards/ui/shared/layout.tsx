import type { ReactNode } from 'react';
import { View } from 'react-native';

const MAX_WIDTH = 1200;

/** Keeps a desktop page at a readable width, centred. */
export function PageColumn({ children }: { children: ReactNode }) {
  return <View style={{ width: '100%', maxWidth: MAX_WIDTH, alignSelf: 'center' }}>{children}</View>;
}

/** A column of a table row: a fixed width, its figure at the end when it is a number. */
export function Cell({ width, children, end }: { width: number; children: ReactNode; end?: boolean }) {
  return <View style={{ width, alignItems: end ? 'flex-end' : 'flex-start' }}>{children}</View>;
}

/** Two columns side by side on a wide screen, one under the other otherwise. */
export function Columns({ wide, children }: { wide: boolean; children: [ReactNode, ReactNode] }) {
  return (
    <View style={{ flexDirection: wide ? 'row' : 'column', alignItems: wide ? 'flex-start' : 'stretch', gap: 12 }}>
      <View style={wide ? { flex: 1, minWidth: 0 } : undefined}>{children[0]}</View>
      <View style={wide ? { flex: 1, minWidth: 0 } : undefined}>{children[1]}</View>
    </View>
  );
}
