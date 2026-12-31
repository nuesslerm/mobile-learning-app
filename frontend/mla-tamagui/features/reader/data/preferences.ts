import AsyncStorage from '@react-native-async-storage/async-storage';

import type { Preferences, PreferencesPort } from '../domain/preferences';

const key = 'reader.preferences.v1';

export const preferences: PreferencesPort = {
  async load() {
    const raw = await AsyncStorage.getItem(key);
    return raw ? (JSON.parse(raw) as Preferences) : undefined;
  },
  save: (value) => AsyncStorage.setItem(key, JSON.stringify(value)),
};
