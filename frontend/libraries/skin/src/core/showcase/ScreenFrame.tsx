import type { ReactNode } from 'react';
import { StyleSheet, useWindowDimensions, View } from 'react-native';

import { useSkinTheme } from '../SkinThemeContext';

/**
 * A fake phone screen for an example that is a whole screen: it takes a phone's height (a share of the window's),
 * clips and outlines its content, and gives it a bounded box so `flex: 1` content fills it like it would a real screen.
 */
export function ScreenFrame({
  children,
  heightRatio = 0.72,
  testID = 'ShowcaseScreenFrame',
}: {
  children: ReactNode;
  /** Share of the window's height the frame takes. */
  heightRatio?: number;
  testID?: string;
}) {
  const { colors } = useSkinTheme();
  const { height } = useWindowDimensions();
  return (
    <View
      testID={testID}
      style={[styles.frame, { height: Math.round(height * heightRatio), borderColor: colors.fillStrong }]}
    >
      {children}
    </View>
  );
}

const styles = StyleSheet.create({
  frame: { borderRadius: 32, borderWidth: StyleSheet.hairlineWidth * 2, overflow: 'hidden' },
});
