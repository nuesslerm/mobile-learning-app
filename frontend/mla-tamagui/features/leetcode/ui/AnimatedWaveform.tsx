/**
 * AnimatedWaveform — row of 14 vertical bars that animate while the user is
 * recording voice commands. Sits inside the VoiceRecordingToolbar or any other
 * surface that needs visible "I'm listening" feedback.
 *
 * Passive mode: a single phase value drives a sinusoidal wave across the bars
 * (deterministic per-bar offset). Active mode: heights are fixed to the
 * supplied amplitudes. Both run on the UI thread via reanimated.
 */

import { useSkinTheme } from '@lib/skin';
import Animated, { Easing, useAnimatedStyle, useTimestamp, type SharedValue } from 'react-native-reanimated';

const BAR_COUNT = 14;
const BAR_WIDTH = 3;
const BAR_GAP = 3;
const MIN_HEIGHT = 6;
const MAX_HEIGHT = 28;

const PHASE_DURATION = 1200;
const ease = Easing.inOut(Easing.quad);

type AnimatedWaveformProps = {
  isRecording: boolean;
  /** Optional 0–1 amplitudes; when supplied, bars are set to those values. */
  amplitudes?: number[];
  testID?: string;
};

function seededPhase(index: number): number {
  'worklet';
  return ((index * 37) % 360) * (Math.PI / 180);
}

export function AnimatedWaveform({
  isRecording,
  amplitudes,
  testID = 'AnimatedWaveform',
}: AnimatedWaveformProps) {
  const animate = isRecording && (!amplitudes || amplitudes.length === 0);
  const timestamp = useTimestamp(animate);
  const barColor = useSkinTheme().colors.accentBlue;

  return (
    <Animated.View
      testID={testID}
      aria-label="Voice waveform"
      style={{
        height: MAX_HEIGHT,
        gap: BAR_GAP,
        flexDirection: 'row',
        alignItems: 'center',
        justifyContent: 'center',
      }}
    >
      {Array.from({ length: BAR_COUNT }, (_, idx) => {
        const barTestID = `${testID}-Bar-${idx}`;
        return (
          <Bar
            key={idx}
            timestamp={timestamp}
            animate={animate}
            index={idx}
            amplitudes={amplitudes}
            color={barColor}
            testID={barTestID}
          />
        );
      })}
    </Animated.View>
  );
}

function Bar({
  timestamp,
  animate,
  index,
  amplitudes,
  color,
  testID,
}: {
  timestamp: SharedValue<number>;
  animate: boolean;
  index: number;
  amplitudes?: number[];
  color: string;
  testID: string;
}) {
  const animatedStyle = useAnimatedStyle(() => {
    const phase = animate ? ease((timestamp.value % PHASE_DURATION) / PHASE_DURATION) * 2 * Math.PI : 0;
    const amp = amplitudes
      ? clamp01(amplitudes[index] ?? amplitudes[amplitudes.length - 1] ?? 0)
      : undefined;
    const scale =
      amp !== undefined
        ? amp
        : 0.35 + 0.35 * Math.sin(phase + seededPhase(index));
    // Colour and radius live in the SAME animated style object rather than a
    // second static one: `[static, animated]` style arrays on an Animated
    // component are banned repo-wide.
    return {
      height: MIN_HEIGHT + scale * (MAX_HEIGHT - MIN_HEIGHT),
      width: BAR_WIDTH,
      borderRadius: BAR_WIDTH / 2,
      backgroundColor: color,
    };
  });
  return <Animated.View testID={testID} style={animatedStyle} />;
}

function clamp01(value: number): number {
  'worklet';
  return Math.min(1, Math.max(0, value));
}
