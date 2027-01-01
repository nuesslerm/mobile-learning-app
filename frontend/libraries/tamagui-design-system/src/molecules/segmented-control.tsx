import { Logger } from '@lib/logging';
import { useState, type ComponentProps } from 'react';
import type { GestureResponderEvent, LayoutChangeEvent, ViewStyle } from 'react-native';
import Animated, { useAnimatedStyle, withTiming } from 'react-native-reanimated';

import { useReducedMotion } from '../core/lib/reducedMotion/useReducedMotion';
import { useTheme, useThemeName, XStack } from '../core/primitives';

import { Text } from '../atoms/text';

type StackStyle = ComponentProps<typeof XStack>['style'];

export type SegmentedControlOption = {
  value: string;
  label: string;
};

export type SegmentedControlProps = {
  options: SegmentedControlOption[];
  value: string;
  onChange: (value: string) => void;
  /** Suppress the automatic change log. */
  pressLog?: 'off';
  /** 'filled' (default) paints the chosen segment; 'thumb' slides one thumb under the chosen label and gives the control tab roles. */
  variant?: 'filled' | 'thumb';
  tone?: 'accent' | 'neutral';
  density?: 'default' | 'compact';
  /** 'compact' is the iOS look at 28 pt: a grey track and a raised white thumb (a lighter grey in dark), never an accent fill; it overrides variant, tone and density. */
  size?: 'regular' | 'compact';
  trackStyle?: ViewStyle;
  thumbStyle?: ViewStyle;
  testID?: string;
};

const TRACK_PADDING = 4;
const SEGMENT_GAP = 4;
const THUMB_MS = 180;

/** Where the thumb sits for the chosen segment: its width and how far it is moved, in a track of `trackWidth` with `count` segments. */
export function thumbGeometry(index: number, count: number, trackWidth: number, padding = TRACK_PADDING): { width: number; offset: number } {
  if (count <= 0 || trackWidth <= 0) return { width: 0, offset: 0 };
  const width = Math.max(0, (trackWidth - 2 * padding - SEGMENT_GAP * (count - 1)) / count);
  return { width, offset: Math.max(0, index) * (width + SEGMENT_GAP) };
}

type Segment = { x: number; width: number };

const COMPACT_HEIGHT = 28;
const COMPACT_PADDING = 2;

function raisedThumb(dark: boolean): ViewStyle {
  return dark
    ? { backgroundColor: '#636366', borderRadius: 7 }
    : { backgroundColor: '#FFFFFF', borderRadius: 7, shadowColor: '#000', shadowOpacity: 0.12, shadowRadius: 4, shadowOffset: { width: 0, height: 2 }, elevation: 2 };
}

function Thumb({ index, count, trackWidth, padding, tone, thumbStyle, measured }: { index: number; count: number; trackWidth: number; padding: number; thumbStyle?: ViewStyle; tone: 'accent' | 'neutral'; measured?: Segment }) {
  const theme = useTheme();
  const reduced = useReducedMotion();
  const { width, offset } = measured ? { width: measured.width, offset: measured.x - padding } : thumbGeometry(index, count, trackWidth, padding);
  const style = useAnimatedStyle(() => ({
    transform: [{ translateX: reduced ? offset : withTiming(offset, { duration: THUMB_MS }) }],
  }), [offset, reduced]);
  return (
    <Animated.View
      testID="SegmentedThumb"
      pointerEvents="none"
      style={[{ position: 'absolute', top: padding, bottom: padding, left: padding, width, borderRadius: 10, backgroundColor: (tone === 'neutral' ? theme.color7?.val : theme.color9?.val) ?? '#444' }, thumbStyle, style]}
    />
  );
}

/**
 * Single-select segmented control -- one XStack rail, one pressable segment
 * per option. The selected segment uses the theme accent so it reads as
 * "the chosen one" against the neutral rail; the unselected segments stay
 * transparent until pressed.
 */
export function SegmentedControl({ options, value, onChange, pressLog, variant = 'filled', tone = 'accent', density = 'default', size = 'regular', trackStyle, thumbStyle, testID }: SegmentedControlProps) {
  const small = size === 'compact';
  const dark = useThemeName().startsWith('dark');
  const thumb = small || variant === 'thumb';
  const neutral = small || tone === 'neutral';
  const compact = small || density === 'compact';
  const padding = small ? COMPACT_PADDING : compact ? 2 : TRACK_PADDING;
  const track: ViewStyle | undefined = small ? { height: COMPACT_HEIGHT, borderRadius: 9, backgroundColor: dark ? 'rgba(118,118,128,0.24)' : 'rgba(118,118,128,0.12)', ...trackStyle } : trackStyle;
  const raised: ViewStyle | undefined = small ? { ...raisedThumb(dark), ...thumbStyle } : thumbStyle;
  const [trackWidth, setTrackWidth] = useState(0);
  const [segments, setSegments] = useState<Record<string, Segment>>({});
  const selectedIndex = options.findIndex((option) => option.value === value);
  return (
    <XStack
      testID={testID}
      style={track as StackStyle}
      bg={neutral ? "color4" : "color3"}
      rounded={compact ? "10" : "4"}
      p={compact ? padding : "1"}
      gap="1"
      {...(thumb ? { role: 'tablist' as const, onLayout: (event: LayoutChangeEvent) => setTrackWidth(event.nativeEvent.layout.width) } : {})}
    >
      {thumb ? <Thumb index={selectedIndex} count={options.length} trackWidth={trackWidth} padding={padding} tone={tone} thumbStyle={raised} measured={small ? segments[value] : undefined} /> : null}
      {options.map((option) => {
        const selected = option.value === value;
        const handlePress = (_event: GestureResponderEvent) => {
          if (option.value === value) return;
          if (pressLog !== 'off') {
            Logger.info('ds.segmentedControl.change', {
              testID,
              value: option.value,
            });
          }
          onChange(option.value);
        };
        // Sized by its label: basis 0 in a track that hugs its content gives every label zero width on native.
        const sizing = small
          ? { flexGrow: 1, onLayout: (event: LayoutChangeEvent) => { const { x, width } = event.nativeEvent.layout; setSegments((all) => ({ ...all, [option.value]: { x, width } })); } }
          : { flex: 1 };
        return (
          <XStack
            key={option.value}
            testID={testID ? `${testID}-${option.value}` : undefined}
            {...sizing}
            items="center"
            justify="center"
            px={compact ? "2" : "3"}
            py={small ? 0 : compact ? "1" : "2"}
            rounded="3"
            bg={selected && !thumb ? neutral ? "color7" : "color9" : "transparent"}
            opacity={selected ? undefined : 'press:0.7'}
            cursor="pointer"
            {...(thumb ? { role: 'tab' as const, 'aria-selected': selected } : {})}
            onPress={handlePress}
          >
            <Text variant={compact ? "small" : undefined} fontWeight={small && selected ? '600' : undefined} color={selected && !neutral ? 'color1' : 'color'}>{option.label}</Text>
          </XStack>
        );
      })}
    </XStack>
  );
}
