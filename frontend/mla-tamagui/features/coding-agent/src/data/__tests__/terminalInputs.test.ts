import type { DeviceInputs } from '@lib/app-platform';
import { expect, it } from 'vitest';
import { terminalInputs } from '../t3/terminalInputs';

const inputs: DeviceInputs = {
  pick: async () => [{ uri: 'data:image/jpeg;base64,/9j/2Q==', mime: 'image/jpeg' }],
  record: async () => ({
    stop: async () => ({ uri: 'data:audio/wav;base64,UklGRgD/', mime: 'audio/wav' }),
    cancel: async () => {},
  }),
  paste: async () => ({ text: ' git status ' }),
};

it('preserves terminal image bytes, dictation bytes and clipboard whitespace', async () => {
  // Given the same media interface as Reader
  const terminal = terminalInputs(inputs);
  // When the user attaches an image, dictates and pastes
  const image = await terminal.pickImage();
  const audio = await (await terminal.record()).stop();
  const paste = await terminal.paste();
  // Then the terminal receives its normal transport formats
  expect(image).toBe('/9j/2Q==');
  expect(new Uint8Array(audio)).toEqual(Uint8Array.of(82, 73, 70, 70, 0, 255));
  expect(paste).toBe(' git status ');
});

it('rejects incompatible media instead of inserting a file as text', async () => {
  // Given a PNG in the clipboard and photo library
  const image = { uri: 'data:image/png;base64,iVBORw==', mime: 'image/png' };
  const terminal = terminalInputs({ ...inputs, pick: async () => [image], paste: async () => ({ image }) });
  // When the user tries to paste or attach it
  // Then both actions explain the supported input
  await expect(terminal.paste()).rejects.toThrow('Copy text');
  await expect(terminal.pickImage()).rejects.toThrow('JPEG');
});
