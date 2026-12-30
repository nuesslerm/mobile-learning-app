import { overrideKey, useDependencyOverrides } from '@lib/app-di';
import { twoSum } from '../data/twoSum';
import { restore, connect, infer, generate } from '../data/rca';
import { saved, save, photos } from '../data/library';
import { ladders } from '../data/examples';
import type { ReaderPorts } from '../domain/ports';

const reader = overrideKey<ReaderPorts>('reader');
const chatKey = overrideKey<Pick<ReaderPorts, 'chat'>>('readerChat');

export function useReaderSource(): ReaderPorts {
  const { chat } = useDependencyOverrides(chatKey);
  return {
    chat,
    demos: [ladders, twoSum],
    restore,
    connect,
    infer,
    generate,
    saved,
    save,
    photos,
    ...useDependencyOverrides(reader),
  };
}
