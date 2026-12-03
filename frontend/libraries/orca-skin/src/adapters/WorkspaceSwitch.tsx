import { Pressable, StyleSheet } from 'react-native';
import Animated, { Easing, useAnimatedStyle, withTiming } from 'react-native-reanimated';
import { useChatPalette } from './chatPalette';
import { useOrcaScheme } from './appearance';
import { useReducedMotionEnabled } from './useReducedMotion';

const timing = { duration: 260, easing: Easing.bezier(0.2, 0.8, 0.2, 1) };

export function WorkspaceSwitch({
  label,
  checked,
  disabled,
  onPress,
}: {
  label: string;
  checked: boolean;
  disabled: boolean;
  onPress: () => void;
}) {
  const colors = useChatPalette();
  const scheme = useOrcaScheme();
  const reduced = useReducedMotionEnabled();
  const trackColor = checked
    ? colors.accentBlue
    : scheme === 'light' ? 'rgba(120,120,128,0.16)' : 'rgba(120,120,128,0.36)';
  const shift = checked ? 20 : 0;
  const track = useAnimatedStyle(() => ({
    backgroundColor: reduced ? trackColor : withTiming(trackColor, timing),
  }), [trackColor, reduced]);
  const thumb = useAnimatedStyle(() => ({
    transform: [{ translateX: reduced ? shift : withTiming(shift, timing) }],
  }), [shift, reduced]);
  return (
    <Pressable
      accessibilityRole="switch"
      accessibilityLabel={label}
      accessibilityState={{ checked, disabled }}
      aria-checked={checked}
      disabled={disabled}
      onPress={onPress}
      hitSlop={{ top: 7, bottom: 7 }}
    >
      <Animated.View style={[styles.track, track]}>
        <Animated.View style={[styles.thumb, thumb]} />
      </Animated.View>
    </Pressable>
  );
}
const styles = StyleSheet.create({
  track: { width: 51, height: 31, borderRadius: 16, padding: 2 },
  thumb: {
    height: 27,
    width: 27,
    borderRadius: 14,
    backgroundColor: '#fff',
    shadowColor: '#000',
    shadowOpacity: 0.3,
    shadowOffset: { width: 0, height: 2 },
    shadowRadius: 3,
    elevation: 2,
  },
});
