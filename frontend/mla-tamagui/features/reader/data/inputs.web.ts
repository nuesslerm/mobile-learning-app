import { InputError, type DeviceInputs } from '@lib/app-platform';
import { dataUrl } from './media.web';

export const inputs: DeviceInputs = {
  async record() {
    const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
    const close = () => stream.getTracks().forEach((track) => track.stop());
    try {
      const recorder = new MediaRecorder(stream);
      const parts: Blob[] = [];
      const done = new Promise<void>((resolve, reject) => {
        recorder.ondataavailable = ({ data }) => parts.push(data);
        recorder.onstop = () => resolve();
        recorder.onerror = () => reject(new InputError('Recording failed.'));
      });
      recorder.start();
      async function finish() {
        try {
          if (recorder.state !== 'inactive') recorder.stop();
          await done;
        } finally {
          close();
        }
      }
      return {
        async stop() {
          await finish();
          const mime = recorder.mimeType.split(';')[0] || 'audio/webm';
          const audio = new Blob(parts, { type: mime });
          if (!audio.size) throw new InputError('No audio recorded. Try again.');
          return { uri: await dataUrl(audio), mime };
        },
        cancel: finish,
      };
    } catch (error) {
      close();
      throw error;
    }
  },
  async pick(source) {
    const picker = document.createElement('input');
    picker.type = 'file';
    picker.accept = source === 'video' ? 'video/*' : 'image/*';
    picker.multiple = source === 'photos';
    if (!picker.multiple) picker.capture = 'environment';
    const files = await new Promise<File[]>((resolve) => {
      picker.onchange = () => resolve(Array.from(picker.files ?? []));
      picker.oncancel = () => resolve([]);
      picker.click();
    });
    return Promise.all(files.map(async (file) => ({ uri: await dataUrl(file), mime: file.type })));
  },
  async paste() {
    if (navigator.clipboard.read) {
      for (const item of await navigator.clipboard.read()) {
        const mime = item.types.find((type) => type.startsWith('image/'));
        if (mime) return { image: { mime, uri: await dataUrl(await item.getType(mime)) } };
        if (item.types.includes('text/plain')) return { text: await (await item.getType('text/plain')).text() };
      }
    }
    const text = await navigator.clipboard.readText();
    if (!text.trim()) throw new InputError('Copy some text or an image first.');
    return { text };
  },
};
