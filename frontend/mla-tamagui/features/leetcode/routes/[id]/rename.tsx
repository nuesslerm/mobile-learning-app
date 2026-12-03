import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';

import { RenameSymbolDialog } from '../../ui/RenameSymbolDialog';
import { useDismissOverlayRoute } from '../../ui/dismissOverlayRoute';

function LeetCodeRenameSymbolRoute() {
  const { id, symbol } = useLocalSearchParams<{ id: string; symbol?: string }>();
  const dismiss = useDismissOverlayRoute(id);

  return (
    <RenameSymbolDialog
      initialTarget={symbol}
      onDismiss={dismiss}
    />
  );
}

export default profiledRoute('leetcode/[id]/rename', LeetCodeRenameSymbolRoute);
