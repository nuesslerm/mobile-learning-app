import { InputError, type DeviceFile, type DeviceRecording } from '@lib/app-platform';
import { Logger } from '@lib/logging';
import type { Finish, Media, Outcome } from './types';

export async function materialize(_id: string, media: Media): Promise<DeviceFile> {
  if (!media.data || !/^(audio|image|video)\/[\w.+-]+$/.test(media.mime))
    throw new InputError('The input was empty. Try again.');
  const uri = 'data:' + media.mime + ';base64,' + media.data;
  if (media.mime.startsWith('image/')) {
    const image = new Image();
    image.src = uri;
    await image.decode();
  }
  return { uri, mime: media.mime };
}

export function play(clip: DeviceFile, speed: number, finish: Finish): DeviceRecording {
  const player = new Audio();
  player.muted = true;
  let outcome: Outcome | undefined;
  let result: Promise<void> | undefined;
  function end(status: Outcome) {
    if (result) return result;
    outcome = status;
    clearTimeout(deadline);
    player.onended = player.onerror = null;
    player.pause();
    player.removeAttribute('src');
    result = finish(status);
    return result;
  }
  function report(status: Outcome) {
    void end(status).catch((error) => Logger.withError(error).warn('device_lab.receipt_failed'));
  }
  const deadline = setTimeout(() => report('failed'), 120000);
  player.onended = () => report('finished');
  player.onerror = () => report('failed');
  player.src = clip.uri;
  player.playbackRate = speed;
  void player.play().catch((error) => {
    if (outcome) return;
    Logger.withError(error).warn('device_lab.audio_failed');
    report('failed');
  });
  return {
    stop: async () => {
      await end('failed');
      if (outcome !== 'finished') throw new InputError('Audio incomplete. Record the full clip again.');
      return clip;
    },
    cancel: () => end('cancelled'),
  };
}
