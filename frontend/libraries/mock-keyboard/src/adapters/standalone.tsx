import { createRoot, type Root } from 'react-dom/client';

import { MockKeyboard, type ScreenAnchor } from './MockKeyboard.js';

type Mounted = { show: (anchor: ScreenAnchor) => void; hide: () => void };

/** For a plain HTML page with no React of its own: mounts the keyboard into `host` and returns its show/hide. */
function mount(host: HTMLElement, onKey: (payload: string) => void): Mounted {
  const root: Root = createRoot(host);
  const render = (anchor: ScreenAnchor | null) => root.render(<MockKeyboard visible={anchor !== null} anchor={anchor} onKey={onKey} />);
  render(null);
  return { show: (anchor) => render(anchor), hide: () => render(null) };
}

(globalThis as { MockKeyboard?: unknown }).MockKeyboard = { mount };
