import { overrideKey, useDependencyOverrides } from '@lib/app-di';
import { wordLadder } from '../data/wordLadder';
import { restore, connect, infer, generate } from '../data/rca';
import { saved, save, photos } from '../data/library';
import { followup } from '../data/examples';
import type { ReaderPorts } from '../domain/ports';

const reader = overrideKey<ReaderPorts>('reader');
const chatKey = overrideKey<Pick<ReaderPorts, 'chat'>>('readerChat');

export function useReaderSource(): ReaderPorts {
  const { chat } = useDependencyOverrides(chatKey);
  return {
    chat,
    source: wordLadder,
    restore,
    connect,
    infer,
    generate,
    saved,
    save,
    photos,
    followup,
    ...useDependencyOverrides(reader),
  };
}
