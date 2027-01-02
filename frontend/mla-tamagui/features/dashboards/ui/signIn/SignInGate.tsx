import { Logger } from '@lib/logging';
import { Stack, Text } from '@lib/skin/layout';
import { Button, Spinner } from '@lib/skin/ui';
import type { ReactNode } from 'react';

import { useSignIn } from '../../state/signInQueries';
import { useSiteAccess } from '../../state/siteAccess';
import type { SignInUseCases } from '../../state/useCases/signIn';

function Page({ children }: { children: ReactNode }) {
  return (
    <Stack fill surface="base" align="center" distribute="center" gap="md" padding="lg" testID="SignInGate">
      <Text variant="heading">Dashboards</Text>
      {children}
    </Stack>
  );
}

function NotConfigured() {
  return <Page><Text variant="muted" testID="SignInGate-NotConfigured">Microsoft sign-in is not configured for this build.</Text></Page>;
}

function SignedIn({ run, children }: { run: SignInUseCases; children: ReactNode }) {
  const { signedIn, busy, failed, begin } = useSignIn(run);
  if (signedIn) return <>{children}</>;
  if (busy) return <Page><Spinner /></Page>;
  return (
    <Page>
      {failed ? <Text tone="danger" testID="SignInGate-Failed">Sign-in did not work. Try again.</Text> : null}
      <Button
        label="Sign in with Microsoft"
        onPress={() => {
          Logger.info('dashboards.sign_in.pressed');
          begin();
        }}
        testID="SignInGate-Begin"
      />
    </Page>
  );
}

/** Shows its children to someone who is signed in, and the way to sign in to anyone else. */
export function SignInGate({ children }: { children: ReactNode }) {
  const access = useSiteAccess();
  if (access.kind === 'open') return <>{children}</>;
  if (access.kind === 'notConfigured') return <NotConfigured />;
  return <SignedIn run={access.run}>{children}</SignedIn>;
}
