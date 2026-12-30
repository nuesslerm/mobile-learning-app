/** The gate in front of the published dashboards. */
export interface SignIn {
  /** Finishes a sign-in that just came back and tells whether someone is signed in. */
  signedIn(): Promise<boolean>;
  /** Leaves the page for the sign-in; the page opens again afterwards. */
  begin(): Promise<void>;
}

/** What stands in front of the site: a sign-in, nothing on a development server, or no way in when the build names no tenant. */
export type SiteAccess = { kind: 'signIn'; signIn: SignIn } | { kind: 'open' } | { kind: 'notConfigured' };
