import test from 'node:test';
import assert from 'node:assert/strict';
import { exampleText } from './answers.mts';

test('Given labeled bars, when opening the example, then use the lower wall and preserve non-basin answers', () => {
  assert.match(
    exampleText('Example', 'Basin: 4 1 2'),
    /2 − 1 = 1 unit of water/
  );
  assert.match(
    exampleText('Example', 'Basin: 2 0 4'),
    /2 − 0 = 2 units of water/
  );
  assert.equal(exampleText('Example', 'Basin: 2 3 2'), 'Basin: 2 3 2');
  assert.equal(exampleText('Takeaway', 'Basin: 2 0 4'), 'Basin: 2 0 4');
});
