import type { Handler, Message, UseCases } from '@lib/use-case';

import type { SignIn } from '../../domain/signIn';

type Ports = { signIn: SignIn };

/** Whether someone is signed in; a sign-in that just came back is finished first. */
export type CheckSignIn = Message<'CheckSignIn', Promise<boolean>>;
const checkSignInHandler: Handler<CheckSignIn, Ports> = (_, { signIn }) => signIn.signedIn();

/** Leaves the page for the sign-in. */
export type BeginSignIn = Message<'BeginSignIn', Promise<void>>;
const beginSignInHandler: Handler<BeginSignIn, Ports> = (_, { signIn }) => signIn.begin();

export const signInHandlers = { CheckSignIn: checkSignInHandler, BeginSignIn: beginSignInHandler };
export type SignInUseCases = UseCases<typeof signInHandlers>;
