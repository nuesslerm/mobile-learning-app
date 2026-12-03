import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { describe, expect, it } from 'vitest';

import { useLifetime } from '../useLifetime';

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });

function Holder({ name, log }: { name: string; log: string[] }) {
  useLifetime(() => {
    log.push(`took ${name}`);
    return () => log.push(`gave back ${name}`);
  });
  return null;
}

describe('useLifetime', () => {
  it('Given a component that appears, renders again with another prop and leaves, then its resource is taken once and given back once', () => {
    const log: string[] = [];
    const root = createRoot(document.createElement('div'));
    act(() => root.render(<Holder name="first" log={log} />));
    act(() => root.render(<Holder name="second" log={log} />));
    expect(log).toEqual(['took first']);

    act(() => root.unmount());

    expect(log).toEqual(['took first', 'gave back first']);
  });
});
