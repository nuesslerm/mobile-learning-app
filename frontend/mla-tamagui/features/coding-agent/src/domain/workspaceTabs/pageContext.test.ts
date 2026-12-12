import { describe, expect, it } from 'vitest';

import { summarizePageElement, withPageContext, type PageElement } from './pageContext';

const button: PageElement = { route: '/library', tag: 'button', label: 'Buy', text: 'Buy now', testId: 'buy' };

describe('page context', () => {
  it('Given a labelled button, when summarised, then the chip names its label and route', () => {
    expect(summarizePageElement(button)).toBe('button “Buy” on /library');
  });

  it('Given an element with no label or text, when summarised, then the test id or tag stands in', () => {
    expect(summarizePageElement({ route: '/', tag: 'div', testId: 'hero' })).toBe('div “hero” on /');
    expect(summarizePageElement({ route: '/', tag: 'div' })).toBe('div “div” on /');
  });

  it('Given a tapped element, when a message is sent, then the context line comes first', () => {
    expect(withPageContext('Make it blue', button)).toBe('[Page context: button “Buy” on /library (testID buy)]\nMake it blue');
  });

  it('Given no element, when a message is sent, then it is unchanged', () => {
    expect(withPageContext('Hello', null)).toBe('Hello');
  });
});
