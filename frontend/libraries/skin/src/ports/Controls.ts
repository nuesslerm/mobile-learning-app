import type { ViewStyle } from 'react-native';
import type { IconName } from './Icon';
import type { Space } from './Layout';

/** A look a screen asks of one button beyond the skin's own, as on a glass it draws itself. A skin honours what its button can draw and ignores the rest. */
export interface ButtonLook {
  height?: number;
  minWidth?: number;
  paddingHorizontal?: number;
  radius?: number;
  gap?: number;
  fontSize?: number;
  fontWeight?: '500' | '600' | '700';
  /** The label's and the glyph's color. */
  color?: string;
  iconSize?: number;
  iconFilled?: boolean;
  /** The platform's own symbol in place of the glyph, where the skin draws those. */
  systemSymbol?: string | { name: string; weight?: string };
  /** False keeps a skin with glass buttons from drawing this one in glass. */
  glass?: boolean;
  hitSlop?: number;
  style?: ViewStyle;
}

export interface ButtonProps {
  label: string;
  /** Leads the label. */
  icon?: IconName;
  onPress: () => void;
  /** `danger` marks an action that discards or deletes. */
  tone?: 'default' | 'danger';
  /** `primary` is a screen's main action; `secondary` sits on a quiet fill; `success` is the action that completes the work; `plain` has no surface, as a link in a line. A skin with one look for a button ignores it. */
  emphasis?: 'outline' | 'primary' | 'plain' | 'secondary' | 'success';
  /** `pill` rounds the ends fully. */
  shape?: 'pill';
  look?: ButtonLook;
  /** The button is one choice of a set: given, it is read aloud as a radio that is or is not picked, and the picked one stands out. */
  selected?: boolean;
  /** `regular` is the full-height action of a screen; `compact` (the default) sits in a row. A skin with one height ignores it. */
  size?: 'compact' | 'regular';
  disabled?: boolean;
  /** Read aloud in place of the label, when the label alone does not say what it does. */
  accessibilityLabel?: string;
  testID?: string;
}

export interface SpinnerProps {
  accessibilityLabel?: string;
  size?: 'small' | 'large';
  testID?: string;
}

export interface SwitchProps {
  value: boolean;
  onValueChange: (value: boolean) => void;
  /** Read aloud, since a switch has no text of its own. */
  accessibilityLabel: string;
  /** The track's color while it is on, for a screen that draws a page of its own. */
  onColor?: string;
  disabled?: boolean;
  testID?: string;
}

export interface TextFieldProps {
  /** A caption over the field. */
  label?: string;
  maxLength?: number;
  value: string;
  onChangeText: (value: string) => void;
  placeholder?: string;
  accessibilityLabel?: string;
  keyboard?: 'default' | 'url';
  /** What is typed is a secret: shown as dots. */
  secure?: boolean;
  autoFocus?: boolean;
  /** The keyboard's return key was pressed. */
  onSubmit?: () => void;
  testID?: string;
}

/** A card that says something is wrong and offers the one way out. */
export interface NoticeProps {
  title: string;
  detail: string;
  actionLabel: string;
  onAction: () => void;
}

/** A round button that shows only an icon. */
export interface IconButtonProps {
  icon: IconName;
  /** Read aloud, since the button shows no text. */
  accessibilityLabel: string;
  onPress: () => void;
  /** How much it stands out: `primary` is a screen's main action, `ghost` has no surface of its own. */
  variant?: 'primary' | 'secondary' | 'outline' | 'ghost';
  size?: 'sm' | 'md';
  tone?: 'default' | 'danger';
  /** Points, for a glyph smaller or larger than the button's own. */
  iconSize?: number;
  /** The platform's own symbol in place of the glyph, where the skin draws those. */
  systemSymbol?: string;
  /** A surface of the screen's own, as on a glass it draws itself. */
  surfaceColor?: string;
  look?: ButtonLook;
  disabled?: boolean;
  testID?: string;
}

/** A short status word in a pill. */
export interface BadgeProps {
  label: string;
  /** What the status means; the skin owns the colors. */
  tone?: 'neutral' | 'accent' | 'muted' | 'success' | 'warning' | 'danger' | 'outline';
  testID?: string;
}

/** A pill that filters or picks. */
export interface ChipProps {
  label: string;
  icon?: IconName;
  selected?: boolean;
  size?: 'sm' | 'md';
  /** A bolder label, for chips that are a screen's way in rather than a filter. */
  strong?: boolean;
  onPress?: () => void;
  testID?: string;
}

/** One of the values a control offers. Its own testID is the control's, a dash and the value. */
export interface Choice {
  value: string;
  label: string;
}

/** One value out of a few, all in sight on one track. */
export interface SegmentedControlProps {
  options: readonly Choice[];
  value: string;
  onChange: (value: string) => void;
  /** `thumb` slides one thumb under the chosen label; `filled` paints the chosen segment. */
  variant?: 'filled' | 'thumb';
  tone?: 'accent' | 'neutral';
  density?: 'default' | 'compact';
  /** `compact` is the iOS look at about 28 pt: a grey track and a raised white thumb, never an accent fill, whatever `variant` and `tone` say. `regular` (the default) keeps `variant`, `tone` and `density`. */
  size?: 'regular' | 'compact';
  /** A screen's own track and thumb, as on a glass it draws itself; a skin whose control has neither ignores them. */
  trackStyle?: ViewStyle;
  thumbStyle?: ViewStyle;
  testID?: string;
}

/** One value out of a few, as a row of joined buttons. One stays chosen. */
export interface ToggleGroupProps {
  options: readonly Choice[];
  value: string;
  onValueChange: (value: string) => void;
  size?: 'sm' | 'md';
  testID?: string;
}

/** The tabs of a view, one of them open. The view draws the open tab's content itself. */
export interface TabsProps {
  tabs: readonly Choice[];
  /** `underline` is the top-level sections of a screen: plain labels on a hairline, the open one bold over a short bar. `track` (the default) puts them on a rounded track. */
  variant?: 'track' | 'underline';
  value: string;
  onValueChange: (value: string) => void;
  testID?: string;
  /** Each tab's testID is this, a dash and its value; the bar's own testID when left out. */
  itemTestID?: string;
}

/** A span of time out of a few, as a row of small pills: the picked one is filled, the others are plain labels. */
export interface RangePillsProps {
  options: readonly Choice[];
  /** No pill is picked while the range was set another way. */
  value: string | null;
  onChange: (value: string) => void;
  /** Read aloud for the row, e.g. "Time range". */
  accessibilityLabel?: string;
  testID?: string;
}

/** A hairline between two parts of a screen. */
export interface SeparatorProps {
  marginBottom?: Space;
  testID?: string;
}

/** A field for more than one line of text. */
export interface TextareaProps {
  value: string;
  onChangeText: (value: string) => void;
  placeholder?: string;
  accessibilityLabel?: string;
  /** The lines it shows before it scrolls. */
  rows?: number;
  disabled?: boolean;
  testID?: string;
}
