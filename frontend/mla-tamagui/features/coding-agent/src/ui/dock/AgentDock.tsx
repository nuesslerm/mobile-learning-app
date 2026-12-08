import { useSkin } from '@lib/skin';
import type { ReactNode } from 'react';
import { Pressable, StyleSheet, View, useWindowDimensions } from 'react-native';
import { Gesture, GestureDetector } from 'react-native-gesture-handler';
import Animated, { Easing, runOnJS, useAnimatedStyle, useDerivedValue, useSharedValue, withRepeat, withSpring, withTiming } from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { CodingAgentContainer } from '../../di/CodingAgentContainer';
import { agentDock, useAgentDock } from '../../state/agentDock';
import { useDockStatus } from '../../state/useDockStatus';
import { pillShift } from '../../state/pillShift';
import { usePillVisible } from '../../state/usePillVisible';
import { MemoryAgentNavProvider } from '../../state/agentNav';
import { AgentRoutes } from './AgentRoutes';

const OPEN_MS = 320;
const AnimatedPressable = Animated.createAnimatedComponent(Pressable);
const PILL_HEIGHT = 20;

/**
 * The whole agent UI, one pull from any screen. The app is its child: it scales back and dims while the layer is up, and
 * the layer stays mounted after its first opening so threads, tabs and the browser keep their state.
 */
export function AgentDock({ children }: { children: ReactNode }) {
  const { open, opened } = useAgentDock();
  const { Text } = useSkin();
  const { height } = useWindowDimensions();
  const insets = useSafeAreaInsets();
  const progress = useDerivedValue(() => withTiming(open ? 1 : 0, { duration: OPEN_MS, easing: Easing.out(Easing.cubic) }));
  const drag = useSharedValue(0);
  const status = useDockStatus();
  const pillVisible = usePillVisible() || open;
  const working = status.kind === 'working';
  const pulse = useDerivedValue(() => (working ? withRepeat(withTiming(1, { duration: 900 }), -1, true) : withTiming(0, { duration: 200 })));
  const pillStyle = useAnimatedStyle(() => ({ transform: [{ translateX: pillShift.value }] }));
  const glowStyle = useAnimatedStyle(() => ({ opacity: 0.15 + 0.5 * pulse.value }));
  const label = status.kind === 'working' ? (status.count > 1 ? `${status.count} running` : status.title) : status.kind === 'needs-you' ? 'Needs you' : 'Agent';

  const appStyle = useAnimatedStyle(() => ({
    transform: [{ scale: 1 - 0.06 * progress.value }],
    borderRadius: 28 * progress.value,
  }));
  const scrimStyle = useAnimatedStyle(() => ({ opacity: 0.5 * progress.value }));
  const layerStyle = useAnimatedStyle(() => ({
    transform: [{ translateY: (1 - progress.value) * height + drag.value }],
  }));

  const pull = Gesture.Pan()
    .onEnd((event) => {
      if (event.translationY > 16) runOnJS(agentDock.open)();
    });
  const push = Gesture.Pan()
    .onUpdate((event) => {
      drag.value = Math.max(0, event.translationY);
    })
    .onEnd((event) => {
      if (event.translationY > 100 || event.velocityY > 800) runOnJS(agentDock.close)();
      drag.value = withSpring(0, { damping: 28, stiffness: 260 });
    });

  return (
    <View style={styles.root}>
      <Animated.View style={[styles.app, appStyle]} pointerEvents={open ? 'none' : 'auto'}>
        {children}
      </Animated.View>
      <Animated.View
        style={[StyleSheet.absoluteFill, styles.scrim, scrimStyle]}
        pointerEvents={open ? 'auto' : 'none'}
      >
        <Pressable style={StyleSheet.absoluteFill} onPress={agentDock.close} accessibilityLabel="Close the agent" />
      </Animated.View>
      {opened ? (
        <Animated.View
          testID="AgentLayer"
          style={[styles.layer, layerStyle]}
          pointerEvents={open ? 'auto' : 'none'}
          accessibilityElementsHidden={!open}
          importantForAccessibility={open ? 'auto' : 'no-hide-descendants'}
        >
          <CodingAgentContainer>
            <MemoryAgentNavProvider focused={open}>
              <AgentRoutes />
            </MemoryAgentNavProvider>
          </CodingAgentContainer>
          <GestureDetector gesture={push}>
            <View style={[styles.handleArea, { height: insets.top + 24 }]} testID="AgentLayerHandle" />
          </GestureDetector>
        </Animated.View>
      ) : null}
      {status.kind === 'working' ? (
        <Animated.View testID="AgentGlow" pointerEvents="none" style={[styles.glow, glowStyle]} />
      ) : null}
      {pillVisible ? <GestureDetector gesture={pull}>
        <AnimatedPressable
          testID="AgentPill"
          accessibilityRole="button"
          accessibilityLabel={open ? 'Close the agent' : 'Open the agent'}
          onPress={agentDock.toggle}
          style={[styles.pill, { top: Math.max(insets.top - 14, 2) }, pillStyle]}
        >
          <View style={[styles.dot, status.kind === 'needs-you' && styles.dotAlert]} />
          <Text variant="small" tone="onAccent" numberOfLines={1}>{label}</Text>
        </AnimatedPressable>
      </GestureDetector> : null}
    </View>
  );
}

const styles = StyleSheet.create({
  root: { flex: 1, backgroundColor: '#000' },
  app: { flex: 1, overflow: 'hidden' },
  scrim: { backgroundColor: '#000' },
  layer: {
    position: 'absolute',
    top: 0,
    left: 0,
    right: 0,
    bottom: 0,
    overflow: 'hidden',
    borderTopLeftRadius: 22,
    borderTopRightRadius: 22,
    backgroundColor: '#0f1115',
  },
  handleArea: { position: 'absolute', top: 0, left: 0, right: 0 },
  pill: {
    position: 'absolute',
    alignSelf: 'center',
    height: PILL_HEIGHT,
    minWidth: 72,
    maxWidth: 220,
    paddingHorizontal: 12,
    borderRadius: PILL_HEIGHT / 2,
    backgroundColor: '#000',
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 6,
  },
  glow: {
    ...StyleSheet.absoluteFill,
    borderWidth: 3,
    borderColor: '#7c8cff',
    borderRadius: 40,
    shadowColor: '#7c8cff',
    shadowOpacity: 1,
    shadowRadius: 18,
    shadowOffset: { width: 0, height: 0 },
  },
  dotAlert: { backgroundColor: '#ff6b5e' },
  dot: { width: 7, height: 7, borderRadius: 3.5, backgroundColor: '#7c8cff' },
});
