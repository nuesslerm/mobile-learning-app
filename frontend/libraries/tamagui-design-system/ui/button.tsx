import { Logger } from '@lib/logging';
import type { LucideIcon } from 'lucide-react-native';
import type { GestureResponderEvent } from 'react-native';

import {
  Button as TamaguiButton,
  type ButtonProps as TamaguiButtonProps,
  useTheme,
} from '../primitives';

import { GlassControlBackground, supportsGlassControl } from './glass-control-background';
import { Icon, type IconProps } from './icon';

export type ButtonVariant =
  | 'default'
  | 'destructive'
  | 'secondary'
  | 'outline'
  | 'ghost'
  | 'link'
  | 'success';

export type ButtonProps = Omit<TamaguiButtonProps, 'variant'> & {
  variant?: ButtonVariant;
  /** Lucide icon rendered before the label. */
  icon?: LucideIcon;
  iconSize?: number;
  iconFilled?: boolean;
  /** The icon's own ink, when it differs from the label's: a theme token or a literal color. */
  iconColor?: IconProps['color'];
  iconSystemSymbol?: IconProps['systemSymbol'];
  /** Uses a native glass capsule where supported. */
  glass?: boolean;
  /** Suppress the automatic press log. Use on rows that would log themselves. */
  pressLog?: 'off';
  testID?: string;
};

/**
 * Press feedback is opacity, not travel.
 *
 * App #1's Button animates `translateY` into a darker underlay -- the Duolingo
 * 3D grammar. That is the thing this second app exists to compare against, so
 * reproducing it would defeat the point. Tamagui's own pressStyle is used
 * instead, which is closer to how a native control behaves.
 *
 * Disabled feedback is opacity too, and it is not optional: `disabled` alone is
 * invisible in Tamagui, so a button without `disabledStyle` renders exactly like
 * an enabled one.
 */
const VARIANT_PROPS: Record<ButtonVariant, Partial<TamaguiButtonProps>> = {
  default: { theme: 'blue', bg: '$color9', color: '$color1' },
  // the app's themes have no red sub-theme: `theme: 'red'` left the fill on the accent, and a destructive button read as the main action
  destructive: { bg: '$red9', color: 'white' },
  secondary: { bg: '$color4', color: '$color' },
  outline: {
    bg: 'transparent',
    borderWidth: 1,
    borderColor: '$borderColor',
    color: '$color',
  },
  ghost: { bg: 'transparent', borderWidth: 0, color: '$color' },
  link: { bg: 'transparent', borderWidth: 0, color: '$blue10' },
  success: { bg: '$success', color: 'white' },
};

export function Button({
  variant = 'default',
  icon,
  iconSize = 18,
  iconFilled,
  iconColor,
  iconSystemSymbol,
  glass = true,
  pressLog,
  onPress,
  testID,
  children,
  accessibilityLabel,
  ...rest
}: ButtonProps) {
  const theme = useTheme();
  const tints: Partial<Record<ButtonVariant, string>> = { default: theme.blue9?.val, destructive: theme.red9?.val, success: theme.success?.val };
  // a link is text in a sentence: it has no surface, glass or other
  const nativeGlass = glass && variant !== 'link' && supportsGlassControl();
  const handlePress = (event: GestureResponderEvent) => {
    if (pressLog !== 'off') Logger.info('ds.button.press', { testID, variant });
    onPress?.(event);
  };

  return (
    <TamaguiButton
      testID={testID}
      onPress={handlePress}
      pressStyle={{ opacity: 0.7 }}
      // A disabled button MUST look disabled. Without this, `disabled` only
      // sets aria-disabled and pointer-events: none -- computed opacity stays
      // 1 and the control is pixel-identical to an enabled one beside it. On a
      // device that is a control the user taps repeatedly while nothing
      // happens and nothing explains why. 0.4 matches app #1's
      // `disabled:opacity-40`, so the two design systems agree.
      disabledStyle={{ opacity: 0.4 }}
      {...VARIANT_PROPS[variant]}
      {...rest}
      // the glass is the button's surface: a fill or an outline of its own under it drew a second shape (an outlined button showed a box around its capsule)
      {...(nativeGlass ? { bg: 'transparent', borderWidth: 0 } : {})}
      // Tamagui hands RN's accessibilityLabel to the DOM as an unknown attribute on web; aria-label works on both
      aria-label={rest['aria-label'] ?? accessibilityLabel}
    >
      {nativeGlass ? <GlassControlBackground interactive={!rest.disabled} tintColor={tints[variant]} /> : null}
      {icon ? <Icon as={icon} size={iconSize} color={iconColor} filled={iconFilled} systemSymbol={iconSystemSymbol} /> : null}
      {children}
    </TamaguiButton>
  );
}
