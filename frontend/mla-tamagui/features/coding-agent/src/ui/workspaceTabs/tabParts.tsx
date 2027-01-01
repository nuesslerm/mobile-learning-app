import { type WorkspaceTabIconProps, type WorkspaceTabInputProps, type WorkspaceTabTextProps } from '@lib/skin';
import { Button, WorkspaceTabIcon, WorkspaceTabInput, WorkspaceTabText } from '@lib/skin/ui';
import { View } from 'react-native';

/** A tab's text, drawn by the skin. */
export function TabText(props: WorkspaceTabTextProps) {
  return <WorkspaceTabText {...props} />;
}

/** A tab's field, drawn by the skin; the tab that renders it owns its focus and its keys. */
export function TabInput(props: WorkspaceTabInputProps) {
  return <WorkspaceTabInput {...props} />;
}

/** A tab's icon, drawn by the skin in the color the tab gives it. */
export function TabIcon(props: WorkspaceTabIconProps) {
  return <WorkspaceTabIcon {...props} />;
}

/** What stopped a tab, and the one way on from it. */
export function TabFailure({ message, color, action, onAction }: { message: string; color: string; action: string; onAction: () => void }) {
  return (
    <View style={{ padding: 16, gap: 12 }}>
      <TabText accessibilityRole="alert" style={{ color }}>
        {message}
      </TabText>
      <Button label={action} onPress={onAction} />
    </View>
  );
}
