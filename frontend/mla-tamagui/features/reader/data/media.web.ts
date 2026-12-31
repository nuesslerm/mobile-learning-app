import { Logger } from '@lib/logging';

const prefix = 'reader-media/';

async function transaction<T>(mode: IDBTransactionMode, operation: (store: IDBObjectStore) => IDBRequest<T>) {
  return new Promise<T>((resolve, reject) => {
    const open = indexedDB.open('mla.reader', 1);
    open.onupgradeneeded = () => open.result.createObjectStore('captures');
    open.onerror = () => reject(open.error);
    open.onsuccess = () => {
      const db = open.result;
      try {
        const tx = db.transaction('captures', mode);
        const request = operation(tx.objectStore('captures'));
        tx.oncomplete = () => resolve(request.result);
        tx.onabort = () => reject(tx.error ?? new Error('Reader storage failed.'));
      } catch (error) {
        Logger.withError(error).warn('reader.storage_failed');
        reject(error);
      } finally {
        db.close();
      }
    };
  });
}

export const journalStore = {
  getItem: (key: string) => transaction<string | undefined>('readonly', (store) => store.get(key)),
  async setItem(key: string, value: string) {
    await transaction('readwrite', (store) => store.put(value, key));
  },
};

export function dataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const file = new FileReader();
    file.onload = () => resolve(String(file.result));
    file.onerror = () => reject(file.error);
    file.readAsDataURL(blob);
  });
}

export async function readBytes(uri: string) {
  const data = uri.startsWith(prefix) ? await journalStore.getItem(uri) : uri;
  if (!data?.startsWith('data:') || !data.includes(';base64,')) throw new Error('Capture is missing.');
  return data.slice(data.indexOf(',') + 1);
}

export async function saveMedia(scope: string, name: string, uri: string, _move = false) {
  const id = prefix + scope + '/' + name;
  await journalStore.setItem(id, uri);
  return id;
}

export async function cacheImage(_scope: string, _source: string, image: string) {
  return image;
}

export async function discard(uri: string) {
  if (uri.startsWith(prefix)) await transaction('readwrite', (store) => store.delete(uri));
}

export function audioFormat(uri: string) {
  return /^data:audio\/(webm|wav|ogg)/i.exec(uri)?.[1]?.toLowerCase()
    ?? /\.(wav|webm|mp3|ogg|flac|m4a)$/i.exec(uri)?.[1]?.toLowerCase()
    ?? (uri.startsWith('data:audio/mpeg') ? 'mp3' : 'm4a');
}
