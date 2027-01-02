// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { DeviceFrame } from '../DeviceFrame.js';
import { getDeviceSpecById, resolveOrientedSafeArea } from '../../core/deviceModel.js';
import { DevicePreview } from '../DevicePreview.js';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let host: HTMLDivElement;
let root: Root;

describe('a device preview', () => {
  beforeEach(() => {
    host = document.createElement('div');
    document.body.appendChild(host);
    root = createRoot(host);
  });
  afterEach(() => {
    act(() => root.unmount());
    host.remove();
  });

  it('given a URL and no switcher, when rendered, then the page sits in an iframe inside the device frame and no panel shows', () => {
    act(() => root.render(<DevicePreview url="http://localhost:3002/" />));

    expect(host.querySelector('iframe[title="App Frame"]')?.getAttribute('src')).toBe('http://localhost:3002/');
    expect(host.querySelector('[data-testid="mcp-switcher"]')).toBeNull();
  });

  it('given the switcher, when another device is picked, then the frame caption names that device', () => {
    act(() => root.render(<DevicePreview url="http://localhost:3002/" switcher />));
    const select = host.querySelector<HTMLSelectElement>('select[aria-label="Device"]');
    const other = [...(select?.options ?? [])].find((o) => o.value !== select?.value);

    act(() => {
      select!.value = other!.value;
      select!.dispatchEvent(new Event('change', { bubbles: true }));
    });

    expect(host.querySelector('[data-testid="mcp-caption"]')?.textContent).toContain(other!.textContent);
  });
});

it('Given a landscape iPhone 14 Pro, when the status bar hides, then the island stays over the screen and content clears both ends', () => {
  const page = document.createElement('div');
  const app = createRoot(page);
  act(() => app.render(<DeviceFrame device="iphone-14-pro" orientation="landscape" frame="screen"
    chrome colorScheme="system" targetUrl="about:blank" onLoad={() => undefined} />));
  expect(page.querySelector('.mcp-statusbar')).toBeNull();
  expect(page.querySelectorAll('.mcp-statusbar-island')).toHaveLength(1);
  expect(page.querySelector('.mcp-home-indicator')).not.toBeNull();
  expect(resolveOrientedSafeArea(getDeviceSpecById('iphone-14-pro'), 'landscape'))
    .toEqual({ left: 59, right: 59, top: 0, bottom: 21 });
  act(() => app.unmount());
});
