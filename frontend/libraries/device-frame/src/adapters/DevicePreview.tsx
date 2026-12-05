import { useState } from 'react';

import { DEFAULT_DEVICE_PRESET } from '../core/deviceModel.js';

import { DeviceFrame } from './DeviceFrame.js';
import { DeviceSwitcher, type DeviceChoice } from './DeviceSwitcher.js';
import './shell.css';

type Props = { url: string; initial?: Partial<DeviceChoice>; switcher?: boolean; onLoad?: () => void };

/** Any URL in a device frame, with the optional switcher panel: what a page outside the harness uses. */
export function DevicePreview({ url, initial, switcher = false, onLoad }: Props) {
  const [choice, setChoice] = useState<DeviceChoice>({
    device: initial?.device ?? DEFAULT_DEVICE_PRESET,
    orientation: initial?.orientation ?? 'portrait',
    colorScheme: initial?.colorScheme ?? 'system',
  });
  return (
    <div>
      {switcher && <DeviceSwitcher value={choice} onChange={setChoice} />}
      <DeviceFrame {...choice} frame="bezel" chrome={switcher} targetUrl={url} onLoad={onLoad ?? (() => undefined)} />
    </div>
  );
}
