import { useLifetime } from '@lib/effects';
import { Logger } from '@lib/logging';
import { useRef, useState } from 'react';
import { changeOptions, preserveDefaults, readingOptions, type Preferences } from '../domain/preferences';
import { defaults, type Options } from '../domain/reading';
import { useReader } from './useCases';

const base: Preferences = {
  preset: defaults,
  order: ['Settings', 'Code', 'Columns'],
  overrides: {},
  focus: false,
  anchors: {},
};
export function useReading(id?: string, first = id) {
  const { run } = useReader();
  const cache = useRef(base);
  const [, set] = useState(base);
  const state = cache.current;
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  function persist() {
    clearTimeout(timer.current);
    timer.current = undefined;
    void run({ kind: 'SavePreferences', value: cache.current }).catch(() =>
      Logger.warn('reader.preference_write_failed')
    );
  }
  useLifetime(() => {
    let live = true;
    void run({ kind: 'LoadPreferences' })
      .then((saved) => {
        if (live && saved && cache.current === base) {
          cache.current = { ...saved, preset: { ...defaults, ...saved.preset } };
          set(cache.current);
        }
      })
      .catch(() => Logger.warn('reader.defaults_unavailable'));
    return () => {
      live = false;
      if (timer.current) persist();
    };
  });
  function update(patch: Partial<Preferences>, render = true) {
    const next = { ...cache.current, ...patch };
    cache.current = next;
    if (render) set(next);
    if (render) persist();
    else if (!timer.current) timer.current = setTimeout(persist, 400);
  }
  const options = readingOptions(state, id, first);
  function preset(next: Options, known: string[]) {
    const overrides = preserveDefaults(cache.current, known);
    update({ preset: next, overrides });
  }
  function change(next: Options) {
    if (!id) return preset(next, []);
    update({ overrides: changeOptions(cache.current, id, first ?? id, next) });
  }
  function remember(patch: Partial<Preferences['anchors'][string]>) {
    if (!id) return;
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
  return { state, options, preset, change, update, remember, anchor: id ? cache.current.anchors[id] : undefined };
}
