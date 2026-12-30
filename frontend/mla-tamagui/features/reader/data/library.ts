import { fileSystem, photoPicker, cryptoModule, pasteboard } from './deviceModules';
import AsyncStorage from '@react-native-async-storage/async-storage';
import { Logger } from '@lib/logging';
import type { Journal, Evidence } from '../domain/journal';
import type { Connection } from '../domain/ports';

const key = (scope: string) => 'reader.v2.' + scope;
export async function saved(pair: Connection) {
  const text = await AsyncStorage.getItem(key(pair.scope));
  if (!text) return;
  return JSON.parse(text) as Journal;
}
let writes = Promise.resolve();
export function save(pair: Connection, book: Journal) {
  writes = writes
    .then(() => AsyncStorage.setItem(key(pair.scope), JSON.stringify(book)))
    .catch(() => {
      Logger.warn('reader.save_failed');
    });
}
export async function clipboard() {
  const { getStringAsync } = await pasteboard();
  return getStringAsync();
}
export async function photos(scope: string): Promise<Evidence[]> {
  const picker = await photoPicker();
  const result = await picker.launchImageLibraryAsync({
    mediaTypes: ['images'],
    allowsMultipleSelection: true,
    orderedSelection: true,
    quality: 0.82,
  });
  if (result.canceled) return [];
  const { File, Paths, Directory } = await fileSystem();
  const { digestStringAsync, CryptoDigestAlgorithm } = await cryptoModule();
  const folder = new Directory(Paths.document, 'reader', scope);
  folder.create({ intermediates: true, idempotent: true });
  const now = Date.now();
  return Promise.all(
    result.assets.map(async (asset, index) => {
      const file = new File(asset.uri);
      const id = await digestStringAsync(CryptoDigestAlgorithm.SHA256, await file.base64());
      const target = new File(folder, id + '.jpg');
      if (!target.exists) await file.copy(target);
      return {
        id,
        uri: target.uri,
        text: 'Screenshot ' + (index + 1),
        at: now + index,
        kind: 'image' as const,
      };
    })
  );
}
