import { openProblems } from '../data/problems';
import { overrideKey, useDependencyOverrides } from '@lib/app-di';
import { twoSum } from '../data/twoSum';
import { restore, connect, connectionUrl, infer, generate } from '../data/rca';
import { saved, save, photos, clipboard } from '../data/library';
import { ladders } from '../data/examples';
import type { ReaderPorts } from '../domain/ports';

const reader = overrideKey<ReaderPorts>('reader');
const chatKey = overrideKey<Pick<ReaderPorts, 'chat'>>('readerChat');

export function useReaderSource(): ReaderPorts {
  const { chat } = useDependencyOverrides(chatKey);
  const overrides = useDependencyOverrides(reader);
  return {
    openProblems: overrides.generate || overrides.infer || overrides.connect ? undefined : openProblems,
    chat,
    demos: [ladders, twoSum],
    restore,
    connect,
    infer,
    generate,
    saved,
    save,
    photos,
    clipboard: async (kind, pasted) => {
      const value = pasted ?? (await clipboard());
      return kind === 'address' && value.trim() ? connectionUrl(value.trim()) : value;
    },
    ...overrides,
  };
}
