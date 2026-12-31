/** The gate in front of the published dashboards. */
export interface SignIn {
  /** Finishes a sign-in that just came back and tells whether someone is signed in. */
  signedIn(): Promise<boolean>;
  /** Leaves the page for the sign-in; the page opens again afterwards. */
  begin(): Promise<void>;
}
