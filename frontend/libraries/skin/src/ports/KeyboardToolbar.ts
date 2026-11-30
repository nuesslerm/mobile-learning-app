import type { ReactNode } from 'react';
import type { StyleProp, TextStyle, ViewStyle } from 'react-native';

import type { IconName } from './Icon';

/** The strip of keys that rides on top of the keyboard: it scrolls sideways and keeps the keyboard up while a key is pressed. */
export interface KeyboardToolbarRailProps {
  children: ReactNode;
  testID: string;
  /** A slot at the left end that does not scroll with the keys; its testID is the rail's and `Leading`. */
  leading?: ReactNode;
  density?: 'default' | 'compact';
  style?: ViewStyle;
  contentContainerStyle?: StyleProp<ViewStyle>;
}

/** One key of the rail: a label, an icon, or both. */
export interface KeyboardToolbarButtonProps {
  label?: string;
  accessibilityLabel: string;
  onPress: () => void;
  testID: string;
  icon?: IconName;
  disabled?: boolean;
  tone?: 'default' | 'accent' | 'success' | 'danger';
  density?: 'default' | 'compact';
  /** Shares the rail's width with the other stretched keys. */
  stretch?: boolean;
  style?: ViewStyle;
  labelStyle?: TextStyle;
  iconColor?: string;
  iconSize?: number;
  /** The platform's own symbol for the icon, where the skin draws those. */
  systemSymbol?: string;
}
