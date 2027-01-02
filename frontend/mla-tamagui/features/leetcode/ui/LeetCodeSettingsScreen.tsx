import { Logger } from '@lib/logging';
import { Row, Stack, Text } from '@lib/skin/layout';
import { Button, InsetGroup, ScreenScroll } from '@lib/skin/ui';

import { useLeetCodeAuthStore } from '../state/authStore';
import { useLeetCodeFlag } from '../state/useLeetCodeFlag';
import { AutocompleteSettingRow } from './AutocompleteSettingRow';
import { BlockViewSettingRow } from './BlockViewSettingRow';
import { CursorHandleSettingRow } from './editor/CursorHandleSettingRow';
import { RunnerSettingRow } from './RunnerSettingRow';
import { useRouteNavigation } from './useRouteAction';

function AuthRow({ pushRoute }: { pushRoute: ReturnType<typeof useRouteNavigation>['pushRoute'] }) {
  const isLoggedIn = useLeetCodeAuthStore((s) => s.isLoggedIn);
  const username = useLeetCodeAuthStore((s) => s.username);
  const clearCredentials = useLeetCodeAuthStore((s) => s.clearCredentials);

  return (
    <Row
      align="center"
      distribute="between"
      gap="md"
      marginTop="md"
      marginX="lg"
      paddingX={14}
      paddingY="md"
      radius="md"
      bordered
      surface="base"
      testID="LeetcodeListAuthRow"
    >
      <Stack fill>
        <Text variant="muted" testID="LeetcodeListAuthLabel">
          {isLoggedIn ? 'Signed in as' : 'Not signed in'}
        </Text>
        <Text
          variant={isLoggedIn ? 'strong' : 'muted'}
          testID="LeetcodeListAuthValue"
        >
          {isLoggedIn
            ? username
            : 'Sign in to LeetCode to unlock account features.'}
        </Text>
      </Stack>
      {isLoggedIn ? (
        <Button label="Log out"
          testID="LeetcodeListLogout"
          onPress={clearCredentials} />
      ) : (
        <Button label="Sign in" emphasis="primary"
          testID="LeetcodeListSignIn"
          onPress={() => {
            Logger.info('leetcode.settings.signin_tap', { isLoggedIn });
            pushRoute('/leetcode/login');
          }} />
      )}
    </Row>
  );
}

export function LeetCodeSettingsScreen(): React.ReactElement {
  const { pushRoute } = useRouteNavigation();
  const cursorPad = useLeetCodeFlag('cursorPad');

  return (
    <Stack fill surface="base" testID="LeetcodeListSettingsScreen">
      <ScreenScroll underHeader testID="LeetcodeSettingsScroll">
        <AuthRow pushRoute={pushRoute} />
        <Stack marginX="lg" marginTop="md">
          <Text variant="muted" testID="LeetcodeSettingsEditorTitle">Editor</Text>
        </Stack>
        <InsetGroup inset testID="LeetcodeSettingsEditorGroup">
          <RunnerSettingRow />
          <AutocompleteSettingRow />
          {cursorPad ? <CursorHandleSettingRow /> : null}
          <BlockViewSettingRow />
        </InsetGroup>
      </ScreenScroll>
    </Stack>
  );
}
