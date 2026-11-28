import type { ReactNode } from 'react';

import type { IconName } from './Icon';
import type { Space } from './Layout';

/** A box that holds one topic. */
export interface CardProps {
  children?: ReactNode;
  /** What the card says about its content; the skin owns the colors. */
  tone?: 'default' | 'accent' | 'danger' | 'warning';
  gap?: Space;
  testID?: string;
}

/** The lines a card opens with: its title, and what else names its content. */
export interface CardHeaderProps {
  children?: ReactNode;
}

/** What a card holds under its header. */
export interface CardContentProps {
  children?: ReactNode;
  gap?: Space;
}

/** One row of a list. Pressed, it opens or picks what it names. */
export interface ListItemProps {
  children?: ReactNode;
  /** A trailing chevron, for a row that opens another screen. */
  showChevron?: boolean;
  onPress?: () => void;
  /** Read aloud for a row that can be pressed. */
  accessibilityLabel?: string;
  /** The row is the picked one of a set. */
  selected?: boolean;
  disabled?: boolean;
  /** `grouped` rows sit flush inside an `InsetGroup`; a `standalone` row has a surface of its own. */
  variant?: 'standalone' | 'grouped';
  testID: string;
}

/** Rows on one rounded surface, a hairline between each two. */
export interface InsetGroupProps {
  children: ReactNode;
  surface?: 'solid' | 'transparent';
  /** Leaves the screen's margin on both sides. */
  inset?: boolean;
  /** Where the hairlines start, in points from the group's left edge. */
  separatorInset?: number;
  testID: string;
}

/** One number of a dashboard, with what it counts. */
export interface StatTileProps {
  icon: IconName;
  value: string;
  label: string;
}

/** A note set apart from the text around it, colored by what it means. */
export interface AdmonitionProps {
  variant: 'info' | 'success' | 'warning' | 'error';
  title?: string;
  /** The note's body. */
  children?: ReactNode;
  testID?: string;
}

/** Source code as it was written, in a fixed-width face. */
export interface CodeBlockProps {
  code: string;
  /** A line above the code, such as a file name. */
  title?: string;
  language?: string;
  /** Shows a copy button that hands the code here. */
  onCopy?: (code: string) => void;
  testID?: string;
}

/** Markdown text drawn as headings, lists, links and code. */
export interface MarkdownProps {
  content: string;
  /** Gives every fenced block a copy button that hands its code here. */
  onCopyCode?: (code: string) => void;
}

export interface DiffLine {
  kind: 'add' | 'del' | 'ctx';
  text: string;
  oldNo?: number;
  newNo?: number;
}

export interface DiffHunk {
  header: string;
  lines: DiffLine[];
}

export interface DiffFile {
  path: string;
  oldPath?: string;
  additions: number;
  deletions: number;
  hunks: DiffHunk[];
}

/** The changed lines of files, as `git diff` gives them. */
export interface DiffViewProps {
  files: DiffFile[];
  testID?: string;
}
