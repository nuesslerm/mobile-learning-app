import { useOpenSheetStore } from '@lib/navigation';
import { useSkinTheme } from '@lib/skin';
import { PlacedText } from '@lib/skin/ui';
import type { ComponentRef } from 'react';
import { Pressable, StyleSheet, View } from 'react-native';

import { ScanGlyph } from './ScanGlyph';

function trackOverlay(overlay: ComponentRef<typeof Pressable> | null) {
  const { open, close } = useOpenSheetStore.getState();
  if (overlay) open();
  else close();
}

/**
 * Shown from the press of Run or Submit until the answer lands: a scrim that swallows touches (a deliberate, transient exception to
 * the rule that nothing claims touches above the editor), and a translucent card with the scan glyph. While it is up the keyboard rail is gone.
 */
export function PendingOverlay() {
  const { colors } = useSkinTheme();
  return (
    <Pressable
      ref={trackOverlay}
      accessible
      role="progressbar"
      aria-busy
      aria-label="Running your code"
      testID="ConsolePending"
      style={[StyleSheet.absoluteFill, { zIndex: 3000, alignItems: 'center', justifyContent: 'center' }]}
    >
      <View pointerEvents="none" style={{ position: 'absolute', top: 0, bottom: 0, left: 0, right: 0, backgroundColor: colors.bgBase, opacity: 0.55 }} />
      <View style={[{ width: 160, height: 140, alignItems: 'center', justifyContent: 'center', gap: 13, borderRadius: 10, borderWidth: 1, borderColor: colors.borderSubtle, backgroundColor: colors.bgGroup }, { opacity: 0.92 }]}>
        <ScanGlyph />
        <PlacedText testID="ConsolePendingText" style={{ fontSize: 16, color: colors.statusAmber, fontWeight: '600' }}>
          Pending...
        </PlacedText>
      </View>
    </Pressable>
  );
}
