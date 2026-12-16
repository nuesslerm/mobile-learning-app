// @vitest-environment jsdom

import { describe, expect, it, vi } from 'vitest';
import { deviceLibraryCover } from '../deviceLibraryCover.web';

describe('web library cover picker', () => {
  it('Given an image file, When it is selected, Then the cover is a durable data URL', async () => {
    const click = vi.spyOn(HTMLInputElement.prototype, 'click').mockImplementation(() => {});
    try {
      const cover = deviceLibraryCover.pick();
      const input = document.querySelector<HTMLInputElement>('input[type="file"]')!;
      expect(click).toHaveBeenCalledOnce();
      expect(input.accept).toBe('image/*');
      Object.defineProperty(input, 'files', {
        value: [new File(['fixture'], 'cover.png', { type: 'image/png' })],
      });
      input.dispatchEvent(new Event('change'));

      await expect(cover).resolves.toBe('data:image/png;base64,Zml4dHVyZQ==');
      expect(input.isConnected).toBe(false);
    } finally {
      click.mockRestore();
    }
  });

  it('Given an open picker, When the chooser is cancelled, Then no cover is selected', async () => {
    const click = vi.spyOn(HTMLInputElement.prototype, 'click').mockImplementation(() => {});
    try {
      const cover = deviceLibraryCover.pick();
      const input = document.querySelector<HTMLInputElement>('input[type="file"]')!;
      input.dispatchEvent(new Event('cancel'));

      await expect(cover).resolves.toBeNull();
      expect(input.isConnected).toBe(false);
    } finally {
      click.mockRestore();
    }
  });
});
