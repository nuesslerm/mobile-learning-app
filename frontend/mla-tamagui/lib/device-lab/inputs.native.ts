import { InputError, type DeviceFile, type DeviceInputs, type DeviceRecording } from '@lib/app-platform';
import { Logger } from '@lib/logging';
import { tracedFetchInternal } from '@lib/tracing';
import { pace } from '@lib/waits';
import { createAudioPlayer } from 'expo-audio';
import { File, Paths } from 'expo-file-system';
import { Image } from 'react-native';
import { z } from 'zod';

const marker = '__device_inputs_v1__';
const file = z.object({ mime: z.string(), data: z.string() });
const receipt = z.object({
  item: z.object({ id: z.string().regex(/^[a-f0-9]{32}$/) }),
  input: z.object({
    files: z.array(file),
    text: z.string().nullable(),
    error: z.string().nullable(),
    delayMs: z.number(),
    speed: z.number(),
  }),
});
const failures: Record<string, string> = {
  denied: 'Permission denied. Check device access and try again.',
  unavailable: 'Device unavailable. Try again.',
  cancelled: 'Capture cancelled.',
  empty: 'The input was empty. Try again.',
  corrupt: 'Could not read the media. Try again.',
};
const extensions: Record<string, string> = {
  'audio/mp4': 'm4a', 'audio/wav': 'wav', 'audio/mpeg': 'mp3', 'audio/webm': 'webm',
  'image/png': 'png', 'image/jpeg': 'jpg', 'image/webp': 'webp',
  'video/mp4': 'mp4', 'video/webm': 'webm',
};

type Outcome = 'finished' | 'cancelled' | 'failed';
type Finish = (outcome: Outcome) => Promise<void>;
type Media = z.infer<typeof file>;

async function materialize(id: string, media: Media): Promise<DeviceFile> {
  const ext = extensions[media.mime];
  if (!ext || !media.data) throw new InputError(failures.empty);
  const target = new File(Paths.cache, id + '.' + ext);
  await target.write(media.data, { encoding: 'base64' });
  if (media.mime.startsWith('image/')) {
    const { width, height } = await Image.getSize(target.uri);
    if (!(width > 0 && height > 0)) throw new InputError(failures.corrupt);
  }
  return { uri: target.uri, mime: media.mime };
}

function play(clip: DeviceFile, speed: number, finish: Finish): DeviceRecording {
  const player = createAudioPlayer(clip.uri, { updateInterval: 80 });
  player.muted = true;
  let outcome: Outcome | undefined;
  let result: Promise<void> | undefined;
  function end(status: Outcome) {
    if (result) return result;
    outcome = status;
    clearTimeout(deadline);
    listener.remove();
    player.remove();
    result = finish(status);
    return result;
  }
  function report(status: Outcome) {
    void end(status).catch((error) => Logger.withError(error).warn('device_lab.receipt_failed'));
  }
  const deadline = setTimeout(() => report('failed'), 120000);
  const listener = player.addListener('playbackStatusUpdate', (event) => {
    if (event.didJustFinish) report('finished');
    else if (event.playbackState === 'failed' || event.playbackState === 'error') report('failed');
  });
  player.setPlaybackRate(speed);
  player.play();
  return {
    stop: async () => {
      await end('failed');
      if (outcome !== 'finished') throw new InputError('Audio incomplete. Record the full clip again.');
      return clip;
    },
    cancel: async () => {
      await end('cancelled');
      const target = new File(clip.uri);
      if (target.exists) target.delete();
    },
  };
}

export async function connectInputs(link: string): Promise<DeviceInputs | undefined> {
  if (!/[?&]wfInput(?:=|&|$)/.test(link)) return;
  const launch = /[?&]wfInput=(\d{1,5})\.([a-f0-9]{32})\.([a-f0-9]{32})(?:[&#]|$)/.exec(link);
  if (!launch) throw new InputError('Invalid input session.');
  const [, port, session, code] = launch;
  const base = 'http://127.0.0.1:' + port + '/v1/';
  async function send(op: string, token: string, body: object) {
    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 8000);
    try {
      const response = await tracedFetchInternal(base + op, {
        method: 'POST',
        signal: controller.signal,
        headers: { Authorization: 'Bearer ' + token, 'Content-Type': 'application/json' },
        body: JSON.stringify({ ...body, session }),
      });
      if (response.status === 401) throw new InputError('Device input session expired. Relaunch the test.');
      if (response.status === 409) throw new InputError('Missing device input for ' + ('source' in body ? String(body.source) : 'capture') + '.');
      if (!response.ok) throw new InputError('Device input request failed.');
      return await response.json();
    } catch (error) {
      if (error instanceof InputError) throw error;
      Logger.warn('device_lab.unreachable');
      throw new InputError('Device input service unreachable. Check the test session.');
    } finally {
      clearTimeout(timeout);
    }
  }
  const { token } = z.object({ token: z.string().min(1) }).parse(await send('pair', code, {}));
  Logger.info('device_lab.inputs_paired', { version: marker });
  async function take<T>(source: string, deliver: (files: DeviceFile[], input: z.infer<typeof receipt>['input'], finish: Finish) => Promise<T>) {
    const { input, item } = receipt.parse(await send('take', token, { source }));
    const finish = async (outcome: Outcome) => {
      await send('finish', token, { id: item.id, outcome });
    };
    if (input.delayMs) await pace('requested device input delivery delay', input.delayMs);
    if (input.error) {
      await finish(input.error === 'cancelled' ? 'cancelled' : 'failed');
      throw new InputError(failures[input.error] ?? 'Capture failed.');
    }
    try {
      const files = await Promise.all(input.files.map((media, i) => materialize(item.id + '-' + i, media)));
      const value = await deliver(files, input, finish);
      if (source !== 'microphone') await finish('finished');
      return value;
    } catch (error) {
      await finish('failed');
      throw error instanceof InputError ? error : new InputError(failures.corrupt);
    }
  }
  return {
    record: () => take('microphone', async ([clip], input, finish) => play(clip, input.speed, finish)),
    pick: (source) => take(source, async (files) => files),
    paste: () => take('clipboard', async ([image], { text }) => {
      if (image) return { image };
      if (!text?.trim()) throw new InputError(failures.empty);
      return { text };
    }),
  };
}
