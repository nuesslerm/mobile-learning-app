import { useSkinTheme, type WorkspaceTabControlProps } from '@lib/skin';
import { WorkspaceTabControl } from '@lib/skin/ui';

export function useTabColors() {
  return useSkinTheme().tabs;
}

export function TabControl(props: WorkspaceTabControlProps) {
  return <WorkspaceTabControl {...props} />;
}
