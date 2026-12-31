import { Platform } from 'react-native';
import { openProblems } from '../data/problems';
import { overrideKey, useDependencyOverrides } from '@lib/app-di';
import { twoSum } from '../data/twoSum';
import { restore, connect, connectionUrl, infer, generate } from '../data/rca';
import { saved, save, saveImages } from '../data/library';
import { inputs } from '../data/inputs';
import { InputError, type DeviceInputs } from '@lib/app-platform';
import { ladders } from '../data/examples';
import type { ReaderPorts } from '../domain/ports';

const reader = overrideKey<ReaderPorts>('reader');
const chatKey = overrideKey<Pick<ReaderPorts, 'chat'>>('readerChat');

export function useReaderSource(): ReaderPorts {
  const { chat } = useDependencyOverrides(chatKey);
  const overrides = useDependencyOverrides(reader);
  const device = useDependencyOverrides<{ inputs: DeviceInputs }>('deviceInputs');
  const media = device.inputs ?? inputs;
  async function clipboard() {
    const value = await media.paste();
    if ('text' in value) return value.text;
    throw new InputError('Copy text to connect to RCA.');
  }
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
    photos: async (scope, source = 'photos') =>
      saveImages(scope, await media.pick(source), source === 'photos' ? 'Photo' : 'Camera'),
    pasteSource: async (scope) => {
      const value = overrides.clipboard ? { text: await overrides.clipboard('text') } : await media.paste();
      if ('image' in value) return saveImages(scope, [value.image], 'Clipboard image');
      if (!value.text.trim()) throw new InputError('Copy some text or an image first.');
      const at = Date.now();
      return [{ id: 'text-' + at, kind: 'chat', at, text: value.text.trim() }];
    },
    record: media.record,
    pasteButton: !device.inputs && Platform.OS === 'ios',
    clipboard: async (kind, pasted) => {
      const value = pasted ?? (await clipboard());
      return kind === 'address' && value.trim() ? connectionUrl(value.trim()) : value;
    },
    ...overrides,
  };
}
