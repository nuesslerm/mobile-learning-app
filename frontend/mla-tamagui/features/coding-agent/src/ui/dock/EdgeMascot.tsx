import { handPoint, mascotRig, MascotFigure, useMascotChoice, type MascotMotion, type MascotPose } from '@lib/skin/mascot';
import { useLifetime } from '@lib/effects';
import { useRef, useState } from 'react';
import { StyleSheet, useWindowDimensions, View } from 'react-native';
import { Gesture, GestureDetector } from 'react-native-gesture-handler';
import Animated, {
  Easing,
  runOnJS,
  useAnimatedReaction,
  useAnimatedStyle,
  useDerivedValue,
  useReducedMotion,
  useSharedValue,
  withRepeat,
  withSequence,
  withSpring,
  withTiming,
} from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import type { DockStatus } from '../../domain/dockStatus';
import {
  dockBand,
  edgePose,
  MASCOT_SIZE,
  mascotLabel,
  nearestEdge,
  placementAt,
  restPoint,
  swingFor,
  type DockPhase,
  type DockPlacement,
} from '../../domain/edgeDock';
import { dockPlacement, useDockPlacement } from '../../state/dockPlacement';
import { useDockPose } from '../../state/useDockPose';

const TILT = 24;
const BOTTOM_LEAN = 9;
const PAD = MASCOT_SIZE / 2;
const DEG = Math.PI / 180;
const PENDULUM = { damping: 11, stiffness: 90, mass: 0.6 };
// The glide to the edge decelerates into place; the arrival is a short squash and a lean against the edge, never a spring.
const GLIDE = { duration: 420, easing: Easing.out(Easing.cubic) };
const SETTLE = { duration: 170, easing: Easing.inOut(Easing.quad) };
const IDLE_WAVE_EVERY_MS = 9900;
const BLINK_EVERY_MS = 3380;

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
 * its hand, it swings under the finger, and on release it glides arms out to the nearest edge (left, right or bottom) and
 * settles there half out of view.
 */
export function EdgeMascot({ status, open, onToggle }: { status: DockStatus; open: boolean; onToggle: () => void }) {
  const { id: mascot, style: look } = useMascotChoice();
  const placement = useDockPlacement();
  const { width, height } = useWindowDimensions();
  const insets = useSafeAreaInsets();
  const reduceMotion = useReducedMotion();
  const [phase, setPhase] = useState<DockPhase>('resting');

  const band = dockBand(height, insets.top, insets.bottom);
  const screen = { width, height };
  const side = placement.side;
  const { x: restX, y: restY } = restPoint(placement, screen, band);
  const mirror = side === 'left' ? -1 : 1;
  // On the bottom edge the body leans onto the forearm that rests on the edge.
  const lean = side === 'bottom' ? BOTTOM_LEAN : TILT * -mirror;
  const hand = handPoint(mascotRig(mascot), 'dangling');
  const handX = ((mirror === 1 ? hand.x : 100 - hand.x) * MASCOT_SIZE) / 100;
  const handY = (hand.y * MASCOT_SIZE) / 100;
  const kind = status.kind;
  const pose: MascotPose = edgePose(useDockPose(status), side, phase);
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
      x.value = withTiming(toX!, GLIDE);
      y.value = withTiming(toY!, GLIDE);
    },
    [restX, restY],
  );

  // Idle gestures start one at a time from a JS interval: an endless withRepeat/withDelay writes its value every frame, which
  // redrew the canvas at 60 fps on every screen (25-35 % CPU idle on the emulator, the editor's 5 s RPC timed out).
  const wave = useSharedValue(0);
  const blink = useSharedValue(1);
  const still = useRef({ blink: reduceMotion, wave: reduceMotion || asleep });
  still.current = { blink: reduceMotion, wave: reduceMotion || asleep };
  useLifetime(() => {
    const blinking = setInterval(() => {
      if (!still.current.blink) blink.value = withSequence(withTiming(0.1, { duration: 70 }), withTiming(1, { duration: 110 }));
    }, BLINK_EVERY_MS);
    const waving = setInterval(() => {
      if (!still.current.wave) wave.value = waveOnce();
    }, IDLE_WAVE_EVERY_MS);
    return () => {
      clearInterval(blinking);
      clearInterval(waving);
    };
  });
  const bob = useDerivedValue<number>(
    () => (!reduceMotion && kind === 'working' ? withRepeat(withTiming(1, { duration: 650 }), -1, true) : withTiming(0)),
    [reduceMotion, kind],
  );
  const tilt = useDerivedValue(() => withTiming(dragging.value ? 0 : lean, SETTLE), [lean]);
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

  // An interrupted glide never calls back, but only a lift or another drop interrupts it, and each sets its own phase.
  const land = (next: DockPlacement) => {
    setPhase('landing');
    dockPlacement.save(next);
  };
  const settled = () => setPhase((now) => (now === 'landing' ? 'resting' : now));

  const lift = () => {
    'worklet';
    dragging.value = true;
    runOnJS(setPhase)('lifted');
  };
  const drop = (fingerX: number, fingerY: number) => {
    'worklet';
    dragging.value = false;
    const next = placementAt(nearestEdge(fingerX, fingerY, screen), fingerX - handX, fingerY - handY, screen, band);
    const to = restPoint(next, screen, band);
    landX.value = to.x;
    landY.value = to.y;
    runOnJS(land)(next);
    swing.value = withTiming(0, GLIDE);
    legs.value = withTiming(0, GLIDE);
    y.value = withTiming(to.y, GLIDE);
    x.value = withTiming(to.x, GLIDE, (done) => {
      if (!done) return;
      squishX.value = withSequence(withTiming(1.1, SETTLE), withTiming(1, SETTLE));
      squishY.value = withSequence(
        withTiming(0.9, SETTLE),
        withTiming(1, SETTLE, (finished) => {
          if (finished) runOnJS(settled)();
        }),
      );
    });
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
    .onEnd((event) => drop(event.absoluteX, event.absoluteY));
  const hold = Gesture.LongPress()
    .minDuration(320)
    .onStart(() => lift())
    .onEnd((event, success) => {
      if (success && dragging.value) drop(event.absoluteX, event.absoluteY);
    });
  const tap = Gesture.Tap().onEnd(() => runOnJS(onToggle)());
  const gesture = Gesture.Exclusive(Gesture.Simultaneous(pan, hold), tap);

  const boxStyle = useAnimatedStyle(() => ({ transform: [{ translateX: x.value }, { translateY: y.value }] }));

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
