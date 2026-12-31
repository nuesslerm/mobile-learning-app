import { expect, it } from 'vitest';
import { cues, notation, illustration } from '../presentation';
import { parseStream } from '../problems';

it('Given a long flight problem, when folded, then show the goal, the single coupon and the rounding rule', () => {
  const question = String.raw`- Lowest cost A → B
- One discount coupon
- \(\lfloor x/2 \rfloor\)

Find a minimum-price flight route from A to B. You have one discount coupon, using which you can halve the price of any single flight during the route. However, you can only use the coupon once.

When you use the discount coupon for a flight whose price is \(x\), its price becomes \(\lfloor x/2 \rfloor\) (it is rounded down to an integer).
The first input line has two integers.`;
  expect(cues(question)).toEqual([
    'Lowest cost A → B',
    'One discount coupon',
    '⌊x/2⌋',
  ]);
});

it('Given a streamed solution, when typesetting prose, then keep program operators and indices intact', () => {
  const text = parseStream(String.raw`## Answer
**Choose** \(i \ne j\), \(0 \le i < 10^5\), price $\lfloor \frac{x}{2} \rfloor$.
## Code
~~~python
print(a[i] ** 2)
~~~`);
  expect(text.explanation?.answer).toBe(
    'Choose i ≠ j, 0 ≤ i < 10⁵, price ⌊x/2⌋.'
  );
  expect(text.code?.[0].lines).toEqual(['print(a[i] ** 2)']);
  expect(notation('f(x) = $x_{10} + \\sqrt{n}$')).toBe('f(x) = x₁₀ + √(n)');
  expect(notation('Cost $3 or $5. a[i] * a[j]')).toBe(
    'Cost $3 or $5. a[i] * a[j]'
  );
});

it('Given branching Mermaid with a shared node, when complete, then show directed paths with their labels', () => {
  expect(
    illustration(
      'Trace\n~~~mermaid\nflowchart LR\nA[Start] --> B[Left] --> D[End]; A --> C[Right] --> D\n~~~\nDone'
    )
  ).toEqual([
    'Trace',
    [
      ['Start', 'Left', 'End'],
      ['Start', 'Right', 'End'],
    ],
    'Done',
  ]);
  expect(illustration('Trace\n~~~mermaid\ngraph LR\na--')).toEqual(['Trace']);
  expect(
    illustration('~~~mermaid\ngraph TD\nno arrow!\n~~~\nFallback')
  ).toEqual(['Fallback']);
});

it('Given a worked example with fenced input, when streamed, then only its data is visible', () => {
  const part = parseStream('## Answer\nSum\n## Example\nInput:\n~~~text\n3 4\n1 2 3\n~~~\nOutput: 6');
  expect(part.explanation?.examples).toEqual(['Input:\n3 4\n1 2 3\nOutput: 6']);
});
