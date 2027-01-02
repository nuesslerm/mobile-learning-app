import { usePathname } from 'expo-router';
import type { ComponentType, ReactNode } from 'react';
import { InNativeStack } from '@lib/navigation';
import { Pressable, StyleSheet, View, useWindowDimensions } from 'react-native';
import { Gesture, GestureDetector } from 'react-native-gesture-handler';
import Animated, { Easing, runOnJS, useAnimatedStyle, useDerivedValue, useSharedValue, withRepeat, withSpring, withTiming } from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { useAgentDock } from '../../state/agentDock';
import { MemoryAgentNavProvider } from '../../state/agentNav';
import { useDockStatus } from '../../state/useDockStatus';
import { useDockToggle } from '../../state/useDockToggle';
import { AgentRoutes } from './AgentRoutes';
import { EdgeMascot } from './EdgeMascot';

const OPEN_MS = 320;
const PULL_ZONE_WIDTH = 180;

/**
 * The whole agent UI, one pull from any screen. The app is its child: it scales back and dims while the layer is up, and
 * the layer stays mounted after its first opening so threads, tabs and the browser keep their state.
 */
const InPlace = ({ children }: { children: ReactNode }) => children;

/** `Overlay` lifts the mascot above everything, native modals included (a full-window overlay on iOS); it defaults to in place. */
export function AgentDock({
  children,
  Container,
  Overlay = InPlace,
}: {
  children: ReactNode;
  Container: ComponentType<{ children: ReactNode }>;
  Overlay?: ComponentType<{ children: ReactNode }>;
}) {
  const reader = usePathname() === '/reader';
  const { open, opened, destination } = useAgentDock();
  const { height } = useWindowDimensions();
  const insets = useSafeAreaInsets();
  const progress = useDerivedValue(() => withTiming(open ? 1 : 0, { duration: OPEN_MS, easing: Easing.out(Easing.cubic) }));
  const drag = useSharedValue(0);
  const status = useDockStatus();
  const toggle = useDockToggle(open);
  const working = status.kind === 'working';
  const pulse = useDerivedValue(() => (working ? withRepeat(withTiming(1, { duration: 900 }), -1, true) : withTiming(0, { duration: 200 })));
  const glowStyle = useAnimatedStyle(() => ({ opacity: 0.15 + 0.5 * pulse.value }));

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
      if (event.translationY > 16) runOnJS(useAgentDock.open)();
    });
  const push = Gesture.Pan()
    .onUpdate((event) => {
      drag.value = Math.max(0, event.translationY);
    })
    .onEnd((event) => {
      if (event.translationY > 100 || event.velocityY > 800) runOnJS(useAgentDock.close)();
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
        <Pressable style={StyleSheet.absoluteFill} onPress={useAgentDock.close} accessibilityLabel="Close the agent" />
      </Animated.View>
      {opened ? (
        <Animated.View
          testID="AgentLayer"
          style={[styles.layer, layerStyle]}
          pointerEvents={open ? 'auto' : 'none'}
          accessibilityElementsHidden={!open}
          importantForAccessibility={open ? 'auto' : 'no-hide-descendants'}
        >
          <Container>
            <MemoryAgentNavProvider key={destination?.key} thread={destination?.thread} focused={open}>
              <InNativeStack.Provider value={false}>
                <AgentRoutes />
              </InNativeStack.Provider>
            </MemoryAgentNavProvider>
          </Container>
          <GestureDetector gesture={push}>
            <View style={[styles.handleArea, { height: insets.top + 24 }]} testID="AgentLayerHandle" />
          </GestureDetector>
        </Animated.View>
      ) : null}
      {status.kind === 'working' ? (
        <Animated.View testID="AgentGlow" pointerEvents="none" style={[styles.glow, glowStyle]} />
      ) : null}
      {!open && !reader ? (
        <GestureDetector gesture={pull}>
          <View testID="AgentPullZone" style={[styles.pullZone, { height: Math.max(insets.top, 12) }]} />
        </GestureDetector>
      ) : null}
      {(!reader || open) && <Overlay>
        <EdgeMascot status={status} open={open} onToggle={toggle} />
      </Overlay>}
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
  pullZone: { position: 'absolute', top: 0, left: '50%', width: PULL_ZONE_WIDTH, marginLeft: -PULL_ZONE_WIDTH / 2 },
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
});

export const openAgent = (thread?: string) => thread ? useAgentDock.openThread(thread) : useAgentDock.open();
