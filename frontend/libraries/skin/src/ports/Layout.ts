import type { ElementRef, ReactNode, Ref } from 'react';
import type { TextInput as NativeTextInput, TextInputProps as NativeTextInputProps, TextProps as NativeTextProps } from 'react-native';

/** A step of the skin's spacing scale, or points when a screen computes the distance (a safe-area inset). */
export type Space = 'none' | 'xs' | 'sm' | 'md' | 'lg' | 'xl' | number;

/** What a box or a text takes: every value is listed, so the compiler can resolve it and no skin drops one. */
export type BoxSpace = Exclude<Space, number> | 4 | 6 | 10 | 14 | 18 | 32;

/** What a box is painted with; the skin owns the colors. `done` marks what is finished or mastered. */
export type Surface = 'none' | 'base' | 'group' | 'raised' | 'accent' | 'onAccent' | 'done';

export interface LayoutProps {
  children?: ReactNode;
  gap?: BoxSpace;
  padding?: BoxSpace;
  paddingX?: BoxSpace;
  paddingY?: BoxSpace;
  paddingTop?: BoxSpace;
  paddingBottom?: BoxSpace;
  marginX?: BoxSpace;
  marginTop?: BoxSpace;
  marginBottom?: BoxSpace;
  align?: 'start' | 'center' | 'end' | 'stretch';
  justify?: 'start' | 'center' | 'end' | 'between';
  /** What does not fit on the line goes on the next. */
  wrap?: boolean;
  /** Takes the room its parent has left. */
  grow?: boolean;
  surface?: Surface;
  radius?: 'none' | 'sm' | 'md' | 'lg' | 'pill';
  /** A hairline around the box, in the skin's border color. */
  bordered?: boolean;
  testID?: string;
}

export interface TextProps {
  children?: ReactNode;
  variant?: 'body' | 'title' | 'heading' | 'large' | 'small' | 'muted' | 'strong' | 'code';
  /** `onColor` is white in every skin and scheme: text on a colour or a picture the feature paints itself. */
  tone?: 'default' | 'muted' | 'onAccent' | 'onColor' | 'danger';
  /** Set in capitals, as the label over a group. */
  caps?: boolean;
  /** Less than fully opaque, for a secondary line on an accent surface. */
  dimmed?: boolean;
  grow?: boolean;
  numberOfLines?: number;
  /** The reader can select and copy it. */
  selectable?: boolean;
  marginX?: BoxSpace;
  marginTop?: BoxSpace;
  marginBottom?: BoxSpace;
  testID?: string;
}

/** Text a screen places and sizes itself, as a glyph to trace or a figure of a bespoke layout: React Native's own text props, in the skin's typeface unless the style names one. */
export type PlacedTextProps = NativeTextProps;

/** A field a screen places and styles itself, as the answer box of an exercise: React Native's own input props, and a ref to focus it by. */
export type PlacedInputProps = NativeTextInputProps & { ref?: Ref<ElementRef<typeof NativeTextInput>> };

/** How far along something is, as a filled track. Its parts are the testID and `Fill` or `Track`. */
export interface ProgressBarProps {
  /** From 0 to 1; a value outside is clamped. */
  ratio: number;
  testID: string;
}
