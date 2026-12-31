import { InputError, type DeviceFile, type DeviceRecording } from '@lib/app-platform';
import { Logger } from '@lib/logging';
import type { Finish, Media, Outcome } from './types';
import { createAudioPlayer } from 'expo-audio';
import { File, Paths } from 'expo-file-system';
import { Image } from 'react-native';

const extensions: Record<string, string> = {
  'audio/mp4': 'm4a', 'audio/wav': 'wav', 'audio/mpeg': 'mp3', 'audio/webm': 'webm',
  'image/png': 'png', 'image/jpeg': 'jpg', 'image/webp': 'webp',
  'video/mp4': 'mp4', 'video/webm': 'webm',
};

export async function materialize(id: string, media: Media): Promise<DeviceFile> {
  const ext = extensions[media.mime];
  if (!ext || !media.data) throw new InputError('The input was empty. Try again.');
  const target = new File(Paths.cache, id + '.' + ext);
  await target.write(media.data, { encoding: 'base64' });
  if (media.mime.startsWith('image/')) {
    const { width, height } = await Image.getSize(target.uri);
    if (!(width > 0 && height > 0)) throw new InputError('Could not read the media. Try again.');
  }
  return { uri: target.uri, mime: media.mime };
}

export function play(clip: DeviceFile, speed: number, finish: Finish): DeviceRecording {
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
