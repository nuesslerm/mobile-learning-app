import { useLifetime } from '@lib/effects';
import { Logger } from '@lib/logging';
import AsyncStorage from '@react-native-async-storage/async-storage';
import { useRef, useState } from 'react';
import { preserveDefaults } from './preserveDefaults';
import { defaults, type Options } from '../domain/reading';
type Saved = {
  preset: Options;
  order: string[];
  overrides: Record<string, Options>;
  focus: boolean;
  anchors: Record<string, { step: string; line: number; explanation: number }>;
};
const base: Saved = {
  preset: defaults,
  order: ['Settings', 'Code', 'Columns'],
  overrides: {},
  focus: false,
  anchors: {},
};
export function useReading(id: string) {
  const key = 'reader.preferences.v1';
  const cache = useRef(base);
  const [, set] = useState(base);
  const state = cache.current;
  const visible = useRef(false);
  visible.current = !!id;
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  function persist() {
    clearTimeout(timer.current);
    timer.current = undefined;
    void AsyncStorage.setItem(key, JSON.stringify(cache.current)).catch(() =>
      Logger.warn('reader.preference_write_failed')
    );
  }
  useLifetime(() => {
    let live = true;
    void AsyncStorage.getItem(key)
      .then((raw) => {
        if (live && raw && cache.current === base) {
          cache.current = JSON.parse(raw) as Saved;
          if (visible.current) set(cache.current);
        }
      })
      .catch(() => Logger.warn('reader.defaults_unavailable'));
    return () => {
      live = false;
      if (timer.current) persist();
    };
  });
  function update(patch: Partial<Saved>, render = true) {
    const next = { ...cache.current, ...patch };
    cache.current = next;
    if (render) set(next);
    if (render) persist();
    else if (!timer.current) timer.current = setTimeout(persist, 400);
  }
  const options = state.overrides[id] ?? state.preset;
  function preset(next: Options, known: string[]) {
    const overrides = preserveDefaults(cache.current, known);
    update({ preset: next, overrides });
  }
  function change(next: Options) {
    update({ overrides: { ...cache.current.overrides, [id]: next } });
  }
  function remember(patch: Partial<Saved['anchors'][string]>) {
    const anchors = cache.current.anchors;
    update(
      {
        anchors: {
          ...anchors,
          [id]: { ...(anchors[id] ?? { line: 0, step: '', explanation: 0 }), ...patch },
        },
      },
      false
    );
  }
  return { state, options, preset, change, update, remember, anchor: cache.current.anchors[id] };
}
