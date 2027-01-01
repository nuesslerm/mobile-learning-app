import type { ReactNode } from 'react';
import { StyleSheet, View } from 'react-native';

import { OVERLAY } from './overlayStates';

/** The page a whole-screen member is drawn on, named so that a reader can tell it is up; unmarked where what it opens carries the name. */
export function ScreenSpecimen({ marked = true, padded = false, children }: { marked?: boolean; padded?: boolean; children: ReactNode }) {
  return (
    <View testID={marked ? OVERLAY : undefined} style={[styles.page, padded && styles.padded]}>
      {children}
    </View>
  );
}

const styles = StyleSheet.create({
  page: { flex: 1 },
  padded: { padding: 24, alignItems: 'flex-start' },
});
