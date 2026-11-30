import type { ElementRef, ReactNode, Ref } from 'react';
import type { ScrollView, ScrollViewProps, StyleProp, TextStyle, ViewStyle } from 'react-native';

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

/** What a toolbar is drawn with: the keyboard's height under it and its own measured height. */
export interface KeyboardToolbarRenderContext {
  activeId: string | null;
  keyboardHeight: number;
  toolbarHeight: number;
}

/** The part of a screen whose fields share one toolbar on top of the keyboard. The toolbar shows while the keyboard is up and nothing covers the screen. */
export interface KeyboardToolbarTargetProps {
  children: ReactNode;
  toolbar: (context: KeyboardToolbarRenderContext) => ReactNode;
  /** The keyboard as the screen reads it. A skin that reads the keyboard itself ignores it. */
  keyboard: { visible: boolean; height: number };
  /** Something lies over the screen, as a sheet: the toolbar leaves. A skin that knows by itself ignores it. */
  covered?: boolean;
  testID: string;
  /** `KeyboardToolbar` when left out. */
  toolbarTestID?: string;
}

/** A scroller inside a `KeyboardToolbarTarget`: its content ends above the keyboard and the toolbar. */
export type KeyboardToolbarScrollProps = ScrollViewProps & {
  /** The room under the content while the keyboard is down. */
  bottomInset?: number;
  growContentContainer?: boolean;
  ref?: Ref<ElementRef<typeof ScrollView>>;
};
