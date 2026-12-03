import { profiledRoute } from '@lib/app-platform';

import { ScreenHeader } from '@lib/skin/ui';
import { LoginScreen } from '../ui/LoginScreen';
import { backOrReplace, useRouteAction } from '../ui/useRouteAction';

function LeetCodeLoginRoute() {
  const leave = useRouteAction();
  return <>
    <ScreenHeader placement="navigator" glass testID="LeetCodeLoginHeader" title="Sign in" subtitle="LeetCode" onBack={() => leave(() => backOrReplace('/'))} />
    <LoginScreen />
  </>;
}

export default profiledRoute('leetcode/login', LeetCodeLoginRoute);
