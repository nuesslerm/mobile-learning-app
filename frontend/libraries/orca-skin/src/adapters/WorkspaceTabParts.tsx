import type { WorkspaceTabIconProps, WorkspaceTabInputProps, WorkspaceTabTextProps } from '@lib/skin';
import { Text, TextInput } from 'react-native';

import { glyph } from './controls/Icon';

export function WorkspaceTabText(props: WorkspaceTabTextProps) {
  return <Text {...props} />;
}

export function WorkspaceTabInput(props: WorkspaceTabInputProps) {
  return <TextInput {...props} />;
}

export function WorkspaceTabIcon({ name, size, color }: WorkspaceTabIconProps) {
  const Glyph = glyph(name);
  return <Glyph size={size} color={color} />;
}
