import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { describe, expect, it } from 'vitest';

import { useOnUnmount } from '../useOnUnmount';

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });

function Holder({ name, released }: { name: string; released: string[] }) {
  useOnUnmount(() => released.push(name));
  return null;
}

describe('useOnUnmount', () => {
  it('Given a mounted component, when it renders again and then leaves, then its resource is released once, as last rendered', () => {
    const released: string[] = [];
    const root = createRoot(document.createElement('div'));
    act(() => root.render(<Holder name="first" released={released} />));
    act(() => root.render(<Holder name="second" released={released} />));
    expect(released).toEqual([]);

    act(() => root.unmount());

    expect(released).toEqual(['second']);
  });
});
