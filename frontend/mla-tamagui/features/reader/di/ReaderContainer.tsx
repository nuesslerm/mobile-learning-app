import { overrideKey, useDependencyOverrides } from '@lib/app-di';
import { InputError, type DeviceInputs } from '@lib/app-platform';
import { tracedPort } from '@lib/tracing';
import { bindUseCases } from '@lib/use-case';
import { useMemo, type ReactNode } from 'react';
import { Platform } from 'react-native';

import { pasteboard } from '../data/deviceModules';
import { ladders } from '../data/examples';
import { inputs } from '../data/inputs';
import { saved, save, saveImages } from '../data/library';
import { preferences } from '../data/preferences';
import { openProblems } from '../data/problems';
import { restore, connect, connectionUrl, infer, generate } from '../data/rca';
import { twoSum } from '../data/twoSum';
import type { ReaderPorts } from '../domain/ports';
import { readerHandlers, ReaderProvider, type Reader } from '../state/useCases';

const reader = overrideKey<ReaderPorts>('reader');
const chatKey = overrideKey<Pick<ReaderPorts, 'chat'>>('readerChat');

const library = tracedPort({ saved, save }, 'reader_library');

function createPorts(overrides: Partial<ReaderPorts>, chat: ReaderPorts['chat'], device: DeviceInputs | undefined): ReaderPorts {
  const media = device ?? inputs;
  async function clipboard() {
    const value = await media.paste();
    if ('text' in value) return value.text;
    throw new InputError('Copy text to connect to RCA.');
  }
  return {
    defaultServer: Platform.OS === 'ios' ? process.env.EXPO_PUBLIC_READER_URL : undefined,
    openProblems: overrides.generate || overrides.infer || overrides.connect ? undefined : openProblems,
    chat,
    demos: [ladders, twoSum],
    restore,
    connect,
    infer,
    generate,
    saved: library.saved,
    save: library.save,
    preferences: tracedPort(preferences, 'reader_preferences'),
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
    pasteButton: !device && Platform.OS === 'ios',
    copyText: async (text) => (await pasteboard()).setStringAsync(text),
    clipboard: async (kind, pasted) => {
      const value = pasted ?? (await clipboard());
      if (kind !== 'address' || !value.trim()) return value;
      const [address, invite, ...rest] = value.trim().split(/\s+/);
      if (rest.length) throw new InputError('Copy just the RCA address and invitation.');
      const url = connectionUrl(address);
      return invite ? url + '\n' + invite : url;
    },
    ...overrides,
  };
}

export function ReaderContainer({ children }: { children: ReactNode }) {
  const { chat } = useDependencyOverrides(chatKey);
  const overrides = useDependencyOverrides(reader);
  const { inputs: device } = useDependencyOverrides<{ inputs: DeviceInputs }>('deviceInputs');
  const value = useMemo((): Reader => {
    const ports = createPorts(overrides, chat, device);
    return {
      run: bindUseCases(readerHandlers, ports),
      demos: ports.demos,
      chat: ports.chat,
      pasteButton: ports.pasteButton,
      followsProblems: !!ports.openProblems,
      defaultServer: ports.defaultServer,
    };
  }, [overrides, chat, device]);
  return <ReaderProvider value={value}>{children}</ReaderProvider>;
}
