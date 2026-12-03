import type { WorkspaceTabIconProps, WorkspaceTabInputProps, WorkspaceTabTextProps } from '@lib/skin';
import { Text, TextInput } from 'react-native';

import { ICONS } from '../controls/icon';

// A tab's own text, field and icons are placed and colored by the tab with the skin theme's tab colors, so both skins draw them with
// the platform's text and field: the design system's would bring a face, a size and padding of their own into the terminal and the bar.
export function WorkspaceTabText(props: WorkspaceTabTextProps) {
  return <Text {...props} />;
}

export function WorkspaceTabInput(props: WorkspaceTabInputProps) {
  return <TextInput {...props} />;
}

export function WorkspaceTabIcon({ name, size, color }: WorkspaceTabIconProps) {
  const Glyph = ICONS[name];
  return <Glyph size={size} color={color} />;
}
