import { Logger } from '@lib/logging';
import { queryOptions, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import type { AppearancePreference } from '../domain/ports';
import { useCodingAgent } from './useCases';

type PreferenceName = 'appearance' | 'notifications' | 'last-update-check';
type PreferenceValue = string | boolean | number | null;

function preferenceQuery<T extends PreferenceValue>(name: PreferenceName, read: () => Promise<T>) {
  return queryOptions({
    queryKey: ['coding-agent', 'device-preference', name],
    queryFn: async () => {
      try {
        return { value: await read() };
      } catch (error) {
        Logger.withError(error).withMetadata({ name }).warn('coding-agent.settings.read_failed');
        throw error;
      }
    },
    staleTime: Infinity,
    networkMode: 'always',
  });
}

function useStoredPreference<T extends PreferenceValue>(
  name: PreferenceName,
  read: () => Promise<T>,
  write: (value: T) => Promise<void>,
  initial: T,
) {
  const client = useQueryClient();
  const options = preferenceQuery(name, read);
  const { queryKey } = options;
  const { data = initial } = useQuery({ ...options, placeholderData: { value: initial }, select: (data) => data.value });
  const { mutate } = useMutation({
    networkMode: 'always',
    scope: { id: `coding-agent-device-preference-${name}` },
    mutationKey: queryKey,
    mutationFn: write,
    onMutate: (value) => {
      void client.cancelQueries({ queryKey, exact: true });
      client.setQueryData(queryKey, { value });
    },
    onError: (error) => {
      Logger.withError(error).withMetadata({ name }).warn('coding-agent.settings.write_failed');
    },
    onSettled: async (_data, error) => {
      if (error && client.isMutating({ mutationKey: queryKey, exact: true }) === 1) {
        await client.invalidateQueries({ queryKey, exact: true });
      }
    },
  });
  return { preference: data, select: mutate };
}

export function useAppearancePreference() {
  const { run } = useCodingAgent();
  return useStoredPreference<AppearancePreference>('appearance', () => run({ kind: 'LoadAppearance' }), (appearance) => run({ kind: 'SaveAppearance', appearance }), 'dark');
}

export function useNotificationsPreference() {
  const { run } = useCodingAgent();
  return useStoredPreference('notifications', () => run({ kind: 'LoadNotifications' }), (enabled) => run({ kind: 'SaveNotifications', enabled }), false);
}

export function useLastUpdateCheck() {
  const { run } = useCodingAgent();
  return useStoredPreference('last-update-check', () => run({ kind: 'LoadLastUpdateCheck' }), (at) => (
    at === null ? Promise.resolve() : run({ kind: 'SaveLastUpdateCheck', at })
  ), null);
}
