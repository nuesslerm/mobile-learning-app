import type { ReactNode } from 'react';
import type { StyleProp, ViewStyle } from 'react-native';

import type { IconName } from './Icon';

interface MenuNodeBase {
  /** The row's testID and its key: unique in the whole tree. */
  testID: string;
  icon?: IconName;
  /** The platform's own symbol for the row, where the skin's menu is the platform's. */
  sfSymbol?: string;
}

/** A row that runs a handler. A toggle or an option sets `checked`; `keepOpen` leaves the menu showing after the press. */
export interface MenuActionNode extends MenuNodeBase {
  kind?: 'action';
  label: string;
  /** A second line under the label. */
  detail?: string;
  /** Inline PNGs for a platform menu; their pixel dimensions are used as points. */
  iosMenuImage?: { light: string; dark: string };
  checked?: boolean;
  keepOpen?: boolean;
  afterDismiss?: boolean;
  destructive?: boolean;
  disabled?: boolean;
  onPress: () => void;
}

/** Rows set apart by a hairline, with an optional heading. */
export interface MenuSectionNode {
  kind: 'section';
  testID: string;
  title?: string;
  items: MenuNode[];
}

/** A row that opens its own list in place of the current one. */
export interface MenuSubmenuNode extends MenuNodeBase {
  kind: 'submenu';
  label: string;
  destructive?: boolean;
  items: MenuNode[];
}

/** A row that opens a one-button confirmation. */
export interface MenuConfirmNode extends MenuNodeBase {
  kind: 'confirm';
  label: string;
  title: string;
  message: string;
  confirmLabel: string;
  onConfirm: () => void;
}

export type MenuNode = MenuActionNode | MenuSectionNode | MenuSubmenuNode | MenuConfirmNode;

/** The control that opens a menu from a header: its glyph, its name and the tree it shows. */
export interface HeaderMenuSpec {
  testID: string;
  accessibilityLabel: string;
  /** Text beside the glyph where the bar shows one. */
  label?: string;
  icon: IconName;
  sfSymbol?: string;
  /** A heading on top of the menu. */
  title?: string;
  items: MenuNode[];
}

export interface HeaderActionSpec {
  icon: IconName;
  sfSymbol?: string;
  accessibilityLabel: string;
  onPress: () => void;
  testID: string;
}

export interface HeaderStatusSpec {
  label: string;
  icon: IconName;
  sfSymbol?: string;
  testID: string;
  menu?: Pick<HeaderMenuSpec, 'accessibilityLabel' | 'items'>;
}

export type HeaderGroupItem = HeaderActionSpec | HeaderMenuSpec;

/** One description of a top bar with menus: a skin draws it in the screen or hands it to the platform's bar. A bar drawn in the screen names its parts by the testID and `Title`, `Subtitle`, `Back` or `Group` and the group's index. */
export interface ScreenHeaderSpec {
  title: string;
  subtitle?: string;
  nativeTitle?: 'capsule' | 'hidden';
  leadingStatus?: HeaderStatusSpec;
  onBack?: () => void;
  backAccessibilityLabel?: string;
  /** One group: the actions, then the menu last. Ignored when `groups` is given. */
  actions?: HeaderActionSpec[];
  menu?: HeaderMenuSpec;
  /** The groups left to right; the controls of one share a surface. */
  groups?: HeaderGroupItem[][];
  /** Something is in flight: the bar shows a spinner. */
  busy?: boolean;
  /** The content scrolls under the bar. */
  transparent?: boolean;
  nativeBackgroundColor?: string;
  nativeGlassMenuGroups?: boolean;
  hideNativeControlBackgrounds?: boolean;
  /** The screen takes the platform's own glass bar where there is one. */
  glass?: boolean;
  /** `navigator`: the bar is declared to the navigator as the screen's header. */
  placement?: 'body' | 'navigator';
  testID: string;
}

/** A button that opens a menu tree in a panel anchored to it. Its parts: the testID and `Content` for the open list, a checked row's testID and `Check`, a confirmation's testID and `Card` or `Confirm`. */
export interface MenuPanelProps {
  icon: IconName;
  accessibilityLabel: string;
  items: MenuNode[];
  /** The trigger's size, to match the controls beside it. */
  size: number;
  testID: string;
  /** A trigger of the screen's own in place of the icon button. */
  trigger?: ReactNode;
  triggerStyle?: StyleProp<ViewStyle>;
  glassTrigger?: boolean;
  placement?: 'above' | 'below' | 'beside' | 'overlap';
  glass?: boolean;
  /** The submenus open from the start, by testID. */
  openPath?: readonly string[];
  panelWidth?: number;
  panelRadius?: number;
}
