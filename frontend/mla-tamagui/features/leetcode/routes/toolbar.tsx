import { profiledRoute } from '@lib/app-platform';

import { ScreenHeader } from '@lib/skin/ui';
import { ToolbarConfigScreen } from '../ui/ToolbarConfigScreen';
import { backOrReplace, useRouteAction } from '../ui/useRouteAction';

function LeetCodeToolbarConfigRoute() {
  const leave = useRouteAction();
  return <>
    <ScreenHeader placement="navigator" glass testID="ToolbarConfigHeader" title="Toolbar" subtitle="Editor shortcuts" onBack={() => leave(() => backOrReplace('/'))} />
    <ToolbarConfigScreen />
  </>;
}

export default profiledRoute('leetcode/toolbar', LeetCodeToolbarConfigRoute);
