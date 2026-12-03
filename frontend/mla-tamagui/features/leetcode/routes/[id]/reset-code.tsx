import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';

import { ResetCodeDialog } from '../../ui/ResetCodeDialog';
import { useDismissOverlayRoute } from '../../ui/dismissOverlayRoute';

function LeetCodeResetCodeRoute() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const dismiss = useDismissOverlayRoute(id);
  return (
    <ResetCodeDialog
      onDismiss={dismiss}
    />
  );
}

export default profiledRoute('leetcode/[id]/reset-code', LeetCodeResetCodeRoute);
