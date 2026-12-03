import { Logger } from '@lib/logging';
import { queryOptions, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import type { AppearancePreference, SettingsPreferencesPort } from '../domain/ports';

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

export function useAppearancePreference(port: SettingsPreferencesPort) {
  return useStoredPreference<AppearancePreference>('appearance', () => port.readAppearance(), (value) => port.writeAppearance(value), 'system');
}

export function useNotificationsPreference(port: SettingsPreferencesPort) {
  return useStoredPreference('notifications', () => port.readNotificationsEnabled(), (value) => port.writeNotificationsEnabled(value), false);
}

export function useLastUpdateCheck(port: SettingsPreferencesPort) {
  return useStoredPreference('last-update-check', () => port.readLastUpdateCheckAt(), (value) => (
    value === null ? Promise.resolve() : port.writeLastUpdateCheckAt(value)
  ), null);
}
