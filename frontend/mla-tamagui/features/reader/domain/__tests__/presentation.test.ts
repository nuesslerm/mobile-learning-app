import { expect, it } from 'vitest';
import { cues, nestingExample, notation, illustration, labelledPath, sourcePreview } from '../presentation';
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

it('Given indexed distances and a discount, when reading the formula, then symbols are typeset without changing Python identifiers', () => {
  const view = parseStream(String.raw`## Answer
\(\min(d_1[a]+\lfloor\frac{c}{2}\rfloor+d_{n}[b])\)
## Code
~~~python
def solve():
  for a, b, c in flights:
    print(d_n[b] + c // 2)
~~~`);
  expect(view.explanation?.answer).toBe('min(d₁[a] + ⌊c/2⌋ + dₙ[b])');
  expect(view.code?.[0].lines[2]).toBe('    print(d_n[b] + c // 2)');
});

it('Given display math from the model, when sizing delimiters, then the Reader shows only the equation', () => {
  expect(notation(String.raw`$\displaystyle \min\bigl(dist[n][0],dist[n][1]\bigr)$`)).toBe(
    'min(dist[n][0], dist[n][1])'
  );
});

it('Given two bare example blocks, when both close, then identify the input and result without duplicating labels', () => {
  const view = parseStream('## Answer\nFind a route\n## Example\n~~~text\n3 4\n1 2 3\n~~~\n\n~~~text\n2\n~~~');
  expect(view.explanation?.examples).toEqual(['Input: 3 4\n1 2 3\n\nOutput: 2']);
});

it('Given single-token TeX fractions and a set of edges, when typeset, then each symbol and scope is readable', () => {
  expect(notation(String.raw`$$\min_{(u,v,c)} d_1[u]+\left\lfloor\frac c2\right\rfloor+d_n[v]$$`)).toBe(
    'min over (u, v, c) d₁[u] + ⌊c/2⌋ + dₙ[v]'
  );
});

it('Given a domain expressed in words, when showing an extremum, then introduce the domain explicitly', () => {
  expect(notation(String.raw`$time = \max_{\text{fresh orange}} distance$`)).toBe('time = max over fresh orange distance');
});

it('Given a desktop task, When previewing its text, Then show the task once and keep the original blocks', () => {
  const blocks = [
    { role: 'AXImage', text: 'https://example.org/' },
    { role: 'AXStaticText', text: 'Login' },
    { role: 'AXStaticText', text: '\uF042' },
    { role: 'AXHeading', text: 'Problem Set' },
    { role: 'AXStaticText', text: 'Problem Set' },
    { role: 'AXHeading', text: 'Flight Discount' },
    { role: 'AXStaticText', text: 'Flight Discount' },
    { role: 'AXStaticText', text: 'TASK' },
    { role: 'AXHeading', text: 'Input' },
  ];
  const original = JSON.stringify(blocks);
  expect(sourcePreview(blocks)).toBe('Flight Discount');
  expect(JSON.stringify(blocks)).toBe(original);
});

it('Given editor controls, When there is no heading, Then preview usable text or leave the label alone', () => {
  const controls = [
    { role: 'AXStaticText', text: 'Sign in to continue' },
    { role: 'AXStaticText', text: 'Anmelden' },
    { role: 'AXTextField', text: 'Search for commands' },
  ];
  expect(sourcePreview(controls)).toBe('');
  expect(sourcePreview([...controls, { role: 'AXStaticText', text: 'Design\n  notes for workers' }])).toBe(
    'Design notes for workers'
  );
});

it('Given a discount step, When shown as text, Then show the change and floor symbols', () => {
  expect(notation(String.raw`$5 \longrightarrow \left\lfloor\frac{5}{2}\right\rfloor=2$`)).toBe('5 → ⌊5/2⌋ = 2');
});

it('Given a paid fare, when a route uses a mapping arrow, then show its price change on the edge', () => {
  expect(labelledPath(String.raw`1 \xrightarrow{3\mapsto1} 2 \xrightarrow{1} 3`)).toEqual({
    stops: ['1', '2', '3'],
    labels: ['3↦1', '1'],
  });
  expect(notation(String.raw`$x \longmapsto 2x$`)).toBe('x ↦ 2x');
});

it('Given a nesting trace in a typewriter font, when math falls back to text, then only the brackets and result remain', () => {
  expect(notation(String.raw`$$\texttt{((()))} \to -1$$`)).toBe('((())) → -1');
});

it('Given archived nesting examples, when the trace crosses its limit, then highlight only the first excess depth', () => {
  const lines = ['Illustration, limit = 2:\n\n(()) → d: 1,2,1,0 → peak  2\n\n((())) → d: 1,2,3 > 2 → -1'];
  expect(nestingExample(lines)).toEqual({
    limit: 2,
    traces: [
      { brackets: '(())', depths: [1, 2, 1, 0], over: false },
      { brackets: '((()))', depths: [1, 2, 3], over: true },
    ],
  });
  for (const change of ['1,3,1,0', '1,2,1', '1,2,1,0,0']) {
    expect(nestingExample([lines[0].replace('1,2,1,0', change)])).toBeUndefined();
  }
  expect(nestingExample([lines[0].replace('peak  2', 'peak 3')])).toBeUndefined();
  expect(nestingExample([lines[0].replace('> 2', '> 3')])).toBeUndefined();
});

it('Given a piecewise expression, when typesetting cannot fit then both cases stay readable', () => {
  const text = notation(String.raw`$i=\begin{cases}0 & \text{if even}\\-1 & \text{otherwise}\end{cases}$`);
  expect(text).toContain('if even');
  expect(text).toContain('otherwise');
  expect(text).not.toMatch(/cases|&|\\/);
});
