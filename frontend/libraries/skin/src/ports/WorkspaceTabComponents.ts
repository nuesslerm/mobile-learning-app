import type { ComponentRef, ReactNode, Ref } from 'react';
import type { TextInput, TextInputProps, TextProps } from 'react-native';

import type { IconName } from './Icon';

/** One pressable key or tool in a workspace tab's control rows. */
export interface WorkspaceTabControlProps {
  label: string;
  children?: ReactNode;
  terminal?: boolean;
  browser?: 'tool' | 'key';
  display?: string;
  onPress: () => void;
  selected?: boolean;
  disabled?: boolean;
}

/** Text inside a workspace tab: the tab places and colors it with the skin theme's tab colors. */
export type WorkspaceTabTextProps = TextProps;

/** The field a tab types into, as its owner holds it to focus it and read its selection. */
export type WorkspaceTabInputHandle = ComponentRef<typeof TextInput>;

/** A field inside a workspace tab. The tab owns its focus and what its keys do; the skin only draws it. */
export type WorkspaceTabInputProps = TextInputProps & { ref?: Ref<WorkspaceTabInputHandle> };

/** An icon inside a workspace tab, in the tab color its owner gives it. */
export interface WorkspaceTabIconProps {
  name: IconName;
  size: number;
  color: string;
}
