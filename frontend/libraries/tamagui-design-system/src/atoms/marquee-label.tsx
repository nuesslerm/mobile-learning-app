import { useState } from 'react';
import { StyleSheet, Text, View, type TextStyle } from 'react-native';
import Animated from 'react-native-reanimated';

import { useReducedMotion } from '../../core/lib/reducedMotion/useReducedMotion';

const gap = 24;

export function MarqueeLabel({ label, textStyle, pauseMs = 1800 }: { label: string; textStyle?: TextStyle; pauseMs?: number }) {
  const reducedMotion = useReducedMotion();
  const [available, setAvailable] = useState(0);
  const [measured, setMeasured] = useState({ label: '', width: 0 });
  const width = measured.label === label ? measured.width : 0;
  const scroll = !reducedMotion && available > 0 && width > available;

  // One loop: hold for the pause, then travel one label and its gap; the copy behind it makes the wrap seamless.
  const distance = width + gap;
  const travelMs = Math.round(distance * 25);
  const loopMs = pauseMs + travelMs;
  const held = `${Math.round((pauseMs / loopMs) * 100)}%`;

  return (
    <View style={styles.clip} onLayout={({ nativeEvent }) => setAvailable(nativeEvent.layout.width)}>
      <Text numberOfLines={1} accessibilityElementsHidden importantForAccessibility="no"
        style={[textStyle, styles.measure]} onTextLayout={({ nativeEvent }) => {
          const firstLine = nativeEvent.lines[0];
          if (firstLine) setMeasured({ label, width: Math.ceil(firstLine.width) });
        }}>{label}</Text>
      {scroll ? (
        <Animated.View key={`${width}:${pauseMs}`} accessibilityElementsHidden importantForAccessibility="no-hide-descendants"
          style={[styles.track, {
            width: 2 * distance,
            animationName: { '0%': { transform: [{ translateX: 0 }] }, [held]: { transform: [{ translateX: 0 }] }, '100%': { transform: [{ translateX: -distance }] } },
            animationDuration: loopMs,
            animationTimingFunction: 'linear',
            animationIterationCount: 'infinite',
          }]}>
          <Text numberOfLines={1} style={[textStyle, { width: width + 1 }]}>{label}</Text>
          <Text numberOfLines={1} style={[textStyle, { width: width + 1 }]}>{label}</Text>
        </Animated.View>
      ) : <Text numberOfLines={1} style={textStyle}>{label}</Text>}
    </View>
  );
}

const styles = StyleSheet.create({
  clip: { overflow: 'hidden' },
  measure: { position: 'absolute', opacity: 0, width: 1800 },
  track: { flexDirection: 'row', gap: gap - 1 },
});
