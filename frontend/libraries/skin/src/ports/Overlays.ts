import type { ReactNode } from 'react';
import type { ColorValue, StyleProp, ViewStyle } from 'react-native';

/** A look a screen asks of one sheet beyond the skin's own. A skin honours what its sheet can draw and ignores the rest. */
export interface SheetAppearance {
  cornerRadius?: number;
  bottomCornerRadius?: number;
  /** Lifted off the screen's edges by these insets. */
  floating?: { horizontalInset?: number; bottomInset?: number };
  /** `none` leaves what is behind undimmed; a tap there still closes the sheet. */
  backdrop?: 'dim' | 'none';
  backdropOpacity?: number;
  surfaceStyle?: StyleProp<ViewStyle>;
  handleStyle?: StyleProp<ViewStyle>;
  /** The glass a skin with a glass sheet draws it in. */
  glass?: { scheme?: 'auto' | 'light' | 'dark'; tint?: ColorValue; overlay?: ColorValue };
}

/** A panel that rises from the bottom edge over what it is mounted in. */
export interface SheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Runs once the sheet has left the screen, after its way down (not as that starts: `onOpenChange` is that). */
  onClosed?: () => void;
  children: ReactNode;
  /** The heights it rests at, in percent of the screen, largest first. */
  snapPoints?: number[];
  /** Makes the handle a button of this name that closes the sheet. */
  handleLabel?: string;
  /** False lets assistive technology reach the controls inside one by one. */
  accessible?: boolean;
  /** False leaves a drag on the content to what is inside it, as a wheel or a pager. */
  dragsFromContent?: boolean;
  /** Leaves the sheet anchored instead of lifting when the software keyboard opens. */
  keyboardOverlay?: boolean;
  appearance?: SheetAppearance;
  testID: string;
}

/** A row pinned over a sheet's scrolling body: a title, and a close control when `onClose` is given (its testID is the header's and `Close`). */
export interface SheetHeaderProps {
  children: ReactNode;
  onClose?: () => void;
  /** Beside the title on the left. */
  leading?: ReactNode;
  /** Beside the title on the right, before the close control. */
  trailing?: ReactNode;
  style?: StyleProp<ViewStyle>;
  testID: string;
}

/** The part of a sheet that scrolls: a sheet's own drag and a plain scroller would fight over the touch. The sheet keeps its content off its sides. */
export interface SheetScrollProps {
  children: ReactNode;
  /** A tap on a control lands while the keyboard is up, instead of only putting it away. */
  tapsReachControls?: boolean;
  automaticallyAdjustKeyboardInsets?: boolean;
  contentContainerStyle?: StyleProp<ViewStyle>;
  testID?: string;
}

/** A sheet that covers the page, as the platform presents one; a swipe down puts it away. */
export interface PageSheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** The sheet has left the screen. */
  onDismiss?: () => void;
  children: ReactNode;
  contentStyle?: ViewStyle;
  testID: string;
}

/** Pages side by side inside a sheet, with a dot for each. */
export interface SheetPagerProps {
  pages: readonly { id: string; label: string; content: ReactNode }[];
  page: number;
  onPageChange: (index: number) => void;
}

/** A question that needs an answer before anything else: confirm or cancel. */
export interface AlertDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  confirmLabel?: string;
  cancelLabel?: string;
  /** Confirming discards or deletes. */
  destructive?: boolean;
  onConfirm: () => void;
  /** False when the route it sits in is already the modal layer. */
  modal?: boolean;
  /** Its parts are this, a dash and `Title`, `Description`, `Cancel` or `Confirm`. */
  testID: string;
}

/** A question answered with a line of text. */
export interface PromptDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  initialValue?: string;
  placeholder?: string;
  confirmLabel?: string;
  onSubmit: (value: string) => void;
  /** False when the route it sits in is already the modal layer. */
  modal?: boolean;
  /** Its parts are this, a dash and `Title`, `Description`, `Input`, `Cancel` or `Confirm`. */
  testID: string;
}

/** A dialog around content of the caller's own, which scrolls when it is tall, over a row of buttons that ends in Close. */
export interface ContentDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  subtitle?: string;
  children: ReactNode;
  /** The tallest the content gets before it scrolls, in points. */
  maxContentHeight?: number;
  /** The buttons before Close, in order. */
  actions?: readonly { label: string; emphasis: 'outline' | 'secondary'; onPress: () => void; testID: string }[];
  closeLabel?: string;
  /** Its parts are this, a dash and `Content`, `Title`, `Subtitle`, `Scroll` or `Close`. */
  testID: string;
}
