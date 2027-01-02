// @vitest-environment jsdom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import Formula from '../Formula';

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it('Given a narrow History row, when the equation wraps, then every term remains in order', () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  // jsdom creates MathML elements without the browser's style property.
  const create = document.createElementNS.bind(document);
  vi.spyOn(document, 'createElementNS').mockImplementation((namespace, name) => {
    const node = create(namespace, name);
    if (!('style' in node)) Object.defineProperty(node, 'style', { value: {} });
    return node;
  });
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
    }
  );
  vi.spyOn(Element.prototype, 'clientWidth', 'get').mockReturnValue(200);
  vi.spyOn(Element.prototype, 'scrollWidth', 'get').mockImplementation(function (this: Element) {
    return this.querySelectorAll('math').length > 1 ? 200 : 400;
  });
  const container = document.createElement('div');
  const root = createRoot(container);
  try {
    act(() =>
      root.render(
        <Formula
          expression={String.raw`dp[j+1]=dp[j]\land\text{dictionary word }s[j:j+1]\text{ exists}`}
          fallback="unrendered"
          compact
        />
      )
    );
    const lines = [...container.querySelectorAll('math')];
    expect(lines.length).toBeGreaterThan(1);
    expect(
      lines
        .map((line) => line.textContent)
        .join('')
        .replace(/\s/g, '')
    ).toBe('dp[j+1]=dp[j]∧dictionarywords[j:j+1]exists');
  } finally {
    act(() => root.unmount());
  }
});

it('Given untrusted terms when rendering native math then fractions stay typeset and markup stays inert', async () => {
  const { mathDocument } = await import('../mathDocument');
  const html = mathDocument({
    expression: String.raw`\frac{3}{2}`,
    fallback: '3/2',
    symbols: [{ expression: 'x', meaning: '<img src=x onerror=alert(1)>', label: 'x' }],
  });
  const page = new DOMParser().parseFromString(html, 'text/html');
  expect(page.querySelector('mfrac')?.textContent).toBe('32');
  expect(page.querySelector('section')?.textContent).toContain('<img');
  expect(page.querySelector('img,script')).toBeNull();
});

it('Given a narrow native History row, when wrapping Word Break then every right-hand side remains', async () => {
  const { runInNewContext } = await import('node:vm');
  const { mathDocument, measureMath } = await import('../mathDocument');
  const page = new DOMParser().parseFromString(
    mathDocument({
      expression: String.raw`dp[0]=\mathrm{true},\qquad dp[i]=\bigvee_{0\le j<i}\left(dp[j]\land\left(s[j:i]\in wordDict\right)\right)`,
      fallback: 'unrendered',
      compact: true,
    }),
    'text/html'
  );
  const host = page.querySelector('span')!;
  Object.defineProperties(host, {
    clientWidth: { value: 300 },
    scrollWidth: { get: () => (host.querySelectorAll('math').length === 1 ? 440 : 300) },
  });
  runInNewContext(measureMath, {
    document: page,
    window: { ReactNativeWebView: { postMessage: vi.fn() } },
    ResizeObserver: class {
      observe() {}
    },
  });
  const lines = [...host.querySelectorAll('math')];
  expect(lines.map((line) => line.textContent).join('').replace(/\s/g, '')).toBe(
    'dp[0]=true,dp[i]=⋁0≤j<i(dp[j]∧(s[j:i]∈wordDict))'
  );
});

it('Given a full-width equation, when showing its key then only the symbols render again', async () => {
  const { mathDocument } = await import('../mathDocument');
  const html = mathDocument({
    expression: 'x=1',
    fallback: 'x = 1',
    symbols: [{ expression: 'x', meaning: 'index', label: 'x' }],
    termsOnly: true,
  });
  const page = new DOMParser().parseFromString(html, 'text/html');
  expect(page.querySelector('header')).toBeNull();
  expect(page.querySelector('section')?.textContent).toContain('index');
});
