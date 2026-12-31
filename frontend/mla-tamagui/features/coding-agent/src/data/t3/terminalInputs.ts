import { InputError, type DeviceFile, type DeviceInputs } from '@lib/app-platform';
import type { TerminalInputs } from '../../domain/ports';

async function encoded(file: DeviceFile): Promise<string> {
  if (file.uri.startsWith('data:')) return file.uri.slice(file.uri.indexOf(',') + 1);
  const { File } = await import('expo-file-system');
  const media = new File(file.uri);
  try {
    return await media.base64();
  } finally {
    if (media.exists) media.delete();
  }
}

export function terminalInputs(inputs: DeviceInputs): TerminalInputs {
  return {
    async paste() {
      const item = await inputs.paste();
      if (!('text' in item)) throw new InputError('Copy text to the clipboard first.');
      return item.text;
    },
    async pickImage() {
      const [image] = await inputs.pick('photos');
      if (!image) return null;
      const data = await encoded(image);
      if (data.length > Math.ceil((10 * 1024 * 1024) / 3) * 4)
        throw new InputError('Choose an image smaller than 10 MB.');
      if (image.mime !== 'image/jpeg') throw new InputError('Terminal attachments require a JPEG image.');
      return data;
    },
    async record() {
      const recording = await inputs.record();
      return {
        cancel: () => recording.cancel(),
        async stop() {
          const data = await encoded(await recording.stop());
          return Uint8Array.from(atob(data), (c) => c.charCodeAt(0)).buffer;
        },
      };
    },
  };
}
