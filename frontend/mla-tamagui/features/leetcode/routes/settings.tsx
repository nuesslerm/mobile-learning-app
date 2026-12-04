import { profiledRoute } from '@lib/app-platform';
import { ScreenHeader } from '@lib/skin/ui';

import { LeetCodeSettingsScreen } from '../ui/LeetCodeSettingsScreen';
import { backOrReplace, useRouteAction } from '../ui/useRouteAction';

function LeetCodeSettingsRoute() {
  const leave = useRouteAction();
  return (
    <>
      <ScreenHeader
        placement="navigator"
        glass
        testID="LeetCodeSettingsHeader"
        title="Settings"
        subtitle="LeetCode & Editor"
        onBack={() => leave(() => backOrReplace('/'))}
      />
      <LeetCodeSettingsScreen />
    </>
  );
}

export default profiledRoute('leetcode/settings', LeetCodeSettingsRoute);
