// @vitest-environment jsdom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it } from 'vitest';

import { TamaguiProvider } from '../core/primitives';
import { tamaguiConfig } from '../core/theme/tamagui.config';
import { Text } from './text';

it('Given text with a numeric line height, When rendered, Then its visible line height uses points rather than a font-size multiplier', () => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  try {
    act(() => root.render(
      <TamaguiProvider config={tamaguiConfig} defaultTheme="light">
        <Text testID="line-height" lineHeight={20}>Readable text</Text>
      </TamaguiProvider>
    ));
    const text = container.querySelector('[data-testid="line-height"]');
    expect(text?.textContent).toBe('Readable text');
    expect(getComputedStyle(text as Element).lineHeight).toBe('20px');
  } finally {
    act(() => root.unmount());
    container.remove();
  }
});
