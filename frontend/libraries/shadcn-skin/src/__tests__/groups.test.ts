/// <reference types="vite/client" />
import { describe, expect, it } from 'vitest';

const GROUPS = import.meta.glob('../adapters/groups/*.tsx', { eager: true }) as Record<string, Record<string, Record<string, unknown>>>;

describe('entry groups', () => {
  for (const [file, module] of Object.entries(GROUPS)) {
    const [entries] = Object.values(module);
    for (const [key, component] of Object.entries(entries ?? {})) {
      it(`given ${file.split('/').pop()}, when ${key} is read, then it is a component`, () => {
        expect(component).toBeTypeOf('function');
      });
    }
  }
});
