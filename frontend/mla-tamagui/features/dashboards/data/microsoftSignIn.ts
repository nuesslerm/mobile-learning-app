import type { SignIn } from '../domain/signIn';

export type MicrosoftSignInConfig = { clientId: string; tenantId: string; redirectUri: string };

/** Signs in with one Microsoft tenant; the session ends with the browser tab. */
export function createMicrosoftSignIn({ clientId, tenantId, redirectUri }: MicrosoftSignInConfig): SignIn {
  const ready = import('@azure/msal-browser').then(async ({ PublicClientApplication }) => {
    const client = new PublicClientApplication({
      auth: { clientId, authority: `https://login.microsoftonline.com/${tenantId}`, redirectUri },
      cache: { cacheLocation: 'sessionStorage' },
    });
    await client.initialize();
    return client;
  });
  return {
    async signedIn() {
      const client = await ready;
      await client.handleRedirectPromise();
      return client.getAllAccounts().length > 0;
    },
    async begin() {
      await (await ready).loginRedirect({ scopes: ['openid', 'profile'] });
    },
  };
}
