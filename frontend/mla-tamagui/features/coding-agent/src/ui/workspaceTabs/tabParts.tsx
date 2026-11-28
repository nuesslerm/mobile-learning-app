import { useSkin, type WorkspaceTabIconProps, type WorkspaceTabInputProps, type WorkspaceTabTextProps } from '@lib/skin';

/** A tab's text, drawn by the skin. */
export function TabText(props: WorkspaceTabTextProps) {
  const { WorkspaceTabText } = useSkin();
  return <WorkspaceTabText {...props} />;
}

/** A tab's field, drawn by the skin; the tab that renders it owns its focus and its keys. */
export function TabInput(props: WorkspaceTabInputProps) {
  const { WorkspaceTabInput } = useSkin();
  return <WorkspaceTabInput {...props} />;
}

/** A tab's icon, drawn by the skin in the color the tab gives it. */
export function TabIcon(props: WorkspaceTabIconProps) {
  const { WorkspaceTabIcon } = useSkin();
  return <WorkspaceTabIcon {...props} />;
}
