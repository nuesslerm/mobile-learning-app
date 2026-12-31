export { default as journalStore } from '@react-native-async-storage/async-storage';
import { fileSystem } from './deviceModules';

export async function readBytes(uri: string) {
  const { File } = await fileSystem();
  return new File(uri).base64();
}

async function destination(scope: string, name: string) {
  const { File, Paths, Directory } = await fileSystem();
  const folder = new Directory(Paths.document, 'reader', scope);
  folder.create({ intermediates: true, idempotent: true });
  return new File(folder, name);
}

export async function saveMedia(scope: string, name: string, uri: string, move = false) {
  const { File } = await fileSystem();
  const target = await destination(scope, name);
  if (move) await new File(uri).move(target);
  else if (!target.exists) await new File(uri).copy(target);
  return target.uri;
}

export async function cacheImage(scope: string, source: string, image: string) {
  const file = await destination(scope, source + '.jpg');
  if (!file.exists) await file.write(image.slice(image.indexOf(',') + 1), { encoding: 'base64' });
  return file.uri;
}

export async function discard(uri: string) {
  const { File } = await fileSystem();
  const file = new File(uri);
  if (file.exists) file.delete();
}

export function audioFormat(uri: string) {
  return /\.(wav|webm|mp3|ogg|flac|m4a)$/i.exec(uri)?.[1]?.toLowerCase() ?? 'm4a';
}
