import { Logger } from '@lib/logging';
import { useSyncExternalStore } from 'react';

import { MASCOT_STYLES, type MascotStyle } from './rig';
import { DEFAULT_MASCOT, isMascotId, type MascotId } from './rigs';

/** Which character, drawn which way. */
export interface MascotChoice {
  style: MascotStyle;
  id: MascotId;
}

export const DEFAULT_CHOICE: MascotChoice = { style: 'vector', id: DEFAULT_MASCOT };

/** Stored as `style:id`; a bare id is a vector pick. */
export function parseMascotChoice(raw: string | null): MascotChoice | null {
  if (!raw) return null;
  const [first, second] = raw.split(':');
  const style = second === undefined ? 'vector' : first;
  const id = second === undefined ? first : second;
  if (!MASCOT_STYLES.includes(style as MascotStyle) || !isMascotId(id)) return null;
  return { style: style as MascotStyle, id };
}

export const formatMascotChoice = (choice: MascotChoice) => `${choice.style}:${choice.id}`;
const same = (a: MascotChoice, b: MascotChoice) => a.style === b.style && a.id === b.id;

/** Where the choice is kept; the app root hands over AsyncStorage, tests a map. */
export interface MascotChoiceStorage {
  getItem(key: string): Promise<string | null>;
  setItem(key: string, value: string): Promise<void>;
}

export const MASCOT_CHOICE_KEY = 'skin.mascot';

export function memoryMascotStorage(seed: Record<string, string> = {}): MascotChoiceStorage & { values: Map<string, string> } {
  const values = new Map(Object.entries(seed));
  return {
    values,
    getItem: async (key) => values.get(key) ?? null,
    setItem: async (key, value) => void values.set(key, value),
  };
}

let choice: MascotChoice = DEFAULT_CHOICE;
let storage: MascotChoiceStorage = memoryMascotStorage();
let touched = false;
const listeners = new Set<() => void>();

function publish(next: MascotChoice) {
  if (same(next, choice)) return;
  choice = next;
  listeners.forEach((listener) => listener());
}

/** Wires the store to its storage and reads the saved choice; a pick made while it reads wins. */
export async function configureMascotStorage(next: MascotChoiceStorage): Promise<void> {
  storage = next;
  touched = false;
  try {
    const saved = parseMascotChoice(await next.getItem(MASCOT_CHOICE_KEY));
    if (!touched && saved) publish(saved);
  } catch (cause) {
    Logger.withError(cause).warn('skin.mascot.read_failed');
  }
}

export function getMascotChoice(): MascotChoice {
  return choice;
}

export function setMascotChoice(next: MascotChoice): void {
  touched = true;
  publish(next);
  storage.setItem(MASCOT_CHOICE_KEY, formatMascotChoice(next)).catch((cause: unknown) => Logger.withError(cause).warn('skin.mascot.write_failed'));
}

/** Back to the default and an empty memory store, for tests. */
export function resetMascotChoice(): void {
  storage = memoryMascotStorage();
  touched = false;
  publish(DEFAULT_CHOICE);
}

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

export function useMascotChoice(): MascotChoice {
  return useSyncExternalStore(subscribe, getMascotChoice, getMascotChoice);
}
