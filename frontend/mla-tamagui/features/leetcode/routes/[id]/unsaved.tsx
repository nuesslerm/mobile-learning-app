import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';

import { UnsavedChangesDialog } from '../../ui/UnsavedChangesDialog';
import { useDismissOverlayRoute } from '../../ui/dismissOverlayRoute';

function LeetCodeUnsavedChangesRoute() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const dismiss = useDismissOverlayRoute(id);
  return (
    <UnsavedChangesDialog
      onDismiss={dismiss}
    />
  );
}

export default profiledRoute('leetcode/[id]/unsaved', LeetCodeUnsavedChangesRoute);
