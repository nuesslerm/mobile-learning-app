import { defaults, rowsFor } from '../reading';
import { basinExample, basinSteps, exampleRow, formulaKey, gridExample, labelledPath } from '../presentation';
import { expect, it } from 'vitest';
import { parseStream } from '../problems';

it('Given a coupon formula, when Reader receives both delimiters, then the equation retains the exact TeX and the cue stays separate', () => {
  const expression = String.raw`\min_{(u,v,c)} d_1[u]+\left\lfloor\frac c2\right\rfloor+d_n[v]`;
  const message = '## Answer\nTwo shortest-path searches\n\n$$\n' + expression;
  expect(parseStream(message).explanation?.formula).toBeUndefined();
  const view = parseStream(message + '\n$$\n## Cost\n$O(n)$');
  expect(view.explanation?.formula).toEqual({
    expression,
    cue: 'Two shortest-path searches',
  });
  expect(view.explanation?.cost).toBe('O(n)');
});

it('Given inline prices, when extracting a display equation, then prose stays intact', () => {
  const view = parseStream('## Answer\nSpend $3 or $5.');
  expect(view.explanation?.formula).toBeUndefined();
  expect(view.explanation?.answer).toBe('Spend $3 or $5.');
});

it('Given different source indents, when code streams and reopens, then each nesting level takes two spaces without editing the saved program', () => {
  for (const unit of ['  ', '    ', '\t']) {
    const lines = ['class Solver:', unit + 'def run(self):', unit.repeat(2) + 'return 1'];
    for (const suffix of ['', '\n```']) {
      const code = parseStream('## Code\n```python\n' + lines.join('\n') + suffix).code!;
      expect(rowsFor(code, defaults).map((row) => row.text)).toEqual([
        'class Solver:',
        '  def run(self):',
        '    return 1',
      ]);
      expect(code[0].lines).toEqual(lines);
    }
  }
});

it('Given a spatial example, when Reader draws arrival times, then blank positions and the final result survive', () => {
  expect(gridExample('Illustration: Grid: 0 1 2 / 1 2 . / . 3 4 → 4 min')).toEqual({
    illustration: true,
    wave: false,
    rows: [
      ['0', '1', '2'],
      ['1', '2', '.'],
      ['.', '3', '4'],
    ],
    result: '4 min',
  });
  expect(gridExample('Grid: 0 1 / 1 → 4')).toBeUndefined();
  expect(gridExample('Grid: 0 1 / 1 2 →')).toBeUndefined();
});

it('Given a four-neighbor wave, when generating the diagram, then arrival times respect obstacles and disconnected cells', () => {
  expect(gridExample('Wave: 0 + + / + + . / . + + → 4 min')?.rows).toEqual([
    ['0', '1', '2'],
    ['1', '2', '.'],
    ['.', '3', '4'],
  ]);
  expect(gridExample('Wave: 0 . + / + . + → -1')?.rows).toEqual([
    ['0', '.', '∞'],
    ['1', '.', '∞'],
  ]);
  expect(gridExample('Wave: + . / . + → 0')).toBeUndefined();
});

it('Given a formula key and plain English reading, when the answer loads, then detail stays separate from the compact steps', () => {
  const view = parseStream(String.raw`## Answer
Choose the cheapest flight
$$\lfloor c/2\rfloor$$
## Example
$$\lfloor 3/2\rfloor + 1 = 2$$
## Walkthrough
Try each flight
No nontrivial captured attempt was supplied.
Read: Halve its price, rounding down.
Key: $c$ = Original price
Key: $\lfloor x\rfloor$ = Round down`).explanation!;
  expect(view.walkthrough).toEqual(['Try each flight']);
  expect(view.reading).toBe('Halve its price, rounding down.');
  expect(view.symbols).toEqual([
    { expression: 'c', meaning: 'Original price' },
    { expression: String.raw`\lfloor x\rfloor`, meaning: 'Round down' },
  ]);
  expect(view.exampleFormula?.expression).toContain('3/2');
});

it('Given inline LaTeX keys, when a streamed answer arrives, then the symbol guide keeps each complete key', () => {
  const text = String.raw`## Answer
Halve the price.
$$\lfloor c/2 \rfloor$$
## Walkthrough
Read: Pay half rounded down.
Key: \(c\) = Original flight price
Key: \(\lfloor c/2 \rfloor`;
  expect(parseStream(text).explanation?.symbols).toEqual([{ expression: 'c', meaning: 'Original flight price' }]);
  expect(parseStream(text + '\\) = Discounted price').explanation?.symbols).toEqual([
    { expression: 'c', meaning: 'Original flight price' },
    { expression: '\\lfloor c/2 \\rfloor', meaning: 'Discounted price' },
  ]);
});

it('Given a labelled route followed by a total, when parsed, then both the arrows and result survive in order', () => {
  const expression = String.raw`1 \xrightarrow{3\text{ discounted to }1} 2 \xrightarrow{1} 3`;
  const view = parseStream(`## Answer
Choose the cheapest route
## Example
$${expression}$

Total price: $1 + 1 = 2$.`).explanation!;
  expect(labelledPath(expression)).toEqual({
    stops: ['1', '2', '3'],
    labels: ['3 discounted to 1', '1'],
  });
  expect(labelledPath(expression.slice(0, -1))).toBeUndefined();
  expect(view.exampleFormula).toEqual({
    expression,
    cue: '',
    after: 'Total price: 1 + 1 = 2.',
  });
});

it('Given a route in inline LaTeX on its own line, when reading the example, then prices label the arrows', () => {
  const view = parseStream(String.raw`## Answer
Compare routes.
## Example
\(1 \xrightarrow{3} 2 \xrightarrow{1} 3\)

Total: \(1+1=2\).`).explanation!;
  expect(labelledPath(view.exampleFormula!.expression)).toEqual({ stops: ['1', '2', '3'], labels: ['3', '1'] });
  expect(view.exampleFormula?.after).toBe('Total: 1 + 1 = 2.');
  expect(parseStream(String.raw`## Answer
\(x\) flights cost \(y\)`).explanation?.formula).toBeUndefined();
});

it('Given Word Break math in a history title, when read without MathML, then operators and words stay distinct', () => {
  const view = parseStream(String.raw`## Answer
$$dp[i]=\bigvee_{w\in wordDict}\big(s[i-|w|:i]=w\wedge dp[i-|w|]\big)$$`).explanation!;
  expect(view.answer).toContain('⋁');
  expect(view.answer).toContain('w ∈ wordDict');
  expect(view.answer).toContain('w ∧ dp');
  expect(view.answer).not.toMatch(/wedge|bigvee/);
});

it('Given a paragraph before a rule, when the Reader opens, then the example precedes the extra detail', () => {
  const view = parseStream(String.raw`## Answer
Spread from all sources.

A queue holds the current layer. Every layer takes one minute.

$$T=\max d(v)$$
## Example
Wave: 0 + / + + → 2 min
## Walkthrough
Count complete layers.`).explanation!;
  expect(view.formula?.cue).toBe('Spread from all sources.');
  expect(view.examples).toEqual(['Wave: 0 + / + + → 2 min']);
  expect(view.walkthrough).toEqual([
    'Count complete layers.',
    'A queue holds the current layer. Every layer takes one minute.',
  ]);
});

it('Given a four-neighbor spread, when a result conflicts with the cells, then the diagram reports the computed last arrival or unreachable outcome', () => {
  expect(gridExample('Wave: 0 + + / + + . / . + + → 3 minutes')?.result).toBe('4 minutes');
  expect(gridExample('Wave: 0 + 0 / . . . → 2 minutes')?.result).toBe('1 minute');
  expect(gridExample('Wave: 0 . + / + . + → 4 minutes')?.result).toBe('−1');
  expect(gridExample('Wave: 0 . / . . → 2 min')?.result).toBe('0 min');
});

it('Given a formula with an incomplete key, when opening details, then explain the operations and preserve the specific meanings', () => {
  const expression = String.raw`\min_{(a,b,c)\in E}(d_1[a]+\lfloor c/2\rfloor+d_n[b])`;
  const terms = [{ expression: 'd_1[a]', meaning: 'Cheapest trip from city 1 to a' }];
  const key = formulaKey(expression, terms);
  expect(key).toContainEqual(terms[0]);
  expect(key.map((s) => s.meaning)).toEqual(expect.arrayContaining([
    'Compare all the choices and keep the smallest result.',
    'Use only choices from the set on the right.',
    'Round down to the nearest whole number. For example, 1.5 becomes 1.',
  ]));
  expect(terms).toHaveLength(1);
});

it('Given specific explanations of operations, when expanding a formula, then avoid duplicates and unrelated TeX commands', () => {
  const terms = [{ expression: String.raw`\max_i`, meaning: 'Pick the last minute any orange turns rotten' }];
  expect(formulaKey(String.raw`\max_i d_i + \infty`, terms)).toEqual(terms);
});

it('Given a key wrapped in Markdown code, when reading the formula, then keep the actual term and its explanation', () => {
  const view = parseStream('## Answer\nFind the last arrival.\n$$T = d_{i,j}$$\n## Walkthrough\nKey: `$d_{i,j}$` = Minutes until this cell changes.').explanation!;
  expect(view.symbols).toEqual([{ expression: 'd_{i,j}', meaning: 'Minutes until this cell changes.' }]);
});

it('Given a wave using the input source value, when its cells are unambiguous then show arrival times instead of markup', () => {
  const view = parseStream('## Answer\nSpread together.\n## Example\nWave: `2 . . / + + . / . + +` → `4 minutes`').explanation!;
  expect(gridExample(view.examples[0])?.rows).toEqual([['0', '.', '.'], ['1', '2', '.'], ['.', '3', '4']]);
  expect(gridExample('Wave: 2 0 / + + → 2 min')).toBeUndefined();
  expect(gridExample('Wave: 2 1 / 1 1 → 2 min')).toBeUndefined();
});

it('Given a source grid and legend, when the wave copies the input values then show the matching arrival diagram', () => {
  const sources = '0 representing an empty cell, 1 representing a fresh orange, 2 representing a rotten orange.\ngrid = [[2,1,1],[1,1,0],[0,1,1]]';
  const example = 'Wave: 2 1 1 / 1 1 . / . 1 1 → 4 minutes';
  const read = (input: string) => parseStream(`## Answer\nSpread together.\n## Sources\n${input}\n## Example\n${example}`);
  const answer = read(sources);
  expect(gridExample(answer.explanation!.examples[0])?.rows).toEqual([['0', '1', '2'], ['1', '2', '.'], ['.', '3', '4']]);
  expect(answer.question).toContain('[[2,1,1],[1,1,0],[0,1,1]]');
  for (const other of ['', sources.replace('2,1,1', '2,0,1'), sources.replace('rotten', 'blocked')]) {
    expect(read(other).explanation!.examples).toEqual([example]);
  }
});

it('Given a single fare in a worked example, when prices agree then draw the flight and explain the rounding', () => {
  const text = String.raw`## Sources
A coupon can halve the price of any single flight, rounded down.
## Answer
Choose the cheapest route.
## Example
**Illustration**

Input:
~~~text
2 1
1 2 5
~~~

Calculation: \(\$5\) discounted to \(\$2\).

Output:
~~~text
2
~~~`;
  const view = parseStream(text).explanation!;
  expect(view.exampleFormula).toEqual({
    cue: 'Illustration',
    expression: String.raw`1 \xrightarrow{5\to2} 2`,
    after: 'Half of 5 rounds down to 2.',
  });
  expect(labelledPath(view.exampleFormula!.expression)?.labels).toEqual(['5→2']);
  for (const other of [
    text.replace('1 2 5', '1 2 7'),
    text.replace('rounded down', 'rounded up'),
    text.replace('2 1\n', '2 2\n'),
    text.replace('2\n~~~', '3\n~~~'),
    text.replace('1 2 5', '2 1 5'),
  ]) {
    const fallback = parseStream(other).explanation!;
    expect(fallback.exampleFormula).toBeUndefined();
    expect(fallback.examples[0]).toContain('$5 discounted to $2');
  }
});

it('Given several keys on one line, when opening the equation, then each symbol has its own meaning', () => {
  const view = parseStream(String.raw`## Answer
Find the last arrival.
$$t=\begin{cases}-1 & \text{if unreachable}\\\max_i a_i & \text{otherwise}\end{cases}$$
## Walkthrough
Key: $t$ = final minutes; $a_i$ = arrival minute of orange $i$; $i$ = orange index; $\max$ = largest arrival minute; $-1$ = unreachable result.`).explanation!;
  expect(view.symbols).toEqual([
    { expression: 't', meaning: 'final minutes' },
    { expression: 'a_i', meaning: 'arrival minute of orange i' },
    { expression: 'i', meaning: 'orange index' },
    { expression: String.raw`\max`, meaning: 'largest arrival minute' },
    { expression: '-1', meaning: 'unreachable result.' },
  ]);
});

it('Given a key with prose and a partial definition, when streaming, then a semicolon alone never ends its meaning', () => {
  const view = parseStream(String.raw`## Answer
Find the price.
## Walkthrough
Key: $p$ = normal price; $p$ may be odd; \(d\) = discount; $x$ =`).explanation!;
  expect(view.symbols).toEqual([
    { expression: 'p', meaning: 'normal price; p may be odd' },
    { expression: 'd', meaning: 'discount' },
  ]);
});

it('Given conflicting steps, when reading a wave, then use the starts, blocks and final minute in the grid', () => {
  const view = (cells: string) => parseStream(`## Answer
Spread together.
## Example
Wave: ${cells} → 4 minutes
## Walkthrough
- Queue both sources at minute zero.
- Stop after four minutes.
Read: Each step takes a minute.`).explanation!;
  const one = view('0 + + / + + . / . + +');
  expect(one.walkthrough).toEqual([
    '• Start at the square marked 0.',
    '• Move up, down, left or right. Skip blanks.',
    '• Queue new cells at the back. Earlier minutes leave first, so the first visit is fastest.',
    '• The last square takes 4 minutes to reach.',
  ]);
  expect(one.reading).toBe('Each step takes a minute.');
  expect(view('0 + 0 / . . .').walkthrough).toContain('• Start at both zeros together.');
  expect(view('0 . + / + . +').walkthrough.at(-1)).toBe('• Some squares cannot be reached, so return −1.');
  expect(view('0 . / . .').walkthrough.at(-1)).toBe('• Nothing needs to spread, so return 0.');
  expect(view('0 + ? / + . +').walkthrough[0]).toContain('both sources');
});

it('Given the same prices in an illustration and its arrows, when the total agrees, then show the diagram once', () => {
  const view = (input: string) => parseStream(String.raw`## Answer
Compare every flight.
## Sources
One coupon can halve the price of a single flight, rounded down.
## Example
Illustration input: ${input}. Output: 11.

$1 \xrightarrow{7 \to 3} 2 \xrightarrow{5} 3 \xrightarrow{3} 4$

$7$ becomes $3$ before adding.

$$3+5+3=11$$`).explanation!;
  const route = '4 3; 1 2 7; 2 3 5; 3 4 3';
  const example = view(route);
  expect(example.exampleFormula?.cue).toBe('Illustration');
  expect(example.exampleFormula?.after).toBe('⌊7/2⌋ + 5 + 3 = 11');
  expect(example.examples[0]).toContain(route);
  expect(view(route.replace('2 3 5', '2 3 6')).exampleFormula?.cue).toContain('2 3 6');
});

it('Given a coupon on another leg, when the same calculation repeats in prose, then keep the rounded amount in place', () => {
  const source = String.raw`## Answer
Try one flight at a time.
## Sources
The coupon can halve a single flight price, rounded down.
## Example
$1 \xrightarrow{1} 2 \xrightarrow{3 \to 1} 3$

The coupon turns the original price 3 into the paid price $\lfloor 3/2 \rfloor = 1$, then the remaining flight costs 1.

$$1 + 1 = 2$$`;
  const result = (text: string) => parseStream(text).explanation?.exampleFormula?.after;
  expect(result(source)).toBe('1 + ⌊3/2⌋ = 2');
  expect(result(source.replace('= 2$$', '= 3$$'))).toContain('= 3');
  expect(result(source.replace('3 \\to 1', '3 \\to 2'))).toContain('The coupon');
  expect(result(source.replace('The coupon turns', 'Take a detour. The coupon turns'))).toContain('Take a detour');
});

it('Given two walls, when the lower wall switches sides, then the labeled cross-section uses the same depth', () => {
  expect(basinExample('Basin: 4 1 3')).toEqual({
    heights: [4, 1, 3],
    level: 3,
    floor: 1,
    depth: 2,
  });
  expect(basinExample('Illustration: Basin: 3 1 4')?.depth).toBe(2);
  expect(basinExample('Basin: 1 0 2')?.depth).toBe(1);
});

it('Given an unfinished example or a peak, when drawing a basin, then leave the original text intact', () => {
  for (const text of ['Basin: 3 1', 'Basin: 1 2 3', 'Basin: 3 2 1 extra']) {
    expect(basinExample(text)).toBeUndefined();
  }
});

it('Given a lower right wall, when stepping into the basin, then both maxima stay fixed and the right wall limits depth', () => {
  const steps = basinSteps('Basin: 4 1 2');
  expect(steps?.[0]).toContain('left 4, right 2');
  expect(steps?.[1]).toContain('right pointer');
  expect(steps?.[2]).toContain('right wall');
  expect(steps?.[3]).toContain('Add 1 unit.');
});

it('Given a labeled wave with extra prose, when opening it, then compute the times and show the queue rule', () => {
  for (const raw of ['Illustration, two starts:\nWave: 0 + + . / + + + 0 → 2 minutes', 'Wave: 0 + + . / + + + 0 → 4 minutes (Illustration)']) {
    const lesson = parseStream('## Answer\nSpread.\n## Example\n' + raw).explanation!;
    expect(gridExample(lesson.examples[0])).toMatchObject({ illustration: true, wave: true, result: '2 minutes' });
    expect(lesson.walkthrough.join(' ')).toContain('Earlier minutes leave first');
  }
});

it('Given two alternative calls, when the Reader draws the choices, then keep the additional detail and retain the original Mermaid', () => {
  const source = '## Answer\nChoose loading.\n## Cost\nDesign trade-off: Keep old calls.\n## Walkthrough\n- text → classic.\n- options → module.\nKeep the name.\n## Example\n~~~mermaid\nflowchart LR\nOwner --> Options\n~~~';
  const lesson = parseStream(source).explanation!;
  expect(lesson.choices).toEqual([['text', 'classic'], ['options', 'module']]);
  expect(lesson.walkthrough).toEqual(['Keep the name.']);
  expect(lesson.examples[0]).toContain('Owner --> Options');
  expect(parseStream(source.replace('text →', 'text')).explanation?.choices).toBeUndefined();
});

it('Given an overload and an omitted option, when showing the choices, then include the default and preserve later notes', () => {
  const lesson = parseStream(`## Answer
Use the options record.
## Cost
Design trade-off: Defaults matter.
## Walkthrough
- name string → classic.
- type omitted → classic.
- type=module → imports and credentials.
- Same origin only.`).explanation!;
  expect(lesson.choices?.[2]).toEqual(['type=module', 'imports and credentials']);
  expect(lesson.walkthrough).toEqual(['• Same origin only.']);
});

it('Given a JavaScript call and its Python model, when a declaration adds an overload, then explain the alternative only after it appears', () => {
  const view = (options: string) => parseStream(`## Answer
- new SharedWorker('a.js', {name:'demo', type:'module'})
- Allows imports.
## Code
~~~python
class SharedWorker:
  options: ${options}
~~~
## Cost
Design trade-off: Defaults matter.
## Walkthrough
- demo → name.
- type=module → imports.`).explanation!;
  expect(view('WorkerOptions').guide?.alternative).toBeUndefined();
  expect(view('str | WorkerOptions').guide?.alternative).toBe(`new SharedWorker('a.js',\n  "demo")`);
  expect(view('WorkerOptions').choices?.[0][0]).toBe('name: demo');
});

it('Given declared module credentials, when scanning the diagram, then explain the cookie default on the diagram itself', () => {
  const view = (field: string) => parseStream(`## Answer
- new SharedWorker('a.js', {type:'module'})
- Allows imports.
## Code
~~~python
class WorkerOptions:
  ${field}
class SharedWorker:
  options: str | WorkerOptions
~~~
## Cost
Design trade-off: Defaults matter.
## Walkthrough
- name → classic.
- type=module → imports and credentials.`).explanation!;
  expect(view('credentials: str = "same-origin"').choices?.[1][1]).toContain('same-origin cookies');
  expect(view('credentials: str').choices?.[1][1]).toBe('imports and credentials');
});

it.each([
  { steps: ['Return index 3.'], result: 3 },
  { steps: ['1. Return index 0 since it matches.'], result: 0 },
  { steps: ['Check 7, then 9.'], result: -1 },
  { steps: ['Return -1.'], result: -1 },
  { steps: ['Return index 2 or 3.'], result: -1 },
  { steps: ['Return index 2.', 'Return index 3.'], result: -1 },
  { steps: ['Return index 7.'], result: -1 },
])('Given an indexed example, when the walkthrough says $steps, then mark only a unique returned entry', ({ steps, result }) => {
  expect(exampleRow(['0:7', '1:9', '2:4', '3:8'], steps)).toEqual({ indexed: true, result });
});

it('Given index labels, when comparing with the result, then use the index rather than the position or value', () => {
  expect(exampleRow(['3:2', '2:4', '1:4'], ['Return index 2.']).result).toBe(1);
  expect(exampleRow(['2:4', '2:8'], ['Return index 2.']).result).toBe(-1);
  expect(exampleRow(['Start', 'Match'])).toEqual({ indexed: false, result: 1 });
});
