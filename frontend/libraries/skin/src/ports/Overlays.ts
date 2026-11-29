import type { ReactNode } from 'react';

/** A panel that rises from the bottom edge over what it is mounted in. */
export interface SheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  children: ReactNode;
  /** The heights it rests at, in percent of the screen, largest first. */
  snapPoints?: number[];
  /** Makes the handle a button of this name that closes the sheet. */
  handleLabel?: string;
  /** False lets assistive technology reach the controls inside one by one. */
  accessible?: boolean;
  testID: string;
}

/** The part of a sheet that scrolls: a sheet's own drag and a plain scroller would fight over the touch. */
export interface SheetScrollProps {
  children: ReactNode;
  /** A tap on a control lands while the keyboard is up, instead of only putting it away. */
  tapsReachControls?: boolean;
  testID?: string;
}

/** A sheet that covers the page, as the platform presents one; a swipe down puts it away. */
export interface PageSheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** The sheet has left the screen. */
  onDismiss?: () => void;
  children: ReactNode;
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
