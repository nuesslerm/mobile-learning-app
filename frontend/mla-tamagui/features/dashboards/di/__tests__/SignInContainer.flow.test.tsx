import { createFlowApp, screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import type { SignIn } from '../../domain/signIn';
import { SignInGate } from '../../ui/signIn/SignInGate';
import { SIGN_IN_OVERRIDES, SignInContainer } from '../SignInContainer';

const app = createFlowApp({
  routes: { '../routes/index.tsx': { default: () => <SignInContainer><SignInGate>the dashboards</SignInGate></SignInContainer> } },
  routesRoot: '../routes/',
  basePath: '/dashboards',
});

const open = (signIn: SignIn) => app.render('/dashboards', { overrides: { [SIGN_IN_OVERRIDES.name]: { signIn } } });

describe('the gate of the published dashboards', () => {
  it('given someone who is signed in, when the site opens, then the dashboards show', async () => {
    await open({ signedIn: async () => true, begin: async () => undefined });

    expect(await screen.findByText('the dashboards')).toBeTruthy();
  });

  it('given nobody is signed in, when the site opens, then only the way to sign in shows, and pressing it begins the sign-in', async () => {
    let begun = 0;
    await open({ signedIn: async () => false, begin: async () => { begun += 1; } });
    await userEvent.click(await screen.findByTestId('SignInGate-Begin'));

    expect(screen.queryByText('the dashboards')).toBeNull();
    expect(begun).toBe(1);
  });

  it('given a sign-in that fails, when it is begun, then the page says so and offers it again', async () => {
    await open({ signedIn: async () => false, begin: async () => { throw new Error('no network'); } });
    await userEvent.click(await screen.findByTestId('SignInGate-Begin'));

    await waitFor(() => expect(screen.getByTestId('SignInGate-Failed').textContent).toBe('Sign-in did not work. Try again.'));
    expect(screen.getByTestId('SignInGate-Begin')).toBeTruthy();
  });
});
