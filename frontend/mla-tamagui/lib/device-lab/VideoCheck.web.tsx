import type { DeviceInputs } from '@lib/app-platform';
import { Logger } from '@lib/logging';
import { useState } from 'react';

export function VideoCheck({ inputs }: { inputs: DeviceInputs }) {
  const [uri, setUri] = useState('');
  const [status, setStatus] = useState('Ready');
  if (new URL(window.location.href).searchParams.get('deviceVideo') !== '1') return null;

  async function pick() {
    setStatus('Loading');
    try {
      const [video] = await inputs.pick('video');
      if (!video) throw new Error('No video selected.');
      setUri(video.uri);
    } catch (error) {
      Logger.withError(error).warn('device_lab.video_failed');
      setStatus(error instanceof Error ? error.message : 'Camera video unavailable.');
    }
  }

  return (
    <div style={{ position: 'absolute', inset: 0, display: 'grid', placeItems: 'center', background: '#132139', color: 'white' }}>
      <button disabled={status === 'Loading'} onClick={() => void pick()}>Check camera video</button>
      {uri && <video src={uri} muted autoPlay playsInline controls style={{ maxWidth: '90%', maxHeight: '60vh' }}
        onError={() => setStatus('Video decode failed.')}
        onEnded={({ currentTarget }) => setStatus('Played ' + currentTarget.videoWidth + ' × ' + currentTarget.videoHeight)} />}
      <output>{status}</output>
    </div>
  );
}
