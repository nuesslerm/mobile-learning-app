import type { Handler, Message } from '@lib/use-case';

import type { Preferences, PreferencesPort } from '../../domain/preferences';

type Ports = { preferences: PreferencesPort };

export type LoadPreferences = Message<'LoadPreferences', Promise<Preferences | undefined>>;
export const loadPreferencesHandler: Handler<LoadPreferences, Ports> = (_, { preferences }) => preferences.load();

export type SavePreferences = Message<'SavePreferences', Promise<void>> & { value: Preferences };
export const savePreferencesHandler: Handler<SavePreferences, Ports> = ({ value }, { preferences }) => preferences.save(value);
