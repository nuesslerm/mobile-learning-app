import { handPoint, mascotRig, MascotFigure, useMascotChoice, type MascotMotion, type MascotPose } from '@lib/skin/mascot';
import { useState } from 'react';
import { StyleSheet, useWindowDimensions, View } from 'react-native';
import { Gesture, GestureDetector } from 'react-native-gesture-handler';
import Animated, {
  runOnJS,
  useAnimatedReaction,
  useAnimatedStyle,
  useDerivedValue,
  useReducedMotion,
  useSharedValue,
  withDelay,
  withRepeat,
  withSequence,
  withSpring,
  withTiming,
} from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import type { DockStatus } from '../../domain/dockStatus';
import {
  dockBand,
  dockedX,
  MASCOT_SIZE,
  mascotLabel,
  nearestSide,
  placementFrom,
  placementY,
  swingFor,
  type DockSide,
} from '../../domain/edgeDock';
import { dockPlacement, useDockPlacement } from '../../state/dockPlacement';
import { pillShift } from '../../state/pillShift';
import { useDockPose } from '../../state/useDockPose';

const TILT = 14;
const PAD = MASCOT_SIZE / 2;
const DEG = Math.PI / 180;
const LIMB_SPRING = { damping: 12, stiffness: 180 };
const PENDULUM = { damping: 4, stiffness: 70, mass: 0.6 };
const FLIGHT = { damping: 16, stiffness: 150 };
const BOUNCE = { damping: 6, stiffness: 260 };
const IDLE_WAVE_EVERY_MS = 9000;

function waveOnce() {
  'worklet';
  return withSequence(
    withTiming(1, { duration: 140 }),
    withTiming(-1, { duration: 200 }),
    withTiming(1, { duration: 200 }),
    withTiming(-1, { duration: 200 }),
    withTiming(0, { duration: 160 }),
  );
}

/**
 * The agent's way in: a mascot half out of view at a screen edge. A tap toggles the layer; a hold or a drag lifts it by
 * its hand, it swings under the finger, and on release it flies to the nearer edge and stays at that height.
 */
export function EdgeMascot({ status, open, onToggle }: { status: DockStatus; open: boolean; onToggle: () => void }) {
  const { id: mascot, style: look } = useMascotChoice();
  const placement = useDockPlacement();
  const { width, height } = useWindowDimensions();
  const insets = useSafeAreaInsets();
  const reduceMotion = useReducedMotion();
  const [lifted, setLifted] = useState(false);

  const band = dockBand(height, insets.top, insets.bottom);
  const side = placement.side;
  const restX = dockedX(side, width);
  const restY = placementY(placement, band);
  const mirror = side === 'left' ? -1 : 1;
  const hand = handPoint(mascotRig(mascot), 'dangling');
  const handX = ((side === 'right' ? hand.x : 100 - hand.x) * MASCOT_SIZE) / 100;
  const handY = (hand.y * MASCOT_SIZE) / 100;
  const kind = status.kind;
  const dockPose = useDockPose(status);
  const pose: MascotPose = lifted ? 'dangling' : dockPose;
  const asleep = pose === 'sleepy';

  const x = useSharedValue(restX);
  const y = useSharedValue(restY);
  const landX = useSharedValue(restX);
  const landY = useSharedValue(restY);
  const dragging = useSharedValue(false);
  const swing = useSharedValue(0);
  const squishX = useSharedValue(1);
  const squishY = useSharedValue(1);
  const legs = useSharedValue(0);

  // A new rest point (a placement read from the device, a rotation) flies the mascot there unless the drop already did.
  useAnimatedReaction(
    () => [restX, restY],
    ([toX, toY]) => {
      if (dragging.value || (Math.abs(toX! - landX.value) < 0.5 && Math.abs(toY! - landY.value) < 0.5)) return;
      landX.value = toX!;
      landY.value = toY!;
      x.value = withSpring(toX!, FLIGHT);
      y.value = withSpring(toY!, FLIGHT);
    },
    [restX, restY],
  );

  const wave = useDerivedValue<number>(
    () => (reduceMotion || asleep ? 0 : withSequence(waveOnce(), withRepeat(withDelay(IDLE_WAVE_EVERY_MS, waveOnce()), -1))),
    [reduceMotion, kind, asleep],
  );
  const blink = useDerivedValue<number>(
    () => (reduceMotion ? 1 : withRepeat(withSequence(withDelay(3200, withTiming(0.1, { duration: 70 })), withTiming(1, { duration: 110 })), -1)),
    [reduceMotion],
  );
  const bob = useDerivedValue<number>(
    () => (!reduceMotion && kind === 'working' ? withRepeat(withTiming(1, { duration: 650 }), -1, true) : withTiming(0)),
    [reduceMotion, kind],
  );
  const tilt = useDerivedValue(() => withSpring(dragging.value ? 0 : TILT * -mirror, LIMB_SPRING), [mirror]);
  const motion: MascotMotion = { wave, blink, legs };

  // Hang from the hand (the swing), then lean on the wall, squish and face the room about the figure's centre.
  const figure = useDerivedValue(() => {
    const c = MASCOT_SIZE / 2;
    return [
      { translateY: -2.5 * bob.value },
      { translateX: handX },
      { translateY: handY },
      { rotate: swing.value * DEG },
      { translateX: c - handX },
      { translateY: c - handY },
      { rotate: tilt.value * DEG },
      { scaleX: mirror * squishX.value },
      { scaleY: squishY.value },
      { translateX: -c },
      { translateY: -c },
    ];
  }, [handX, handY, mirror]);

  const settle = (nextSide: DockSide, nextY: number) => {
    setLifted(false);
    dockPlacement.save(placementFrom(nextSide, nextY, band));
  };

  const lift = () => {
    'worklet';
    dragging.value = true;
    runOnJS(setLifted)(true);
  };
  const drop = (fingerX: number, fingerY: number, velocityX: number, velocityY: number) => {
    'worklet';
    dragging.value = false;
    const to = nearestSide(fingerX, width);
    const toX = dockedX(to, width);
    const toY = Math.min(band.bottom, Math.max(band.top, fingerY - handY));
    landX.value = toX;
    landY.value = toY;
    swing.value = withSpring(0, PENDULUM);
    legs.value = withSpring(0, PENDULUM);
    x.value = withSpring(toX, { ...FLIGHT, velocity: velocityX }, (done) => {
      if (!done) return;
      squishX.value = withSequence(withTiming(0.8, { duration: 90 }), withSpring(1, BOUNCE));
      squishY.value = withSequence(withTiming(1.18, { duration: 90 }), withSpring(1, BOUNCE));
    });
    y.value = withSpring(toY, { ...FLIGHT, velocity: velocityY });
    runOnJS(settle)(to, toY);
  };

  const pan = Gesture.Pan()
    .minDistance(6)
    .onStart(() => {
      if (!dragging.value) lift();
    })
    .onUpdate((event) => {
      x.value = event.absoluteX - handX;
      y.value = event.absoluteY - handY;
      const target = swingFor(event.velocityX);
      swing.value = withSpring(target, PENDULUM);
      legs.value = withSpring(-target * 0.6, PENDULUM);
    })
    .onEnd((event) => drop(event.absoluteX, event.absoluteY, event.velocityX, event.velocityY));
  const hold = Gesture.LongPress()
    .minDuration(320)
    .onStart(() => lift())
    .onEnd((event, success) => {
      if (success && dragging.value) drop(event.absoluteX, event.absoluteY, 0, 0);
    });
  const tap = Gesture.Tap().onEnd(() => runOnJS(onToggle)());
  const gesture = Gesture.Exclusive(Gesture.Simultaneous(pan, hold), tap);

  const boxStyle = useAnimatedStyle(() => ({ transform: [{ translateX: x.value + pillShift.value }, { translateY: y.value }] }));

  return (
    <GestureDetector gesture={gesture}>
      <Animated.View
        testID="AgentMascot"
        accessible
        accessibilityRole="button"
        accessibilityLabel={mascotLabel(status, open)}
        accessibilityValue={{ text: `${side} edge` }}
        onAccessibilityTap={onToggle}
        style={[styles.box, boxStyle]}
      >
        <View pointerEvents="none" style={styles.canvas} testID={`AgentMascot-edge-${side}`}>
          <View testID={`AgentMascot-pose-${pose}`}>
          <MascotFigure
            mascot={mascot}
            look={look}
            pose={pose}
            status={kind}
            size={MASCOT_SIZE}
            pad={PAD}
            transform={figure}
            motion={motion}
            testID={`AgentMascot-${mascot}`}
          />
          </View>
        </View>
      </Animated.View>
    </GestureDetector>
  );
}

const styles = StyleSheet.create({
  box: { position: 'absolute', left: 0, top: 0, width: MASCOT_SIZE, height: MASCOT_SIZE },
  canvas: { position: 'absolute', left: -PAD, top: -PAD },
});
