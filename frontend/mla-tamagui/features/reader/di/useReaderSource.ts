import { overrideKey, useDependencyOverrides } from '@lib/app-di';

import { wordLadder } from '../data/wordLadder';
import type { ReaderSource } from '../domain/answer';

const reader = overrideKey<{ source: ReaderSource }>('reader');

export function useReaderSource(): ReaderSource {
  return useDependencyOverrides(reader).source ?? wordLadder;
}
