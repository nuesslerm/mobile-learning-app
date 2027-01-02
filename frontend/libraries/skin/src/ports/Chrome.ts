import type { ElementRef, ReactNode, Ref } from 'react';
import type { StyleProp, TextInput, TextStyle, ViewStyle } from 'react-native';

import type { IconName, IconProps } from './Icon';
import type { Space } from './Layout';

/** A button at the trailing end of a screen's bar. */
export interface ScreenHeaderAction {
  icon: IconName;
  /** The platform's own symbol for the same thing, for a bar the platform draws. */
  sfSymbol?: string;
  accessibilityLabel: string;
  onPress: () => void;
  testID: string;
}

/** The bar at the top of a screen: where the user is, and the way back. */
export interface ScreenHeaderProps {
  title: string;
  /** A second line under the title, for context. */
  subtitle?: string;
  /** What the top-left control is: the back arrow (default) or the drawer button. `onBack` is its handler either way. */
  leading?: 'back' | 'drawer';
  onBack?: () => void;
  backAccessibilityLabel?: string;
  /** The screen takes the platform's own glass bar where there is one, in place of a bar drawn in the screen. */
  glass?: boolean;
  /** The bar lies over the screen's content, which a `ScreenScroll` with `underHeader` scrolls beneath it. */
  overContent?: boolean;
  actions?: readonly ScreenHeaderAction[];
  /** `navigator`: the bar is declared to the navigator as the screen's header, for a route whose layout shows headers. The default draws it in the screen. */
  placement?: 'body' | 'navigator';
  testID: string;
}

/** The skin's own choices of look (light or dark, its themes), as the body of the Appearance screen. */
export interface AppearanceSettingsProps {
  /** The app's choices that are no skin's own (which skin), drawn among the skin's. */
  children?: ReactNode;
  testID: string;
}

/** The scrolling body of a screen: its groups with even gaps between them. */
export interface ScreenScrollProps {
  children: ReactNode;
  /** Starts below a header that lies over the content and scrolls beneath it. */
  underHeader?: boolean;
  testID: string;
}

/** A slim bar inside a sheet or a panel: a title in the middle, the way out on the left. */
export interface CompactHeaderProps {
  title?: string;
  onClose: () => void;
  closeIcon?: IconName;
  closeLabel?: string;
  /** Sits before the way out. */
  leading?: ReactNode;
  trailing?: ReactNode;
}

/** A round icon button that floats over content. */
export interface CompactIconButtonProps {
  icon: IconName;
  /** Read aloud, since the button shows no text. */
  label: string;
  onPress: () => void;
  tone?: IconProps['tone'];
  filled?: boolean;
  /** The one large button a floating bar leads with. */
  emphasis?: boolean;
  disabled?: boolean;
  testID?: string;
}

/** One line that scrolls sideways when it is wider than its place, and stands still when the person asked for less motion. */
export interface MarqueeLabelProps {
  label: string;
  textStyle?: TextStyle;
  /** How long it rests before each pass. */
  pauseMs?: number;
}

/** Tabs as a strip of pills that scrolls sideways. Each tab's testID is the strip's, a dash and its id. */
export interface CompactTabsProps {
  items: readonly { id: string; label: string; /** Stands out among the rest, as a tab with something new. */ accent?: boolean }[];
  value: string;
  onChange: (value: string) => void;
  testID: string;
}

/** A row of a dense list: pressed as a whole, with room for a control of its own at the end. */
export interface DenseActionRowProps {
  children: ReactNode;
  trailing?: ReactNode;
  onPress: () => void;
  /** Read aloud for the row. */
  label: string;
  density?: 'compact' | 'comfortable';
  testID?: string;
}

/** Controls that float over the bottom of a screen, the first at the left edge and the last at the right. */
export interface FloatingBarProps {
  children: ReactNode;
  /** Points above the screen's bottom edge. */
  bottom?: number;
  /** Where it sits across the screen, when not edge to edge. */
  style?: StyleProp<ViewStyle>;
  testID?: string;
}

/** One tab of a dock. */
export interface TabDockItem {
  id: string;
  label: string;
  icon: IconName;
  /** Drawn in place of the icon, as a profile picture. */
  glyph?: ReactNode;
  disabled?: boolean;
  testID?: string;
}

/** Tabs as a dock that floats over the bottom of a screen: a picture above a label each, one of them selected. */
export interface TabDockProps {
  items: readonly TabDockItem[];
  /** The id of the selected tab; none when the screen is not one of the dock's. */
  value?: string;
  /** Called for the selected tab too, as a press that scrolls its screen to the top. */
  onSelect: (id: string) => void;
  /** Points above the screen's bottom edge. */
  bottom?: number;
  /** Where it sits across the screen, when not 21 points in from each edge. */
  style?: StyleProp<ViewStyle>;
  /** Of the surface the tabs sit on. */
  testID?: string;
}

/** The head of a collection's list, centred: its artwork, its title, a few quiet lines and one way to start. */
export interface CollectionHeroProps {
  /** What the artwork box shows: a picture that fills it, or an icon. */
  artwork: ReactNode;
  title: string;
  /** Quiet lines under the title. */
  meta?: readonly string[];
  /** How far through the collection the person is, as a thin bar. */
  progress?: { done: number; total: number };
  action?: { label: string; onPress: () => void; disabled?: boolean; testID?: string };
  /** Takes less room, as while a search is typed. */
  compact?: boolean;
  /** Sits between the quiet lines and the action. */
  children?: ReactNode;
  testID?: string;
}

/** A rounded surface that floats over content. */
export interface FloatingSurfaceProps {
  children: ReactNode;
  tone?: 'regular' | 'subtle' | 'overlay';
  /** False for a card of content: glass is for what floats over content, and a glass control inside a glass card reads as mud. */
  glass?: boolean;
  padding?: Space;
  /** Its shape and how it lays out what it holds; the skin owns its colors. */
  style?: StyleProp<ViewStyle>;
  testID?: string;
}

/** A search field shaped as a pill, with a way to give the search up beside it. */
export interface SearchPillProps {
  value: string;
  onChangeText: (value: string) => void;
  onSubmit?: () => void;
  /** Shows a cancel button beside the field (`testID` and `Cancel`). */
  onCancel?: () => void;
  onFocus?: () => void;
  /** The field, to focus it or put it away from outside. */
  inputRef?: Ref<ElementRef<typeof TextInput>>;
  placeholder?: string;
  testID: string;
}

/** A header that is tall at the top of a screen and gives way to a short bar as the content scrolls under it. */
export interface CollapsingHeaderProps {
  /** The tall header; it scrolls away with the content. */
  expanded: ReactNode;
  /** The short bar that takes its place. */
  compact: ReactNode;
  children: ReactNode;
  /** Room under the content, in points. */
  bottomPadding?: number;
  testID: string;
  /** The scroller's own testID. */
  scrollViewTestID?: string;
}

/** The platform's glass behind a floating control, filling the control it sits in, where the platform and the skin have it; nothing elsewhere. */
export interface GlassFillProps {
  /** The control answers a touch, so the glass does too. */
  interactive?: boolean;
}

