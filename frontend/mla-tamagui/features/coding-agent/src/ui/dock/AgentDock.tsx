import { useEffect, type ReactNode } from 'react';
import { BackHandler, Platform, Pressable, StyleSheet, Text, View, useWindowDimensions } from 'react-native';
import { Gesture, GestureDetector } from 'react-native-gesture-handler';
import Animated, { Easing, runOnJS, useAnimatedStyle, useSharedValue, withSpring, withTiming } from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { CodingAgentContainer } from '../../di/CodingAgentContainer';
import { agentDock, useAgentDock } from '../../state/agentDock';
import { MemoryAgentNavProvider } from '../../state/agentNav';
import { AgentRoutes } from './AgentRoutes';

const OPEN_MS = 320;
const PILL_HEIGHT = 20;

/**
 * The whole agent UI, one pull from any screen. The app is its child: it scales back and dims while the layer is up, and
 * the layer stays mounted after its first opening so threads, tabs and the browser keep their state.
 */
export function AgentDock({ children }: { children: ReactNode }) {
  const { open, opened } = useAgentDock();
  const { height } = useWindowDimensions();
  const insets = useSafeAreaInsets();
  const progress = useSharedValue(0);
  const drag = useSharedValue(0);

  useEffect(() => {
    progress.value = withTiming(open ? 1 : 0, { duration: OPEN_MS, easing: Easing.out(Easing.cubic) });
  }, [open, progress]);

  useEffect(() => {
    if (!open || Platform.OS !== 'android') return;
    const subscription = BackHandler.addEventListener('hardwareBackPress', () => {
      agentDock.close();
      return true;
    });
    return () => subscription.remove();
  }, [open]);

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
            <View style={[styles.handleArea, { height: insets.top + 24 }]} testID="AgentLayerHandle">
              <View style={styles.handle} />
            </View>
          </GestureDetector>
        </Animated.View>
      ) : null}
      <GestureDetector gesture={pull}>
        <Pressable
          testID="AgentPill"
          accessibilityRole="button"
          accessibilityLabel={open ? 'Close the agent' : 'Open the agent'}
          onPress={agentDock.toggle}
          style={[styles.pill, { top: Math.max(insets.top - 6, 2) }]}
        >
          <View style={styles.dot} />
          <Text style={styles.pillText}>Agent</Text>
        </Pressable>
      </GestureDetector>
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
  handleArea: { position: 'absolute', top: 0, left: 0, right: 0, alignItems: 'center', justifyContent: 'flex-end', paddingBottom: 6 },
  handle: { width: 40, height: 4, borderRadius: 2, backgroundColor: 'rgba(128,128,128,0.6)' },
  pill: {
    position: 'absolute',
    alignSelf: 'center',
    height: PILL_HEIGHT,
    minWidth: 72,
    paddingHorizontal: 12,
    borderRadius: PILL_HEIGHT / 2,
    backgroundColor: '#000',
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 6,
  },
  dot: { width: 7, height: 7, borderRadius: 3.5, backgroundColor: '#7c8cff' },
  pillText: { color: '#fff', fontSize: 12, fontWeight: '600' },
});
