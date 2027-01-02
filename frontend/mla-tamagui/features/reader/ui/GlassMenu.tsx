import { useLifetime } from '@lib/effects';
import { useReducedMotion } from '@lib/skin/ui';
import { GlassView, isGlassEffectAPIAvailable, isLiquidGlassAvailable } from 'expo-glass-effect';
import { useState, type ReactNode } from 'react';
import { Animated, Easing, Platform, Pressable, StyleSheet, View, useWindowDimensions } from 'react-native';

export function Glass({
  children,
  menu = false,
  sheet = false,
}: {
  children: ReactNode;
  menu?: boolean;
  sheet?: boolean;
}) {
  const native = Platform.OS === 'ios' && isGlassEffectAPIAvailable() && isLiquidGlassAvailable();
  return (
    <View style={[styles.glass, menu && styles.menu, sheet && styles.sheet, !native && styles.fallback]}>
      {native && (
        <GlassView
          colorScheme="dark"
          tintColor={sheet ? '#101520bb' : menu ? '#11192570' : '#11192538'}
          pointerEvents="none"
          glassEffectStyle="regular"
          style={StyleSheet.absoluteFill}
        />
      )}
      {children}
    </View>
  );
}

type MenuProps = {
  children: ReactNode;
  height: number;
  right: number;
  bottom: number;
  close: () => void;
};

export function GlassMenu({ children, height, bottom, right, close }: MenuProps) {
  const reduced = useReducedMotion() || Platform.OS === 'web';
  const dims = useWindowDimensions();
  const [progress] = useState(() => new Animated.Value(reduced ? 1 : 0));
  const size = Math.min(height, (dims.height || 390) - 24);
  const gap = Math.max(12, Math.min(bottom - size / 2, (dims.height || 390) - size - 12));
  useLifetime(() => {
    if (reduced) return;
    const animation = Animated.timing(progress, {
      toValue: 1,
      duration: 230,
      easing: Easing.out(Easing.cubic),
      useNativeDriver: true,
    });
    animation.start();
    return () => animation.stop();
  });
  function dismiss() {
    if (reduced) return close();
    Animated.timing(progress, {
      toValue: 0,
      duration: 155,
      easing: Easing.in(Easing.quad),
      useNativeDriver: true,
    }).start(({ finished }) => {
      if (finished) close();
    });
  }
  function from(start: number, end = 0) {
    return progress.interpolate({
      inputRange: [0, 1],
      outputRange: [start, end],
    });
  }
  return (
    <View accessibilityViewIsModal style={StyleSheet.absoluteFill}>
      <Pressable
        testID="ReaderCloseHistory"
        accessibilityRole="button"
        accessibilityLabel="Dismiss menu"
        style={StyleSheet.absoluteFill}
        onPress={dismiss}
      />
      <Animated.View
        style={[
          styles.popover,
          {
            right,
            bottom: gap,
            height: size,
            opacity: from(0.35, 1),
            transform: [
              { translateX: from(117) },
              { translateY: from(gap + size / 2 - bottom) },
              { scaleX: from(46 / 280, 1) },
              { scaleY: from(46 / size, 1) },
            ],
          },
        ]}
      >
        <Glass menu>{children}</Glass>
      </Animated.View>
    </View>
  );
}

const styles = StyleSheet.create({
  popover: {
    position: 'absolute',
    width: 280,
    shadowColor: '#000',
    shadowOpacity: 0.24,
    shadowRadius: 9,
    shadowOffset: { width: 0, height: 3 },
  },
  glass: {
    flexShrink: 1,
    overflow: 'hidden',
    borderRadius: 24,
    borderColor: '#f3f6ff44',
    borderWidth: 0.65,
    padding: 0.35,
  },
  sheet: { flex: 1, borderRadius: 0, borderWidth: 0, padding: 0 },
  fallback: { backgroundColor: '#171e29ee' },
  menu: { flex: 1, padding: 0, borderRadius: 25, borderColor: '#f3f6ff80' },
});
