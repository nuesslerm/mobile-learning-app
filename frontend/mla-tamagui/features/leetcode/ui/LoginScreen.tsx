import { useSkinTheme } from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import { PlacedText, Spinner, Text } from '@lib/skin/ui';
import { useIsFocused } from 'expo-router';

import { useLeetCodeLoginStatus } from '../state/loginQueries';
import { deriveCaptureBannerMessage } from './captureBannerMessage';
import { deriveLoginStatusMessage } from './loginStatusMessage';

const signedOut = { isSignedIn: false, username: null };

/**
 * Read-only connection status for leetcode-backend. There is no login form
 * here on either platform: signing in is an out-of-band operator action (a
 * separate login-capture tool drives a real browser and pushes the resulting
 * session straight to the backend). This screen only reflects what the
 * backend currently reports.
 */
export function LoginScreen(): React.ReactElement {
  const { colors } = useSkinTheme();
  const focused = useIsFocused();
  const { status, loading, capture, captureCheckedAt } = useLeetCodeLoginStatus(focused);
  const message = deriveLoginStatusMessage(status ?? signedOut);
  const captureBanner = capture ? deriveCaptureBannerMessage(capture, captureCheckedAt) : null;

  return (
    <Stack fill surface="base" testID="LoginScreen">
      <Stack gap="xs" paddingX="lg" paddingTop="md" paddingBottom="sm" testID="LoginScreenStatus">
        <Text variant="strong" testID="LoginScreenMessage">
          {message}
        </Text>
        <Text variant="muted" testID="LoginScreenExplainer">
          Signing in happens out-of-band, run by an operator via a separate
          login-capture session. This screen only shows whether leetcode-backend
          currently has a valid LeetCode session.
        </Text>
        {captureBanner ? (
          <PlacedText testID="LoginScreenCaptureBanner" style={{ fontSize: 13, color: colors.warningText, fontWeight: '500' }}>
            {captureBanner}
          </PlacedText>
        ) : null}
      </Stack>

      {loading ? (
        <Stack
          fill
          align="center"
          distribute="center"
          testID="LoginScreenSpinner"
        >
          <Spinner size="large" />
        </Stack>
      ) : null}
    </Stack>
  );
}
