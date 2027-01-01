import { isTraced } from '@lib/tracing';
import { describe, expect, it } from 'vitest';

import { createDefaultPorts } from '../CodingAgentContainer';

/** A port is a data-layer call unless it is here with the reason it is not; every other one must come out of `tracedPort`. */
const NOT_DATA: Record<string, string> = {
  imageActionsFor: 'a function that picks the platform image actions',
  copyMessage: 'clipboard',
  pairingCamera: 'device camera',
  terminalInputs: 'clipboard, photo library and microphone',
  appUpdate: 'Expo Updates native module',
  appInfo: 'Expo Constants, read-only',
  externalLinks: 'the OS link opener',
};

describe('the data ports of the coding-agent composition root', () => {
  it('given the default ports, when they are built, then every data port is traced', () => {
    const bare = Object.entries(createDefaultPorts())
      .filter(([name, port]) => port !== undefined && !(name in NOT_DATA) && !isTraced(port))
      .map(([name]) => name);

    expect(bare).toEqual([]);
  });
});
