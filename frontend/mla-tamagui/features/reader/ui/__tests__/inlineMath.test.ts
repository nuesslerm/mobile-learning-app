import { expect, it } from 'vitest';
import { inlineMath } from '../inlineMath';

it('Given one-line formulas, when rendering on a phone, then native text includes the operators and variable styling', () => {
  const mod = inlineMath(String.raw`x \bmod 2 = 0`);
  expect(mod?.map((t) => t.text).join('')).toBe('x mod 2 = 0');
  expect(mod?.[0]).toEqual({ text: 'x', italic: true });
  const result = inlineMath(String.raw`8 \Rightarrow \text{index }3`);
  expect(result?.map((t) => t.text).join('').replace(/\s/g, ' ')).toBe('8 ⇒ index 3');
});

it('Given stacked notation, when selecting a renderer, then no fraction, power or limit is flattened', () => {
  for (const expression of [String.raw`\frac{x}{y}`, 'x^2', String.raw`\sum_{i=1}^n a_i`]) {
    expect(inlineMath(expression)).toBeUndefined();
  }
});
