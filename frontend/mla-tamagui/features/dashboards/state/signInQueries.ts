import { Logger } from '@lib/logging';
import { useMutation, useQuery } from '@tanstack/react-query';

import type { SignInUseCases } from './useCases/signIn';

const logged = (event: string) => (error: unknown): never => {
  Logger.withError(error).warn(event);
  throw error;
};

/** Whether someone is signed in, and the way to sign in. */
export function useSignIn(run: SignInUseCases) {
  const check = useQuery({ queryKey: ['dashboards', 'signedIn'], queryFn: () => run({ kind: 'CheckSignIn' }).catch(logged('dashboards.sign_in.check_failed')), retry: false, staleTime: Infinity });
  const begin = useMutation({ mutationFn: () => run({ kind: 'BeginSignIn' }).catch(logged('dashboards.sign_in.begin_failed')) });
  return { signedIn: check.data === true, busy: check.isPending || begin.isPending, failed: check.isError || begin.isError, begin: () => begin.mutate() };
}
