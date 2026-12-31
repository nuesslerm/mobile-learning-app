import type { DeviceFile } from '@lib/app-platform';
import { cryptoModule } from './deviceModules';
import { journalStore, readBytes, saveMedia } from './media';
import { Logger } from '@lib/logging';
import type { Journal, Evidence } from '../domain/journal';
import type { Connection } from '../domain/ports';

const key = (scope: string) => 'reader.v2.' + scope;
export async function saved(pair: Connection) {
  const text = await journalStore.getItem(key(pair.scope));
  if (!text) return;
  return JSON.parse(text) as Journal;
}
let writes = Promise.resolve();
export function save(pair: Connection, book: Journal) {
  writes = writes
    .then(() => journalStore.setItem(key(pair.scope), JSON.stringify(book)))
    .catch(() => {
      Logger.warn('reader.save_failed');
    });
}
export async function saveImages(scope: string, assets: DeviceFile[], label: string): Promise<Evidence[]> {
  if (!assets.length) return [];
  const { digestStringAsync, CryptoDigestAlgorithm } = await cryptoModule();
  const now = Date.now();
  return Promise.all(
    assets.map(async (asset, index) => {
      const id = await digestStringAsync(CryptoDigestAlgorithm.SHA256, await readBytes(asset.uri));
      const uri = await saveMedia(scope, id + '.jpg', asset.uri);
      return {
        id,
        uri,
        text: label + (assets.length > 1 ? ' ' + (index + 1) : ''),
        at: now + index,
        kind: 'image' as const,
      };
    })
  );
}
